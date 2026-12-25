import CoreGraphics
import Foundation
import InkuHost
import InkuPersistence

/// Moving things of the work on the Mac's and the iPad's canvas, until the picture is kept or put back: the Web's
/// `GrabSession`. It knows nothing of the screen; points and lengths are fractions of the paper, and time comes from
/// `after`. Nothing is saved before `keep`. An answer that comes after the session, the press or the pointed place has
/// changed is dropped.
@MainActor @Observable
final class GrabSession {
    /// `saved` lasts until the new work's own picture stands on the canvas.
    enum Phase: Equatable { case off, entering, on, saving, saved }

    enum Notice: Equatable {
        case nothingHere, nothingToMove, fitted, tooOld, unrecorded, cannotPlace, alreadyThere, full, busy, gone, failed(String)

        /// True of the whole picture, not of the last step.
        var lasts: Bool { [.nothingToMove, .fitted, .tooOld, .unrecorded, .full].contains(self) }
        /// What may pass: entering can be tried again.
        var passes: Bool { if case .failed = self { true } else { self == .busy } }
    }

    /// What the last step came to. `place` is nil for a pull, and for a thing stopped short of its place.
    struct Result: Equatable { let unit: GrabUnit, place: GrabPlace? }

    /// The thing moved last, with its lines and range as they were when it was taken. `base` is the draft without its
    /// own move; the whole of that move is always asked of it.
    struct Held {
        let unit: GrabUnit
        let base: any GrabDrafting
        var together = true
        var piece: GrabPiece { together ? unit.together : unit.alone }
    }

    /// The frame around the thing pointed at, chosen or held. `rests`: it only names what the band's two choices act on.
    struct Frame: Equatable { let box: CGRect, move: CGSize, rests: Bool }

    enum Reach { case ok, short, stuck }
    /// What an Escape did, or what it asks for: `leave` is for the caller, who asks about `hasUnkeptMoves` and ends.
    enum EscapeStep { case cancelledPull, closedList, leave, none }

    /// How the pictures are drawn. `draw` may show a coarse picture first, unless only the fine one is asked for.
    struct Painter {
        let draw: @MainActor (_ layers: GrabLayers, _ at: CGSize, _ fineOnly: Bool, _ canvas: Canvas, _ show: @escaping @MainActor (GrabPicture) -> Void) async throws -> Void
        /// Draws the saved work ahead, so that it is there as soon as the canvas asks for it.
        let prepare: @MainActor (_ svg: String, _ canvas: Canvas) async -> Void
    }

    /// The pixels of the picture on the canvas, and how much larger the canvas shows it.
    struct Canvas: Equatable { var width: UInt32 = 1024, height: UInt32 = 1024, zoom: CGFloat = 1 }

    /// Runs something later; the answer takes it back.
    typealias After = @MainActor (_ delay: Duration, _ run: @escaping @MainActor () -> Void) -> @MainActor () -> Void

    struct Outcome {
        /// Puts the saved work on the canvas.
        let saved: @MainActor (SavedWork) async -> Void
        /// The author went on to something else while it was saved: it is there, and is not opened.
        let savedAway: @MainActor (SavedWork) -> Void
        /// The same, and it could not be saved.
        let lost: @MainActor (Notice) -> Void
    }

    static let hoverRest = Duration.milliseconds(120), wayBack = Duration.milliseconds(200), slowAfter = Duration.milliseconds(300)
    /// Long enough for the longest refusal to be read out.
    static let noticeShown = Duration.seconds(7)
    static let shownAtLatest = Duration.seconds(8)
    /// As many moves as one work takes (the Server's limit).
    static let mostMoves = 32

    // MARK: What is shown

    private(set) var phase = Phase.off
    private(set) var workID: String?
    /// The things that can be moved, as they stand now.
    private(set) var units: [GrabUnit] = []
    private(set) var held: Held?
    /// The held thing's whole move, on top of `held.base`.
    private(set) var move = CGSize.zero
    private(set) var pointed: GrabUnit?
    /// The held thing follows `move` in it; there while a thing is pulled and until its move is drawn.
    private(set) var layers: GrabPicture?
    /// The picture with every move, at rest; nil while nothing is moved.
    private(set) var whole: GrabPicture?
    private(set) var notice: Notice?
    private(set) var result: Result?
    /// The thing goes back by itself, so its way there is shown; `returns` is raised with each.
    private(set) var goingBack = false
    private(set) var returns = 0
    private(set) var dragging = false
    /// A move is being drawn; the next waits for it.
    private(set) var settling = false
    /// That move is taking its time.
    private(set) var slow = false
    /// Entering failed for now; it can be tried again.
    private(set) var stalled = false
    private(set) var listOpen = false
    /// The thing chosen in the list.
    private(set) var chosen: GrabUnit?
    private(set) var moveCount = 0

    var isOpen: Bool { phase != .off }
    /// Things can be taken, moved and changed now.
    var ready: Bool { phase == .on && !settling && press == nil && current != nil }
    var canMove: Bool { !units.isEmpty }
    var canKeep: Bool { ready && moveCount > 0 }
    var showsScope: Bool { held.map { $0.unit.alone.lines != $0.unit.together.lines } ?? false }
    /// The new work is being saved, or its picture awaited: it cannot be left by the band.
    var isKeeping: Bool { phase == .saving || phase == .saved }
    /// A save is not answered yet, also one the author did not wait for: ending the app now may lose it.
    var hasSavesUnderWay: Bool { saves > 0 }
    /// Moves that leaving would lose: also one still pulled or drawn, but not those being kept.
    var hasUnkeptMoves: Bool {
        guard !isKeeping else { return false }
        return pendingCount ?? moveCount > 0 || press.map { $0.lifted != .cancelled && !Self.isStill($0.way) } ?? false
    }

    /// The same as one of the author's boxes (Web `grab.writing`).
    var writing: WritingBox? { hasUnkeptMoves ? WritingBox(text: "\(max(1, pendingCount ?? moveCount))") : nil }

    /// Over the saved picture; nil while that one is right as it is.
    var picture: GrabPicture? { layers ?? whole }
    var frame: Frame? {
        // The chosen thing as it is now: it may have been moved since it was chosen.
        let listed = listOpen ? units.first { $0.id == chosen?.id } : nil
        guard phase == .on, layers == nil else { return nil }
        if dragging, let held { return Frame(box: held.piece.box, move: move, rests: false) }
        if let other = pointed ?? listed, other.id != held?.unit.id { return Frame(box: other.together.box, move: .zero, rests: false) }
        guard let held, pointed != nil || settling || showsScope else { return nil }
        return Frame(box: held.piece.box, move: move, rests: pointed == nil && !settling)
    }

    // MARK: Kept to itself

    /// One press of the pointer, from down until what it did is settled.
    private final class Press {
        enum Lift { case no, dropped, cancelled }
        var way = CGSize.zero
        /// Where the thing stood when it was taken; nil until the thing is known.
        var start: CGSize?
        var before: (held: Held?, move: CGSize) = (nil, .zero)
        var lifted = Lift.no
        let onNothing: @MainActor (_ down: Bool) -> Bool
        init(onNothing: @escaping @MainActor (Bool) -> Bool) { self.onNothing = onNothing }
    }

    private enum Answer { case unit(GrabUnit?), dropped, failed(any Error) }
    private struct Question { let point: CGPoint, reach: Double, tell: @MainActor (Answer) -> Void }
    private enum Goal { case way(CGSize), place(GrabPlace) }

    private var press: Press?
    /// The moves there will be once the one under way is drawn: lost with the session like the drawn ones.
    private var pendingCount: Int?
    private var saves = 0
    private var current: (any GrabDrafting)? { didSet { moveCount = current?.moveCount ?? 0; edition += 1 } }
    var draftForChecks: (any GrabDrafting)? { current }
    /// The work without a move, and its things.
    @ObservationIgnored private var entered: (draft: any GrabDrafting, units: [GrabUnit])?
    /// Another for each set of moves.
    @ObservationIgnored private var edition = 0
    @ObservationIgnored private var epoch = 0
    @ObservationIgnored private var savedID: String?
    /// What `whole` was drawn from, for the same thing taken again and for another zoom.
    @ObservationIgnored private var wholeParts: (layers: GrabLayers, instructions: [Int])?
    @ObservationIgnored private var hit: (point: CGPoint, reach: Double, unit: GrabUnit?)?
    /// Where things are asked for: one question at a time, and only the last of those that wait for it.
    @ObservationIgnored private var asking = false
    @ObservationIgnored private var waiting: Question?
    @ObservationIgnored private var hovers = 0
    /// The thing the notice is about.
    @ObservationIgnored private var noticeUnit: Int?
    @ObservationIgnored private var cancelHover: (@MainActor () -> Void)?
    @ObservationIgnored private var cancelNotice: (@MainActor () -> Void)?
    @ObservationIgnored private var cancelSlow: (@MainActor () -> Void)?
    @ObservationIgnored private var cancelEnd: (@MainActor () -> Void)?
    @ObservationIgnored private var cancelBack: (@MainActor () -> Void)?
    @ObservationIgnored private var isBack: (@MainActor () -> Void)?
    @ObservationIgnored private var splitting: Task<Void, Never>?
    @ObservationIgnored private var settlement: Task<Void, Never>?
    @ObservationIgnored private var redrawing: Task<Void, Never>?

    @ObservationIgnored private let source: GrabSource
    @ObservationIgnored private let painter: Painter
    @ObservationIgnored private let outcome: Outcome
    @ObservationIgnored private let after: After

    /// Set by the canvas; the moved picture is drawn again for another size or zoom.
    var canvas = Canvas() { didSet { if canvas != oldValue { redraw() } } }

    init(source: GrabSource, painter: Painter, outcome: Outcome, after: @escaping After = GrabSession.later) {
        self.source = source; self.painter = painter; self.outcome = outcome; self.after = after
    }

    static let later: After = { delay, run in
        let task = Task {
            try? await Task.sleep(for: delay)
            if !Task.isCancelled { run() }
        }
        return { task.cancel() }
    }

    // MARK: In and out

    func begin(workID: String) {
        guard !isOpen else { return }
        self.workID = workID
        enter()
    }

    /// Enters once more, after `stalled`.
    func again() { if stalled, phase == .on { enter() } }

    private func enter() {
        guard let workID else { return }
        epoch += 1
        let epoch = epoch
        phase = .entering
        stalled = false
        quiet()
        Task {
            do {
                let draft = try await source.open(workID)
                let units = try await draft.units(at: nil, reach: nil).units
                guard epoch == self.epoch else { return }
                entered = (draft, units)
                current = draft
                self.units = units
                if !canMove { say(.nothingToMove) }
            } catch {
                guard epoch == self.epoch else { return }
                let notice = notice(for: error)
                stalled = notice.passes
                say(notice, stays: true)
            }
            phase = .on
        }
    }

    /// Puts the saved picture back, without asking. A save already sent goes on, but opens nothing.
    func end() {
        epoch += 1
        splitting?.cancel(); settlement?.cancel(); redrawing?.cancel()
        for cancel in [cancelHover, cancelSlow, cancelEnd, cancelBack] { cancel?() }
        cancelHover = nil; cancelSlow = nil; cancelEnd = nil; cancelBack = nil; isBack = nil
        splitting = nil; settlement = nil; redrawing = nil
        quiet()
        let waiting = waiting
        self.waiting = nil; asking = false; hovers += 1
        press = nil; pendingCount = nil; hit = nil; savedID = nil; workID = nil
        current = nil; entered = nil; units = []
        held = nil; pointed = nil; chosen = nil
        move = .zero
        dragging = false; settling = false; slow = false; stalled = false; listOpen = false; goingBack = false
        layers = nil; whole = nil; wholeParts = nil
        phase = .off
        waiting?.tell(.dropped)
    }

    /// The work on the canvas is this one now, or none that can be moved (nil): of another work, the moves end.
    func follow(workID: String?) {
        if isOpen, workID != self.workID, phase != .saved || workID != savedID { end() }
    }

    /// The picture of this work stands on the canvas.
    func pictureShown(workID: String?) {
        if phase == .saved, workID == savedID { end() }
    }

    func escape() -> EscapeStep {
        guard isOpen else { return .none }
        if cancelPull() { return .cancelledPull }
        if listOpen { showList(false); return .closedList }
        return isKeeping ? .none : .leave
    }

    // MARK: The pointer

    /// The pointer stopped over the picture, or left it (nil). Not for a finger.
    func hover(at point: CGPoint?, reach: Double = 0) {
        guard press == nil else { return }
        cancelHover?()
        cancelHover = nil
        hovers += 1
        let hover = hovers
        if point.map({ isOverPointed($0, reach) }) != true { pointed = nil }
        guard let point, ready else { return }
        if let hit = known(at: point) { return self.point(at: hit.unit) }
        cancelHover = after(Self.hoverRest) { [weak self] in
            guard let self, ready else { return }
            pick(at: point, reach: reach) { [weak self] answer in
                guard let self, case .unit(let unit) = answer, ready, hovers == hover else { return }
                self.point(at: unit)
            }
        }
    }

    private func point(at unit: GrabUnit?) {
        pointed = unit
        if let unit, unit.id != noticeUnit { hush() }
    }

    /// The pointer is still where the pointed thing may be; past that, its light goes before the next answer.
    private func isOverPointed(_ point: CGPoint, _ reach: Double) -> Bool {
        pointed?.together.box.insetBy(dx: -reach, dy: -reach).contains(point) ?? false
    }

    /// False when nothing can be taken now. `onNothing` is told that nothing to hold is here, and whether the pointer is
    /// still pressed; true when the pointer does something else instead (the paper is moved), else the notice says it.
    /// It may be called before this returns: what is here can be known already.
    @discardableResult
    func down(at point: CGPoint, reach: Double, onNothing: @escaping @MainActor (_ down: Bool) -> Bool = { _ in false }) -> Bool {
        guard ready, canMove else { return false }
        arrive()
        cancelHover?()
        cancelHover = nil
        let press = Press(onNothing: onNothing)
        self.press = press
        quiet()
        if let hit = known(at: point) { take(press, hit.unit); return true }
        pick(at: point, reach: reach) { [weak self] answer in
            guard let self, self.press === press else { return }
            switch answer {
            case .unit(let unit): take(press, unit)
            case .dropped: self.press = nil
            case .failed(let error): self.press = nil; say(notice(for: error))
            }
        }
        return true
    }

    /// How far the pointer is from where it went down.
    func drag(_ way: CGSize) {
        guard let press, press.lifted == .no else { return }
        press.way = way
        // Read by `hasUnkeptMoves`.
        self.press = press
        pull()
    }

    func lift(cancelled: Bool = false) {
        guard let press, press.lifted == .no else { return }
        press.lifted = cancelled ? .cancelled : .dropped
        // Before the thing is known, taking it settles this too.
        if press.start != nil { settle(press) }
    }

    /// Takes back a pull under way: for an Escape, a second finger. True when there was one.
    @discardableResult
    func cancelPull() -> Bool {
        guard press != nil else { return false }
        lift(cancelled: true)
        return true
    }

    private func take(_ press: Press, _ unit: GrabUnit?) {
        guard self.press === press else { return }
        guard let unit else {
            self.press = nil
            pointed = nil
            if press.lifted != .cancelled, !press.onNothing(press.lifted == .no) { say(.nothingHere) }
            return
        }
        guard press.lifted != .cancelled, let next = holding(unit), !isFull(for: unit) else { self.press = nil; return }
        press.before = (held, move)
        if held?.unit.id != unit.id { move = .zero }
        held = next
        pointed = nil
        press.start = move
        pull()
        if press.lifted == .dropped { return settle(press) }
        dragging = true
        split(press, next)
    }

    /// Holding the thing moved last goes on with its move; another thing starts on top of all of them.
    private func holding(_ unit: GrabUnit) -> Held? {
        if let held, held.unit.id == unit.id { return held }
        return current.map { Held(unit: unit, base: $0) }
    }

    /// Another thing would be one move more than a work takes. The same thing's go on being one.
    private func isFull(for unit: GrabUnit) -> Bool {
        guard held?.unit.id != unit.id, moveCount >= Self.mostMoves else { return false }
        say(.full)
        return true
    }

    private func pull() {
        guard let press, let start = press.start, let held else { return }
        move = GrabGeometry.bounded(CGSize(width: start.width + press.way.width, height: start.height + press.way.height), for: held.piece)
    }

    /// The picture in three. Until it comes, and if it does not, only a frame moves.
    private func split(_ press: Press, _ held: Held) {
        guard let current, let at = press.start else { return }
        // Put down last, it is in three already.
        if var whole, wholeParts?.instructions == held.piece.instructions, Self.isSame(whole.drawnAt, at) {
            whole.rest = nil
            layers = whole
            return
        }
        splitting = Task { [canvas] in
            do {
                let parts = try await current.layers(instructions: held.piece.instructions)
                try Task.checkCancellation()
                try await painter.draw(parts, at, false, canvas) { if self.press === press { self.layers = $0 } }
            } catch { /* The frame goes on alone; letting go says what is wrong. */ }
        }
    }

    private func settle(_ press: Press) {
        guard let held, let start = press.start else { return }
        self.press = nil
        dragging = false
        splitting?.cancel()
        if press.lifted == .cancelled { goBack(to: press.before) }
        else if Self.isSame(move, start) { move = start; layers = nil }
        else { settle(held, .way(move), before: press.before) }
    }

    private func goBack(to before: (held: Held?, move: CGSize)) {
        guard layers != nil else { held = before.held; move = before.move; return }
        // The parts belong to the thing that was held; the earlier one is named again once it is back.
        move = held?.unit.id == before.held?.unit.id ? before.move : .zero
        goingBack = true
        returns += 1
        isBack = { [weak self] in
            self?.goingBack = false
            self?.layers = nil
            self?.held = before.held
            self?.move = before.move
        }
        cancelBack = after(Self.wayBack) { [weak self] in self?.arrive() }
    }

    /// Ends the way back at once: the next step starts from where the thing belongs.
    private func arrive() {
        guard goingBack else { return }
        cancelBack?()
        cancelBack = nil
        isBack?()
        isBack = nil
    }

    /// What is here, when it has been asked already with these moves.
    private func known(at point: CGPoint) -> (point: CGPoint, reach: Double, unit: GrabUnit?)? {
        hit.flatMap { hypot($0.point.x - point.x, $0.point.y - point.y) <= $0.reach / 4 ? $0 : nil }
    }

    /// The thing under a point, by the shape of its marks.
    private func pick(at point: CGPoint, reach: Double, tell: @escaping @MainActor (Answer) -> Void) {
        let earlier = waiting
        waiting = Question(point: point, reach: reach, tell: tell)
        earlier?.tell(.dropped)
        guard !asking else { return }
        asking = true
        Task { await askWhere(epoch: epoch) }
    }

    /// The core answers one question after another, so one nobody waits for is not asked.
    private func askWhere(epoch: Int) async {
        while epoch == self.epoch, let question = waiting, let draft = current {
            let edition = edition
            waiting = nil
            if let hit = known(at: question.point) { question.tell(.unit(hit.unit)); continue }
            do {
                let answer = try await draft.units(at: question.point, reach: question.reach)
                guard epoch == self.epoch, edition == self.edition else { question.tell(.dropped); continue }
                units = answer.units
                let unit = answer.picked.flatMap { id in answer.units.first { $0.id == id } }
                hit = (question.point, question.reach, unit)
                question.tell(.unit(unit))
            } catch {
                question.tell(epoch == self.epoch ? .failed(error) : .dropped)
            }
        }
        if epoch == self.epoch { asking = false }
    }

    // MARK: The band and the list

    /// Opens or closes the list. Opened, it stands at the thing moved last, or at the first.
    func showList(_ open: Bool) {
        listOpen = open
        if open { chosen = held?.unit ?? units.first }
        hush()
    }

    /// Names a thing in the list; it is not moved.
    func choose(_ unit: GrabUnit?) {
        chosen = unit
        hush()
    }

    /// What asking for a place would come to, from where the thing is now: it goes there, stops short of it at the
    /// paper's edge, or cannot move toward it.
    func reach(_ unit: GrabUnit, to place: GrabPlace) -> Reach {
        guard let next = holding(unit) else { return .stuck }
        let own = next.unit.alone.box, target = place.target
        let way = GrabGeometry.bounded(CGSize(width: target.x.map { $0 - own.midX } ?? 0, height: target.y.map { $0 - own.midY } ?? 0), for: next.piece)
        if Self.isAt(next, way, place) { return .ok }
        return Self.isStill(way) || Self.isSame(way, held?.unit.id == unit.id ? move : .zero) ? .stuck : .short
    }

    /// The same move with, or without, what lies over the thing.
    func setTogether(_ together: Bool) {
        guard ready else { return }
        arrive()
        guard let held, held.together != together else { return }
        var next = held
        next.together = together
        quiet()
        if Self.isStill(move) { self.held = next; return }
        settle(next, .way(GrabGeometry.bounded(move, for: next.piece)), before: (held, move))
    }

    /// Moves a thing to one of the nine places, without the picture.
    func place(_ unit: GrabUnit, at place: GrabPlace) {
        guard ready else { return }
        arrive()
        quiet()
        guard let next = holding(unit), !isFull(for: unit) else { return }
        if reach(unit, to: place) == .stuck { return say(.cannotPlace, about: unit.id) }
        settle(next, .place(place), before: (held, move))
    }

    // MARK: Drawing a move

    /// Draws the held thing's move and shows it, or goes back to where it was and says why.
    private func settle(_ next: Held, _ goal: Goal, before: (held: Held?, move: CGSize)) {
        let epoch = epoch
        settling = true
        pointed = nil
        hit = nil
        if case .way(let way) = goal, Self.isStill(way) { pendingCount = next.base.moveCount } else { pendingCount = next.base.moveCount + 1 }
        cancelSlow = after(Self.slowAfter) { [weak self] in if self?.settling == true { self?.slow = true } }
        settlement = Task {
            await carry(next, goal, before: before, epoch: epoch)
            guard epoch == self.epoch else { return }
            cancelSlow?()
            cancelSlow = nil
            settling = false; slow = false
            pendingCount = nil
        }
    }

    private func carry(_ next: Held, _ goal: Goal, before: (held: Held?, move: CGSize), epoch: Int) async {
        var place: GrabPlace?
        if case .place(let at) = goal { place = at }
        let goesOn = before.held?.unit.id == next.unit.id && !Self.isStill(before.move)
        do {
            var draft = next.base, last = CGSize.zero
            switch goal {
            case .way(let way) where Self.isStill(way): break
            case .way(let way):
                let moved = try await next.base.shifted(lines: next.piece.lines, to: .by(dx: way.width, dy: way.height))
                (draft, last) = (moved.draft, CGSize(width: moved.dx, height: moved.dy))
            case .place(let at):
                do {
                    let moved = try await next.base.shifted(lines: next.piece.lines, to: .place(at.rawValue, about: next.unit.alone.lines))
                    (draft, last) = (moved.draft, CGSize(width: moved.dx, height: moved.dy))
                } catch where notice(for: error) == .alreadyThere {
                    // No move at all: the place is where it stood before it was ever moved, or it cannot go toward it.
                    guard Self.isAt(next, .zero, at) else { throw HostError("undrawable") }
                    guard goesOn else { throw error }
                }
                if goesOn, Self.isSame(last, before.move) {
                    guard epoch == self.epoch else { return }
                    return say(Self.isAt(next, last, at) ? .alreadyThere : .cannotPlace, about: next.unit.id)
                }
            }
            guard epoch == self.epoch else { return }
            if draft.moveCount == 0, let entered {
                adopt(entered.draft, entered.units, nil, nil)
            } else {
                let units = try await draft.units(at: nil, reach: nil).units
                let parts = try await draft.layers(instructions: next.piece.instructions)
                var drawn: GrabPicture?
                try await painter.draw(parts, last, true, canvas) { drawn = $0 }
                guard epoch == self.epoch else { return }
                guard drawn != nil else { throw HostError("grab_unavailable") }
                drawn?.rest = last
                adopt(draft, units, drawn, (parts, next.piece.instructions))
            }
            held = next
            move = last
            // Stopped at the paper's edge, it is not at the place that was asked for.
            result = Result(unit: next.unit, place: place.flatMap { Self.isAt(next, last, $0) ? $0 : nil })
        } catch {
            guard epoch == self.epoch else { return }
            say(notice(for: error), about: next.unit.id)
            goBack(to: before)
        }
    }

    private func adopt(_ draft: any GrabDrafting, _ units: [GrabUnit], _ picture: GrabPicture?, _ parts: (layers: GrabLayers, instructions: [Int])?) {
        redrawing?.cancel()
        current = draft
        self.units = units
        hit = nil
        whole = picture
        wholeParts = parts
        layers = nil
    }

    private func redraw() {
        redrawing?.cancel()
        guard let parts = wholeParts, let at = whole?.drawnAt else { return }
        redrawing = Task { [canvas, edition] in
            try? await painter.draw(parts.layers, at, true, canvas) { picture in
                guard edition == self.edition, !Task.isCancelled else { return }
                self.whole = picture
                self.whole?.rest = at
            }
        }
    }

    // MARK: Keeping

    /// One new work with every move. The author may go on to something else meanwhile; it is saved all the same.
    func keep() {
        guard canKeep, let draft = current else { return }
        arrive()
        let epoch = epoch
        phase = .saving
        listOpen = false
        pointed = nil
        quiet()
        saves += 1
        Task {
            do {
                let saved = try await source.save(draft)
                saves -= 1
                guard epoch == self.epoch else { return outcome.savedAway(saved) }
                await painter.prepare(saved.svg, canvas)
                guard epoch == self.epoch else { return outcome.savedAway(saved) }
                savedID = saved.id
                phase = .saved
                await outcome.saved(saved)
                if epoch == self.epoch, phase == .saved { cancelEnd = after(Self.shownAtLatest) { self.end() } }
            } catch {
                saves -= 1
                let notice = notice(for: error, keeping: true)
                guard epoch == self.epoch else { return outcome.lost(notice) }
                phase = .on
                // Stopped by the author, there is nothing to say.
                if !(error is CancellationError) { say(notice, stays: true) }
            }
        }
    }

    // MARK: Words

    private func say(_ notice: Notice, about unit: Int? = nil, stays: Bool? = nil) {
        quiet()
        self.notice = notice
        noticeUnit = unit
        if !(stays ?? notice.lasts) { cancelNotice = after(Self.noticeShown) { [weak self] in self?.hush() } }
    }

    /// Takes back what was said about the last step; what is true of the whole picture stays.
    private func hush() {
        guard let cancel = cancelNotice else { return }
        cancel()
        cancelNotice = nil
        notice = nil
    }

    /// A new step: nothing said before it holds.
    private func quiet() {
        cancelNotice?()
        cancelNotice = nil
        notice = nil; result = nil; noticeUnit = nil
    }

    private func notice(for error: any Error, keeping: Bool = false) -> Notice {
        switch (error as? HostError)?.code {
        case "undrawable", "no_numeric_place", "unknown_place": .cannotPlace
        case "unchanged": .alreadyThere
        case "fitted": .fitted
        case "old_score": .tooOld
        case "busy", "authoring_busy_or_unavailable": .busy
        case "work_not_found", "lineage_parent_unavailable": keeping ? .gone : .unrecorded
        case "saved_work_changed_or_unavailable", "saved_performance_context_unavailable", "saved_performance_context_invalid",
             "saved_refinement_options_unavailable", "saved_authoring_context_unavailable", "grab_unavailable", "no_chunk", "paper": .unrecorded
        default: .failed(source.describe(error))
        }
    }

    // MARK: Lengths

    /// The core keeps four decimals; less than that is no move.
    private static func isStill(_ way: CGSize) -> Bool { abs(way.width) < 0.00005 && abs(way.height) < 0.00005 }
    private static func isSame(_ a: CGSize, _ b: CGSize) -> Bool { isStill(CGSize(width: a.width - b.width, height: a.height - b.height)) }
    /// Whether the held thing's own middle is at a place, once moved this way.
    private static func isAt(_ held: Held, _ way: CGSize, _ place: GrabPlace) -> Bool { place.holds(held.unit.alone.box.offsetBy(dx: way.width, dy: way.height)) }
}

// MARK: - The app's own drafts and pictures

extension GrabSource {
    /// The Mac's and the iPad's: a work drawn before Score 0.10 is refused, as the Web does.
    @MainActor static func canvas(_ model: AppModel) -> GrabSource {
        // The model owns the session.
        GrabSource(open: { [weak model] id in
            guard let model else { throw HostError("authoring_busy_or_unavailable") }
            guard let work = try await model.auxiliaryDatabase().work(id: id) else { throw HostError("work_not_found") }
            guard !isTooOld(score: work.score) else { throw HostError("old_score") }
            return try await model.openGrab(workID: id)
        }, save: { [weak model] draft in
            guard let model, let draft = draft as? HostGrabDraft else { throw HostError("grab_unavailable") }
            return try await model.saveGrab(draft.draft)
        }, describe: { [weak model] error in
            guard let model else { return "" }
            let text = model.failureMessage(error)
            // A bare code tells the author nothing.
            guard text.range(of: "^[a-z][a-z0-9_]*$", options: .regularExpression) != nil else { return text }
            return model.display.label("処理できませんでした。もう一度試してください。", "This could not be done. Try again.")
        })
    }

    static func isTooOld(score: String) -> Bool {
        struct Edition: Decodable { let version: String }
        guard let version = try? JSONDecoder().decode(Edition.self, from: Data(score.utf8)).version else { return true }
        let numbers = version.split(separator: ".", omittingEmptySubsequences: false).map { Int($0) }
        guard numbers.count == 3, let major = numbers[0], let minor = numbers[1], numbers[2] != nil else { return true }
        return (major, minor) < (0, 10)
    }
}

extension GrabSession.Painter {
    init(renderer: DisplayRenderer) {
        self.init(draw: { layers, at, fineOnly, canvas, show in
            try await GrabPainter.draw(layers, at: at, fineOnly: fineOnly, renderer: renderer, pixels: (canvas.width, canvas.height),
                                       zoom: { canvas.zoom }, show: show)
        }, prepare: { svg, canvas in
            do { for try await _ in renderer.whole(svg: svg, width: canvas.width, height: canvas.height) {} } catch { /* The canvas draws it itself and says so. */ }
        })
    }
}

/// The words of the band.
@MainActor enum GrabCopy {
    static func text(_ notice: GrabSession.Notice, display: DisplaySettings) -> String {
        if case .failed(let reason) = notice { return reason }
        return display.webCopy("grabNotice.\(notice)", "")
    }

    /// What was moved, and where to when it was sent to a place. A thing without a title is not named.
    static func text(_ result: GrabSession.Result, display: DisplaySettings) -> String {
        let name = cut(result.unit.title ?? ""), place = result.place?.name(language: display.preferences.language)
        switch (name.isEmpty, place) {
        case (true, nil): return display.webCopyFormat("grabMoved.unnamed", "")
        case (true, let place?): return display.webCopyFormat("grabMovedTo.unnamed", "", place)
        case (false, nil): return display.webCopyFormat("grabMoved", "", name)
        case (false, let place?): return display.webCopyFormat("grabMovedTo", "", name, place)
        }
    }

    /// A name cut to fit a line.
    static func cut(_ title: String) -> String {
        let name = title.trimmingCharacters(in: .whitespacesAndNewlines).unicodeScalars
        return name.count > 16 ? String(String.UnicodeScalarView(name.prefix(16))) + "…" : String(name)
    }
}
