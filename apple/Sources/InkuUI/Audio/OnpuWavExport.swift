import Foundation
import InkuCore
import Observation

/// One work's Onpu saved as a looping WAV (Web SavedWorkExportMenu.svelte `exportWav`). A whole cycle is rendered,
/// which cannot be stopped midway: another work coming up drops the result instead of saving it. One runs at a time.
@MainActor @Observable
final class OnpuWavExport {
    enum Outcome {
        case saved
        /// The author closed the save panel or the share sheet.
        case declined
        /// Another work came up while the sound was being made.
        case dropped
        case failed(any Error)
    }

    /// The work being made into a sound; the export menu says it is preparing meanwhile.
    private(set) var workID: String?
    var preparing: Bool { workID != nil }
    @ObservationIgnored private var request = UUID()
    /// The sound is made and on its way to the chosen place; it is no longer dropped.
    @ObservationIgnored private var saving = false
    @ObservationIgnored private var task: Task<Void, Never>?
    @ObservationIgnored private var finish: (@MainActor (Outcome) -> Void)?

    /// Renders off the main actor, one at a time: a dropped sound still being made is not joined by a second one.
    private actor Maker {
        func make(_ onpu: Data) throws -> Data {
            try Task.checkCancellation()
            return try InkuCore.onpuSteadyCycleWAV(onpu)
        }
    }
    private static let maker = Maker()
    static func render(_ onpu: Data) async throws -> Data { try await maker.make(onpu) }

    /// The place is asked for once the work is known to have an Onpu and before the long part, as the app's other
    /// exports do. `save` answers false when the author declines there. False when one is already running.
    @discardableResult
    func start(workID: String,
               prepare: @escaping @MainActor () async throws -> Data,
               destination: @escaping @MainActor () -> URL?,
               render: @escaping @MainActor (Data) async throws -> Data = { try await OnpuWavExport.render($0) },
               save: @escaping @MainActor (Data, URL) async throws -> Bool,
               finish: @escaping @MainActor (Outcome) -> Void) -> Bool {
        guard !preparing else { return false }
        let request = UUID()
        self.request = request
        self.workID = workID
        self.finish = finish
        task = Task { [weak self] in
            do {
                let onpu = try await prepare()
                guard self?.request == request else { return }
                guard let url = destination() else { self?.end(request, .declined); return }
                let wav = try await render(onpu)
                guard self?.request == request else { return }
                self?.saving = true
                self?.end(request, try await save(wav, url) ? .saved : .declined)
            } catch {
                self?.end(request, .failed(error))
            }
        }
        return true
    }

    /// Drops the sound when its work is no longer among those the screen works on.
    func follow(_ workIDs: Set<String>) {
        if let workID, !workIDs.contains(workID) { drop() }
    }

    func drop() {
        guard preparing, !saving else { return }
        let task = task
        end(request, .dropped)
        task?.cancel()
    }

    private func end(_ ended: UUID, _ outcome: Outcome) {
        guard request == ended, preparing else { return }
        let finish = finish
        request = UUID()
        workID = nil
        saving = false
        task = nil
        self.finish = nil
        finish?(outcome)
    }
}
