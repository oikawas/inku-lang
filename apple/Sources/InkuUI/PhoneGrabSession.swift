import CoreGraphics
import Foundation
import InkuHost
import InkuPersistence

typealias PhoneGrabDrafting = GrabDrafting
typealias PhoneGrabSource = GrabSource
typealias PhoneGrabGeometry = GrabGeometry
typealias PhoneGrabGlow = GrabGlow

extension PhoneGrabSource {
    @MainActor init(model: AppModel) {
        self.init(open: { try await model.openGrab(workID: $0) }, save: { draft in
            guard let draft = draft as? HostGrabDraft else { throw HostError("grab_unavailable") }
            return try await model.saveGrab(draft.draft)
        }, describe: { model.phoneDrawingFailureText(model.failureMessage($0)) })
    }
}

extension PhoneGrabGeometry {
    /// Where `ArtworkCanvas`'s viewer shows the paper, zoom and pan included.
    static func paper(in area: CGSize, savedAspect: Double?, image: CGSize, viewport: CanvasViewport) -> CGRect? {
        guard area.width > 0, area.height > 0, image.width > 0, image.height > 0 else { return nil }
        let own = image.width / image.height
        let box = CanvasInteraction.viewerPaper(in: area, aspect: savedAspect.map { CGFloat($0) } ?? own)
        return CanvasInteraction.zoomedPicture(CanvasInteraction.fittedPicture(aspect: own, in: box), area: area,
                                               scale: viewport.scale, offset: viewport.offset)
    }
}

/// Holding a thing of the picture and moving it, until the picture is kept or put back. Nothing is saved before `keep`.
@MainActor @Observable
final class PhoneGrabSession {
    /// `placed` once a finger has let go; `saved` until the new work's picture is on the page.
    enum Phase: Equatable { case idle, placed, saving, saved(String) }
    enum Message: Equatable { case cannotPlace, alreadyThere, failed(String) }
    /// Why a long press took nothing.
    enum Refusal: Equatable { case nothingHere, fitted, unrecorded }

    struct Held {
        let unit: GrabUnit
        /// The draft without this thing's own move; the whole of that move is always asked of it.
        let base: any PhoneGrabDrafting
        var together = true
        var piece: GrabPiece { together ? unit.together : unit.alone }
    }

    typealias Picture = GrabPicture

    private struct Finger {
        let id: Int
        var distance = CGSize.zero
        /// The thing's move when this finger took it; nil until the thing is known.
        var start: CGSize?
        var lifted = false
        var cancelled = false
    }

    private(set) var phase = Phase.idle
    private(set) var held: Held?
    /// The held thing's whole move, in fractions of the paper.
    private(set) var move = CGSize.zero
    private(set) var picture: Picture?
    private(set) var message: Message?
    /// Shown for a moment over the picture; nil again by itself.
    private(set) var refusal: Refusal?
    /// Raised when a thing goes back by itself, so that only that movement is animated.
    private(set) var returns = 0
    /// From the long press until just after the finger lifts, whatever is under it: the page's other gestures end with
    /// the same touch and must not act.
    private(set) var holding = false
    private var current: (any PhoneGrabDrafting)?
    /// Given when the page appears.
    @ObservationIgnored private var source: PhoneGrabSource?
    @ObservationIgnored private var renderer: DisplayRenderer?
    /// The pixels of the picture on the page.
    @ObservationIgnored var pixels: (width: UInt32, height: UInt32) = (1024, 1024)
    /// How much larger the page shows them; the glow keeps its width on the screen.
    @ObservationIgnored var zoom: CGFloat = 1
    @ObservationIgnored private var finger: Finger?
    @ObservationIgnored private var fingers = 0
    @ObservationIgnored private var refusalEnd: Task<Void, Never>?
    /// A closed session drops every answer still on its way.
    @ObservationIgnored private var epoch = 0
    /// Holds, moves and saves, one after another.
    @ObservationIgnored private(set) var work: Task<Void, Never>?
    @ObservationIgnored private(set) var drawing: Task<Void, Never>?

    func connect(_ source: PhoneGrabSource, renderer: DisplayRenderer) { self.source = source; self.renderer = renderer }

    var isOpen: Bool { held != nil }
    var showsBand: Bool { phase != .idle }
    /// Swipes, taps and the way back belong to the page again.
    var leavesGestures: Bool { !holding && !isOpen }
    var showsScope: Bool { held.map { $0.unit.alone != $0.unit.together } ?? false }
    var canChange: Bool { phase == .placed && !holding }
    var canKeep: Bool { canChange && (current?.moveCount ?? 0) > 0 }

    // MARK: The finger

    /// `point` is nil beside the paper.
    func press(at point: CGPoint?, reach: Double, workID: String) {
        fingers += 1
        holding = true
        finger = nil
        guard let point, phase == .idle || phase == .placed else { return }
        let id = fingers
        finger = Finger(id: id)
        enqueue { [self] epoch in
            let draft: any PhoneGrabDrafting, unit: GrabUnit
            do {
                draft = try await opened(workID, epoch: epoch)
                let answer = try await draft.units(at: point, reach: reach)
                guard self.epoch == epoch, finger?.id == id else { return }
                guard let picked = answer.units.first(where: { $0.id == answer.picked }) else { return refuse(.nothingHere) }
                unit = picked
            } catch {
                guard self.epoch == epoch, finger?.id == id else { return }
                return refuse((error as? HostError)?.code == "fitted" ? .fitted : .unrecorded)
            }
            refusal = nil
            message = nil
            if held?.unit.id != unit.id { take(Held(unit: unit, base: draft), draft: draft) }
            finger?.start = move
            follow()
            if finger?.lifted == true { await settle(epoch: epoch) }
        }
    }

    private func refuse(_ reason: Refusal) {
        finger = nil
        refusal = reason
        refusalEnd?.cancel()
        refusalEnd = Task {
            try? await Task.sleep(for: .seconds(2.5))
            if !Task.isCancelled { refusal = nil }
        }
    }

    func drag(_ distance: CGSize) {
        guard finger?.lifted == false else { return }
        finger?.distance = distance
        follow()
    }

    func release(cancelled: Bool = false) {
        let lifted = fingers
        Task {
            try? await Task.sleep(for: .milliseconds(100))
            if fingers == lifted { holding = false }
        }
        finger?.lifted = true
        finger?.cancelled = cancelled
        // Otherwise the hold itself settles, once it knows its thing.
        guard finger?.start != nil else { return }
        enqueue { [self] epoch in await settle(epoch: epoch) }
    }

    private func follow() {
        guard let finger, let start = finger.start, let held else { return }
        move = PhoneGrabGeometry.bounded(CGSize(width: start.width + finger.distance.width, height: start.height + finger.distance.height),
                                         for: held.piece)
    }

    private func settle(epoch: Int) async {
        guard let finger, finger.lifted, let start = finger.start, let held else { return }
        self.finger = nil
        if finger.cancelled {
            if phase == .idle { drop() } else { goBack(to: start) }
            return
        }
        if move != start {
            do {
                let (draft, move) = try await shift(held, by: move)
                guard self.epoch == epoch else { return }
                current = draft; self.move = move
                // What the paper's edge cut off is whole again, or cut off now.
                paint(draft, held.piece, at: move)
            } catch {
                guard self.epoch == epoch else { return }
                goBack(to: start)
                message = text(error)
            }
        }
        phase = .placed
    }

    private func goBack(to move: CGSize) { self.move = move; returns += 1 }

    // MARK: What the band asks for

    /// The same move with, or without, what overlaps the thing.
    func setTogether(_ together: Bool) {
        guard canChange else { return }
        enqueue { [self] epoch in
            guard phase == .placed, var next = held, next.together != together else { return }
            next.together = together
            do {
                let (draft, move) = try await shift(next, by: move)
                guard self.epoch == epoch else { return }
                message = nil
                take(next, draft: draft, at: move)
                current = draft; self.move = move
            } catch {
                guard self.epoch == epoch else { return }
                message = text(error)
            }
        }
    }

    /// One new work with every move. The pictures stay until the page shows it; a failure leaves the draft as it was.
    func keep(onSaved: @escaping @MainActor (SavedWork) async -> Void) {
        guard canKeep, let source, let renderer else { return }
        message = nil
        phase = .saving
        enqueue { [self] epoch in
            guard let draft = current else { return }
            do {
                let saved = try await source.save(draft)
                // Drawn ahead at the page's own size, the new picture is there as soon as the page asks for it.
                if self.epoch == epoch { do { for try await _ in renderer.whole(svg: saved.svg, width: pixels.width, height: pixels.height) {} } catch {} }
                guard self.epoch == epoch else { return }
                phase = .saved(saved.id)
                await onSaved(saved)
            } catch {
                guard self.epoch == epoch else { return }
                phase = .placed
                if !(error is CancellationError) { message = text(error) }
            }
        }
    }

    /// Puts the saved picture back. A save already under way still completes, but opens nothing.
    func close() {
        epoch += 1
        finger = nil; current = nil; message = nil; refusal = nil
        work = nil
        phase = .idle
        drop()
    }

    // MARK: VoiceOver

    func things(workID: String) async -> [GrabUnit] {
        guard phase == .idle || phase == .placed, let draft = try? await opened(workID, epoch: epoch) else { return [] }
        return (try? await draft.units(at: nil, reach: nil).units) ?? []
    }

    /// Moves a thing, with what overlaps it, to one of the nine places. True once it is there.
    func place(_ unit: GrabUnit, at place: String) async -> Bool {
        guard !holding, phase == .idle || phase == .placed else { return false }
        var done = false
        enqueue { [self] epoch in
            guard let draft = current else { return }
            let same = held.flatMap { $0.unit.id == unit.id ? $0 : nil }
            let next = same ?? Held(unit: unit, base: draft)
            message = nil
            do {
                let moved = try await next.base.shifted(lines: next.piece.lines, to: .place(place, about: next.unit.alone.lines))
                guard self.epoch == epoch else { return }
                let to = CGSize(width: moved.dx, height: moved.dy)
                if same == nil { take(next, draft: moved.draft, at: to) } else { paint(moved.draft, next.piece, at: to) }
                current = moved.draft; move = to
                phase = .placed
                done = true
            } catch {
                guard self.epoch == epoch else { return }
                message = text(error)
            }
        }
        await work?.value
        return done
    }

    // MARK: Drafts

    private func enqueue(_ step: @escaping @MainActor (_ epoch: Int) async -> Void) {
        let before = work, epoch = epoch
        work = Task {
            await before?.value
            if self.epoch == epoch { await step(epoch) }
        }
    }

    private func opened(_ workID: String, epoch: Int) async throws -> any PhoneGrabDrafting {
        if let current { return current }
        guard let source else { throw HostError("grab_unavailable") }
        let draft = try await source.open(workID)
        guard self.epoch == epoch else { throw CancellationError() }
        if let current { return current }
        current = draft
        return draft
    }

    private func shift(_ held: Held, by move: CGSize) async throws -> (any PhoneGrabDrafting, CGSize) {
        // The core keeps four decimals; less than that is no move.
        guard abs(move.width) >= 0.00005 || abs(move.height) >= 0.00005 else { return (held.base, .zero) }
        let moved = try await held.base.shifted(lines: held.piece.lines, to: .by(dx: move.width, dy: move.height))
        return (moved.draft, CGSize(width: moved.dx, height: moved.dy))
    }

    private func text(_ error: any Error) -> Message {
        switch (error as? HostError)?.code {
        case "undrawable", "no_numeric_place": .cannotPlace
        case "unchanged": .alreadyThere
        default: .failed(source?.describe(error) ?? error.localizedDescription)
        }
    }

    // MARK: The pictures

    /// `draft` already has `next` moved by `at`.
    private func take(_ next: Held, draft: any PhoneGrabDrafting, at: CGSize = .zero) {
        if picture != nil, picture?.rest == nil { picture?.rest = move }
        if held?.unit.id != next.unit.id { move = .zero }
        held = next
        paint(draft, next.piece, at: at)
    }

    private func paint(_ draft: any PhoneGrabDrafting, _ piece: GrabPiece, at: CGSize) {
        drawing?.cancel()
        guard let renderer else { return }
        drawing = Task { [pixels] in
            do {
                let layers = try await draft.layers(instructions: piece.instructions)
                try Task.checkCancellation()
                // The same thing is already on the page: a coarse picture would only blur it.
                try await GrabPainter.draw(layers, at: at, fineOnly: picture != nil && picture?.rest == nil, renderer: renderer, pixels: pixels,
                                           zoom: { self.zoom }) { self.picture = $0 }
            } catch {
                if !Task.isCancelled { message = text(error) }
            }
        }
    }

    private func drop() {
        drawing?.cancel(); drawing = nil
        held = nil; picture = nil; move = .zero
    }
}
