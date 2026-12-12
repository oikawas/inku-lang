import AVFoundation
import Foundation
import InkuCore
import os

enum OnpuAudioEvent: Sendable {
    case playing, stopped, interrupted, incompatible, failed
}

@MainActor
protocol OnpuAudioPlaying: AnyObject {
    func play(_ bytes: Data, notify: @escaping @MainActor @Sendable (OnpuAudioEvent) -> Void)
    func fadeOut()
    func cut()
}

/// AVAudioEngine converts the 48 kHz player connection to the hardware mixer format.
/// All engine, node and synth mutations run on the producer queue. The audio
/// callback only asks that queue to refill a slot.
@MainActor
final class OnpuPlayer: OnpuAudioPlaying {
    private let worker = Worker()

    func play(_ bytes: Data, notify: @escaping @MainActor @Sendable (OnpuAudioEvent) -> Void) {
        worker.requestStart(bytes, notify: notify)
    }

    func fadeOut() { worker.queue.async { [worker] in worker.fadeOut() } }
    func cut() { worker.requestCut() }
    deinit { worker.requestCut() }

    private final class Worker: @unchecked Sendable {
        private final class Playback {
            let id: UUID
            let engine = AVAudioEngine()
            let player = AVAudioPlayerNode()
            let synth: OnpuSynth
            let format: AVAudioFormat
            let notify: @MainActor @Sendable (OnpuAudioEvent) -> Void
            var observers: [NSObjectProtocol] = []
            var fadeTimer: DispatchSourceTimer?
            var audioSessionActive = false

            init(id: UUID, synth: OnpuSynth, format: AVAudioFormat, notify: @escaping @MainActor @Sendable (OnpuAudioEvent) -> Void) {
                self.id = id
                self.synth = synth
                self.format = format
                self.notify = notify
            }
        }

        private static let rate: Double = 48_000
        private static let frames: AVAudioFrameCount = 8192
        private static let fadeOutSeconds = 1.5
        let queue = DispatchQueue(label: "app.inku.onpu", qos: .userInitiated)
        private let requested = OSAllocatedUnfairLock<UUID?>(initialState: nil)
        private var playback: Playback?

        func requestStart(_ bytes: Data, notify: @escaping @MainActor @Sendable (OnpuAudioEvent) -> Void) {
            let id = UUID()
            requested.withLock { $0 = id }
            queue.async { [self] in start(id, bytes, notify: notify) }
        }

        func requestCut() {
            requested.withLock { $0 = nil }
            queue.async { [self] in finish() }
        }

        private func isRequested(_ id: UUID) -> Bool { requested.withLock { $0 == id } }

        private func start(_ id: UUID, _ bytes: Data, notify: @escaping @MainActor @Sendable (OnpuAudioEvent) -> Void) {
            guard isRequested(id) else { return }
            finish()
            do {
                let synth = try InkuCore.onpuSynth(bytes)
                guard isRequested(id) else { return }
                guard let format = AVAudioFormat(standardFormatWithSampleRate: Self.rate, channels: 2) else {
                    throw OnpuAudioFailure.format
                }
                let run = Playback(id: id, synth: synth, format: format, notify: notify)
                playback = run
                #if os(iOS)
                let session = AVAudioSession.sharedInstance()
                try session.setCategory(.playback, mode: .default)
                try session.setActive(true)
                run.audioSessionActive = true
                #endif
                run.engine.attach(run.player)
                run.engine.connect(run.player, to: run.engine.mainMixerNode, format: format)
                run.synth.fade(inward: true, frames: UInt32(Self.rate * 2))
                for _ in 0..<3 { try enqueue(run) }
                guard isRequested(id) else { finish(); return }
                try run.engine.start()
                guard isRequested(id) else { finish(); return }
                run.player.play()
                observe(run)
                publish(.playing, to: notify)
            } catch OnpuSynth.Refusal.invalidOnpu(let reason) {
                let versionMismatch = ["schema:", "engine_version:", "voices_asset:"].contains { reason.hasPrefix($0) }
                publish(versionMismatch ? .incompatible : .failed, to: notify)
            } catch {
                finish()
                publish(.failed, to: notify)
            }
        }

        private func enqueue(_ run: Playback) throws {
            let pcm = run.synth.render(frames: Self.frames)
            guard let buffer = AVAudioPCMBuffer(pcmFormat: run.format, frameCapacity: Self.frames),
                  let channels = buffer.floatChannelData, pcm.count == Int(Self.frames) * 8 else {
                throw OnpuAudioFailure.format
            }
            buffer.frameLength = Self.frames
            pcm.withUnsafeBytes { bytes in
                for frame in 0..<Int(Self.frames) {
                    let offset = frame * 8
                    channels[0][frame] = Float(bitPattern: UInt32(littleEndian: bytes.loadUnaligned(fromByteOffset: offset, as: UInt32.self)))
                    channels[1][frame] = Float(bitPattern: UInt32(littleEndian: bytes.loadUnaligned(fromByteOffset: offset + 4, as: UInt32.self)))
                }
            }
            let id = run.id
            run.player.scheduleBuffer(buffer, completionCallbackType: .dataPlayedBack) { [weak self] _ in
                self?.queue.async { [weak self] in self?.refill(id) }
            }
        }

        private func refill(_ id: UUID) {
            guard let run = playback, run.id == id, isRequested(id) else { return }
            do { try enqueue(run) }
            catch { finish(.failed) }
        }

        /// Ramp the already queued audio as well as the next PCM; a synth-only
        /// fade would start three buffers (about half a second) late.
        func fadeOut() {
            guard let run = playback, run.fadeTimer == nil else { return }
            let start = DispatchTime.now().uptimeNanoseconds
            let id = run.id
            let timer = DispatchSource.makeTimerSource(queue: queue)
            timer.schedule(deadline: .now(), repeating: .milliseconds(16), leeway: .milliseconds(3))
            timer.setEventHandler { [weak self] in
                guard let self, let active = self.playback, active.id == id else { return }
                let elapsed = Double(DispatchTime.now().uptimeNanoseconds - start) / 1_000_000_000
                active.player.volume = Float(max(0, 1 - elapsed / Self.fadeOutSeconds))
                if elapsed >= Self.fadeOutSeconds { self.finish(.stopped) }
            }
            run.fadeTimer = timer
            timer.resume()
        }

        private func observe(_ run: Playback) {
            let center = NotificationCenter.default
            let id = run.id
            run.observers.append(center.addObserver(forName: .AVAudioEngineConfigurationChange, object: run.engine, queue: nil) { [weak self] _ in
                self?.interrupt(id)
            })
            #if os(iOS)
            let session = AVAudioSession.sharedInstance()
            run.observers.append(center.addObserver(forName: AVAudioSession.interruptionNotification, object: session, queue: nil) { [weak self] note in
                guard note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt == AVAudioSession.InterruptionType.began.rawValue else { return }
                self?.interrupt(id)
            })
            run.observers.append(center.addObserver(forName: AVAudioSession.routeChangeNotification, object: session, queue: nil) { [weak self] note in
                let reason = (note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt).flatMap(AVAudioSession.RouteChangeReason.init(rawValue:))
                switch reason {
                case .oldDeviceUnavailable, .newDeviceAvailable, .override, .noSuitableRouteForCategory, .routeConfigurationChange:
                    self?.interrupt(id)
                default: break
                }
            })
            #endif
        }

        private func interrupt(_ id: UUID) {
            queue.async { [self] in
                if playback?.id == id { finish(.interrupted) }
            }
        }

        func finish(_ event: OnpuAudioEvent? = nil) {
            guard let run = playback else { return }
            playback = nil
            run.fadeTimer?.cancel()
            for observer in run.observers { NotificationCenter.default.removeObserver(observer) }
            run.player.stop()
            run.engine.stop()
            #if os(iOS)
            if run.audioSessionActive { try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation) }
            #endif
            if let event { publish(event, to: run.notify) }
        }

        private func publish(_ event: OnpuAudioEvent, to notify: @escaping @MainActor @Sendable (OnpuAudioEvent) -> Void) {
            Task { @MainActor in notify(event) }
        }
    }
}

private enum OnpuAudioFailure: Error {
    case format
}
