import CoreGraphics
import Foundation
import InkuHost
import InkuPersistence

/// A work's things and the moves laid over it (`PipelineHost`'s `GrabDraft`), as the iPhone's work page asks for them.
protocol PhoneGrabDrafting: Sendable {
    var moveCount: Int { get }
    func units(at point: CGPoint?, reach: Double?) async throws -> (units: [GrabUnit], picked: Int?)
    func layers(instructions: [Int]) async throws -> GrabLayers
    func shifted(lines: [Int], to destination: GrabDestination) async throws -> (draft: any PhoneGrabDrafting, dx: Double, dy: Double)
}

/// Where the page's drafts come from and go to.
struct PhoneGrabSource {
    let open: @MainActor (_ workID: String) async throws -> any PhoneGrabDrafting
    let save: @MainActor (any PhoneGrabDrafting) async throws -> SavedWork
    let describe: @MainActor (any Error) -> String
}

struct HostGrabDraft: PhoneGrabDrafting {
    let host: PipelineHost
    let draft: GrabDraft
    var moveCount: Int { draft.moveCount }

    func units(at point: CGPoint?, reach: Double?) async throws -> (units: [GrabUnit], picked: Int?) {
        try await host.grabUnits(draft, at: point, reach: reach)
    }
    func layers(instructions: [Int]) async throws -> GrabLayers { try await host.grabLayers(draft, instructions: instructions) }
    func shifted(lines: [Int], to destination: GrabDestination) async throws -> (draft: any PhoneGrabDrafting, dx: Double, dy: Double) {
        let moved = try await host.shifted(draft, lines: lines, to: destination)
        return (HostGrabDraft(host: host, draft: moved.draft), moved.dx, moved.dy)
    }
}

extension PhoneGrabSource {
    @MainActor init(model: AppModel) {
        self.init(open: { try await model.openGrab(workID: $0) }, save: { draft in
            guard let draft = draft as? HostGrabDraft else { throw HostError("grab_unavailable") }
            return try await model.saveGrab(draft.draft)
        }, describe: { model.phoneDrawingFailureText(model.failureMessage($0)) })
    }
}

/// Between the finger on the screen and the fractions of the paper the core moves things by.
enum PhoneGrabGeometry {
    /// How far from a thing a finger still takes it, in points.
    static let reach: CGFloat = 14

    /// Where `ArtworkCanvas`'s viewer shows the paper, zoom and pan included.
    static func paper(in area: CGSize, savedAspect: Double?, image: CGSize, viewport: CanvasViewport) -> CGRect? {
        guard area.width > 0, area.height > 0, image.width > 0, image.height > 0 else { return nil }
        let own = image.width / image.height
        let box = CanvasInteraction.viewerPaper(in: area, aspect: savedAspect.map { CGFloat($0) } ?? own)
        return CanvasInteraction.zoomedPicture(CanvasInteraction.fittedPicture(aspect: own, in: box), area: area,
                                               scale: viewport.scale, offset: viewport.offset)
    }

    static func point(_ location: CGPoint, on paper: CGRect) -> CGPoint? {
        guard paper.contains(location) else { return nil }
        return CGPoint(x: (location.x - paper.minX) / paper.width, y: (location.y - paper.minY) / paper.height)
    }

    static func reach(on paper: CGRect) -> Double { Double(reach / min(paper.width, paper.height)) }

    static func distance(from start: CGPoint, to end: CGPoint, on paper: CGRect) -> CGSize {
        CGSize(width: (end.x - start.x) / paper.width, height: (end.y - start.y) / paper.height)
    }

    static func bounded(_ move: CGSize, for piece: GrabPiece) -> CGSize {
        CGSize(width: min(piece.dx.upperBound, max(piece.dx.lowerBound, move.width)),
               height: min(piece.dy.upperBound, max(piece.dy.lowerBound, move.height)))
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

    struct Picture {
        let below: CGImage?, held: CGImage, above: CGImage?
        let glow: PhoneGrabGlow?
        /// The move `held` was drawn with.
        var drawnAt = CGSize.zero
        /// Where the held thing stays while the pictures of another hold are drawn; nil follows the finger.
        var rest: CGSize?

        /// How far from where it was drawn the held thing stands when it is moved by `move`.
        func way(to move: CGSize) -> CGSize {
            let move = rest ?? move
            return CGSize(width: move.width - drawnAt.width, height: move.height - drawnAt.height)
        }
    }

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
                try await draw(layers, at: at, renderer: renderer, pixels: pixels)
            } catch {
                if !Task.isCancelled { message = text(error) }
            }
        }
    }

    private func drop() {
        drawing?.cancel(); drawing = nil
        held = nil; picture = nil; move = .zero
    }

    @MainActor private final class Frames {
        let count: Int, at: CGSize, fineOnly: Bool
        var images: [Int: CGImage] = [:]
        var glow: PhoneGrabGlow?
        init(count: Int, at: CGSize, fineOnly: Bool) { self.count = count; self.at = at; self.fineOnly = fineOnly }
    }

    /// The coarse three replace the picture together, then each its own finer one.
    private func draw(_ layers: GrabLayers, at: CGSize, renderer: DisplayRenderer, pixels: (width: UInt32, height: UInt32)) async throws {
        let parts = [layers.below, layers.held, layers.above].enumerated().compactMap { index, svg in svg.map { (index, $0) } }
        // The same thing is already on the page: a coarse picture would only blur it.
        let frames = Frames(count: parts.count, at: at, fineOnly: picture != nil && picture?.rest == nil)
        try await withThrowingTaskGroup(of: Void.self) { group in
            for (index, svg) in parts {
                let stream = renderer.whole(svg: svg, width: pixels.width, height: pixels.height)
                group.addTask { try await self.collect(stream, at: index, into: frames) }
            }
            try await group.waitForAll()
        }
    }

    private func collect(_ stream: AsyncThrowingStream<DisplayRenderer.Frame, any Error>, at index: Int, into frames: Frames) async throws {
        var last: CGImage?
        for try await frame in stream {
            if frames.fineOnly { last = frame.image } else { try await show(frame.image, at: index, of: frames) }
        }
        if let last { try await show(last, at: index, of: frames) }
    }

    private func show(_ image: CGImage, at index: Int, of frames: Frames) async throws {
        if index == 1 { frames.glow = await Task.detached { [zoom] in PhoneGrabGlow(image, zoom: zoom) }.value }
        try Task.checkCancellation()
        frames.images[index] = image
        if frames.images.count == frames.count, let held = frames.images[1] {
            picture = Picture(below: frames.images[0], held: held, above: frames.images[2], glow: frames.glow, drawnAt: frames.at)
        }
    }
}

/// The held thing's own shape, widened twice: a light rim outside a colored one shows on any ground. The shape itself is
/// cut out, so that thin paint keeps its color while it is held.
struct PhoneGrabGlow: @unchecked Sendable {
    let rim: CGImage, color: CGImage

    init?(_ image: CGImage, zoom: CGFloat = 1) {
        let zoom = max(1, zoom), side = 640 * min(zoom, 2)
        guard let small = Self.spread(image, side: side, radius: 0), let solid = Self.solid(small),
              let color = Self.spread(solid, side: side, radius: 0.006 / zoom, cut: solid),
              let rim = Self.spread(solid, side: side, radius: 0.011 / zoom, cut: solid) else { return nil }
        self.rim = rim; self.color = color
    }

    /// The shape with even its thinnest paint made opaque: each pass lays the picture over itself.
    private static func solid(_ image: CGImage) -> CGImage? {
        var image = image
        for _ in 0..<7 {
            guard let twice = spread(image, side: .infinity, radius: 0, twice: true) else { return nil }
            image = twice
        }
        return image
    }

    private static func spread(_ image: CGImage, side: CGFloat, radius: CGFloat, twice: Bool = false, cut: CGImage? = nil) -> CGImage? {
        let scale = min(1, side / CGFloat(max(image.width, image.height)))
        let size = CGSize(width: max(1, (CGFloat(image.width) * scale).rounded()), height: max(1, (CGFloat(image.height) * scale).rounded()))
        guard let context = CGContext(data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8, bytesPerRow: 0,
                                      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        context.interpolationQuality = .high
        let frame = CGRect(origin: .zero, size: size), distance = max(size.width, size.height) * radius
        context.draw(image, in: frame)
        if twice { context.draw(image, in: frame) }
        if distance > 0 {
            for step in 0..<16 {
                let angle = CGFloat(step) * .pi / 8, reach = step.isMultiple(of: 2) ? distance : distance * 0.6
                context.draw(image, in: frame.offsetBy(dx: cos(angle) * reach, dy: sin(angle) * reach))
            }
        }
        if let cut {
            context.setBlendMode(.destinationOut)
            context.draw(cut, in: frame)
        }
        return context.makeImage()
    }
}
