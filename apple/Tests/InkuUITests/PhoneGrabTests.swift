import CoreGraphics
import InkuHost
import InkuPersistence
import SwiftUI
import XCTest
@testable import InkuUI

@MainActor final class PhoneGrabTests: XCTestCase {
    private let board = GrabBoard()
    private let renderer = DisplayRenderer(windows: .cpu)

    private func session() -> PhoneGrabSession {
        let session = PhoneGrabSession()
        session.pixels = (256, 256)
        session.connect(PhoneGrabSource(open: { [board] _ in
            board.opened += 1
            return FakeDraft(board: board, moves: [])
        }, save: { [board] draft in
            board.saved.append((draft as! FakeDraft).moves)
            if let error = board.saveError { throw error }
            return SavedWork(id: "child", at: 2, input: "", score: "{}", svg: FakeDraft.svg("<rect width='10' height='10' fill='white'/>"))
        }, describe: { ($0 as? HostError)?.code ?? "?" }), renderer: renderer)
        return session
    }

    /// One hold: press, move and let go, until its answer is in.
    private func hold(_ session: PhoneGrabSession, _ x: Double, by move: CGSize) async {
        session.press(at: CGPoint(x: x, y: 0.5), reach: 0.04, workID: "work")
        await session.work?.value
        session.drag(move)
        session.release()
        await session.work?.value
        try? await Task.sleep(for: .milliseconds(150))
    }

    // MARK: Where the finger is

    func testTheFingerIsMeasuredOnTheZoomedPaper() throws {
        let area = CGSize(width: 400, height: 300), image = CGSize(width: 600, height: 600)
        let fitted = try XCTUnwrap(PhoneGrabGeometry.paper(in: area, savedAspect: 1, image: image, viewport: CanvasViewport()))
        XCTAssertEqual(fitted, CGRect(x: 50, y: 0, width: 300, height: 300))
        XCTAssertEqual(PhoneGrabGeometry.point(CGPoint(x: 125, y: 150), on: fitted), CGPoint(x: 0.25, y: 0.5))
        XCTAssertNil(PhoneGrabGeometry.point(CGPoint(x: 40, y: 150), on: fitted))
        XCTAssertEqual(PhoneGrabGeometry.reach(on: fitted), 14.0 / 300, accuracy: 1e-9)

        // Twice the size, moved 30 right and 20 up.
        let zoomed = try XCTUnwrap(PhoneGrabGeometry.paper(in: area, savedAspect: nil, image: image,
                                                          viewport: CanvasViewport(scale: 2, offset: CGSize(width: 30, height: -20))))
        XCTAssertEqual(zoomed, CGRect(x: -70, y: -170, width: 600, height: 600))
        XCTAssertEqual(PhoneGrabGeometry.point(CGPoint(x: 80, y: 130), on: zoomed), CGPoint(x: 0.25, y: 0.5))
        XCTAssertEqual(PhoneGrabGeometry.distance(from: CGPoint(x: 80, y: 130), to: CGPoint(x: 140, y: 100), on: zoomed),
                       CGSize(width: 0.1, height: -0.05))
        XCTAssertEqual(PhoneGrabGeometry.reach(on: zoomed), 14.0 / 600, accuracy: 1e-9)
    }

    // MARK: The light around a thing

    func testTheGlowLeavesThinPaintAsItIs() throws {
        let context = try XCTUnwrap(CGContext(data: nil, width: 200, height: 200, bitsPerComponent: 8, bytesPerRow: 800,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.setFillColor(CGColor(red: 0.5, green: 0.3, blue: 0.1, alpha: 0.06))
        context.fill(CGRect(x: 60, y: 60, width: 80, height: 80))
        let glow = try XCTUnwrap(PhoneGrabGlow(try XCTUnwrap(context.makeImage())))
        for image in [glow.color, glow.rim] {
            let data = try XCTUnwrap(image.dataProvider?.data as Data?)
            func alpha(_ x: Int, _ y: Int) -> UInt8 { data[y * image.bytesPerRow + x * 4 + 3] }
            XCTAssertLessThan(alpha(100, 100), 8, "inside the thing")
            XCTAssertGreaterThan(alpha(100, 59), 100, "beside it")
        }
    }

    // MARK: The page's own gestures

    func testTheOtherGesturesWaitUntilTheFingerIsGone() async throws {
        let session = session()
        XCTAssertTrue(session.leavesGestures)
        session.press(at: CGPoint(x: 0.9, y: 0.5), reach: 0.04, workID: "work")
        XCTAssertTrue(session.holding)
        await session.work?.value
        XCTAssertFalse(session.isOpen, "nothing is there")
        XCTAssertEqual(session.refusal, .nothingHere)
        session.release()
        XCTAssertFalse(session.leavesGestures, "the swipe of the same touch ends now")
        try await Task.sleep(for: .milliseconds(150))
        XCTAssertTrue(session.leavesGestures)

        await hold(session, 0.2, by: CGSize(width: 0.1, height: 0))
        XCTAssertFalse(session.holding)
        XCTAssertFalse(session.leavesGestures, "a swipe would lose the draft")
        session.close()
        XCTAssertTrue(session.leavesGestures)
    }

    // MARK: Moving

    func testAFingerGoneBeforeTheThingIsKnownStillMovesIt() async {
        let session = session()
        session.press(at: CGPoint(x: 0.2, y: 0.5), reach: 0.04, workID: "work")
        session.drag(CGSize(width: 0.9, height: 0.1))
        session.release()
        XCTAssertFalse(session.showsBand)
        await session.work?.value
        XCTAssertTrue(session.showsBand)
        XCTAssertEqual(session.move, CGSize(width: 0.5, height: 0.1), "it stops at the paper's edge")
        XCTAssertEqual(board.shifts.map(\.lines), [[0, 1]])
    }

    func testTheSameThingKeepsItsOneMoveAndIsDrawnWhereItStands() async throws {
        let session = session()
        await hold(session, 0.2, by: CGSize(width: 0.1, height: 0))
        await session.drawing?.value
        XCTAssertNotNil(session.picture?.glow)
        XCTAssertEqual(board.drawn.last, [0, 1])
        XCTAssertEqual(board.drawnMoves.last, [.init(lines: [0, 1], dx: 0.1, dy: 0)], "drawn from the moved draft")
        XCTAssertEqual(session.picture?.way(to: session.move), .zero)

        // Taken again, it follows the finger from where it was drawn, and is not drawn before it is let go.
        let drawn = board.drawn.count
        session.press(at: CGPoint(x: 0.2, y: 0.5), reach: 0.04, workID: "work")
        await session.work?.value
        session.drag(CGSize(width: 0, height: 0.1))
        XCTAssertEqual(session.picture?.way(to: session.move), CGSize(width: 0, height: 0.1))
        XCTAssertEqual(board.drawn.count, drawn)
        session.release()
        await session.work?.value
        // Until the new pictures are there the old ones stand where the finger left them.
        XCTAssertEqual(session.picture?.way(to: session.move), CGSize(width: 0, height: 0.1))
        await session.drawing?.value
        XCTAssertEqual(board.drawn.count, drawn + 1)
        XCTAssertEqual(session.picture?.way(to: session.move), .zero)
        await hold(session, 0.2, by: CGSize(width: 0.1, height: 0))
        XCTAssertEqual(session.move, CGSize(width: 0.2, height: 0.1))

        await hold(session, 0.6, by: CGSize(width: 0, height: 0.1))
        await session.drawing?.value
        XCTAssertEqual(board.drawn.last, [2])
        XCTAssertFalse(session.showsScope, "nothing comes along with it")
        session.keep { _ in }
        await session.work?.value
        XCTAssertEqual(board.saved, [[.init(lines: [0, 1], dx: 0.2, dy: 0.1), .init(lines: [2], dx: 0, dy: 0.1)]])
        XCTAssertEqual(board.opened, 1)
    }

    func testTheChoiceOfWhatMovesMakesTheDraftAgain() async {
        let session = session()
        await hold(session, 0.2, by: CGSize(width: 0.1, height: 0))
        XCTAssertTrue(session.showsScope)
        session.setTogether(false)
        await session.work?.value
        await session.drawing?.value
        XCTAssertEqual(session.held?.together, false)
        XCTAssertEqual(session.move, CGSize(width: 0.1, height: 0))
        XCTAssertEqual(board.drawn.last, [0])
        XCTAssertNil(session.picture?.rest)
        XCTAssertEqual(board.drawnMoves.last, [.init(lines: [0], dx: 0.1, dy: 0)])
        XCTAssertEqual(session.picture?.way(to: session.move), .zero)
        session.keep { _ in }
        await session.work?.value
        XCTAssertEqual(board.saved, [[.init(lines: [0], dx: 0.1, dy: 0)]], "the first move is replaced, not added to")
    }

    func testARefusedPlaceSendsTheThingBack() async {
        let session = session()
        await hold(session, 0.2, by: CGSize(width: 0.1, height: 0))
        board.shiftError = HostError("undrawable")
        await hold(session, 0.2, by: CGSize(width: 0.2, height: 0))
        XCTAssertEqual(session.move, CGSize(width: 0.1, height: 0))
        XCTAssertEqual(session.message, .cannotPlace)
        XCTAssertEqual(session.returns, 1)
        XCTAssertTrue(session.canKeep)
        session.setTogether(false)
        await session.work?.value
        XCTAssertEqual(session.held?.together, true)
    }

    // MARK: Ending

    func testCancelPutsEverythingBackAndSavesNothing() async {
        let session = session()
        await hold(session, 0.2, by: CGSize(width: 0.1, height: 0))
        session.close()
        XCTAssertEqual(session.phase, .idle)
        XCTAssertFalse(session.isOpen)
        XCTAssertNil(session.picture)
        XCTAssertEqual(session.move, .zero)
        XCTAssertEqual(board.saved, [])
        // A hold that has not moved anything has nothing to keep.
        await hold(session, 0.2, by: .zero)
        XCTAssertTrue(session.showsBand)
        XCTAssertFalse(session.canKeep)
    }

    func testAFailedSaveLeavesTheDraftAndASavedOneItsPictures() async {
        let session = session()
        await hold(session, 0.2, by: CGSize(width: 0.1, height: 0))
        await session.drawing?.value
        board.saveError = HostError("saved_work_changed_or_unavailable")
        var shown: [String] = []
        session.keep { shown.append($0.id) }
        XCTAssertEqual(session.phase, .saving)
        await session.work?.value
        XCTAssertEqual(session.phase, .placed)
        XCTAssertEqual(session.message, .failed("saved_work_changed_or_unavailable"))
        XCTAssertEqual(session.move, CGSize(width: 0.1, height: 0))
        XCTAssertEqual(shown, [])

        board.saveError = nil
        session.keep { shown.append($0.id) }
        await session.work?.value
        XCTAssertEqual(shown, ["child"])
        XCTAssertEqual(session.phase, .saved("child"))
        XCTAssertNotNil(session.picture)
        session.close()
        XCTAssertNil(session.picture)
    }

    func testLeavingDuringASaveOpensNothing() async {
        let session = session()
        await hold(session, 0.2, by: CGSize(width: 0.1, height: 0))
        var shown = 0
        session.keep { _ in shown += 1 }
        let saving = session.work
        session.close()
        await saving?.value
        XCTAssertEqual(shown, 0)
        XCTAssertEqual(session.phase, .idle)
    }

    func testAThingGoesToANamedPlace() async throws {
        let session = session()
        let units = await session.things(workID: "work")
        XCTAssertEqual(units.map(\.title), ["camellia", nil])
        let done = await session.place(try XCTUnwrap(units.first), at: "center")
        XCTAssertTrue(done)
        XCTAssertTrue(session.canKeep)
        XCTAssertEqual(session.move, CGSize(width: 0.3, height: 0))
        XCTAssertEqual(board.shifts.last?.about, [0])
        await session.drawing?.value
        XCTAssertEqual(board.drawnMoves.last?.last?.dx, 0.3)
        XCTAssertEqual(session.picture?.way(to: session.move), .zero)
        board.shiftError = HostError("unchanged")
        let again = await session.place(try XCTUnwrap(units.first), at: "center")
        XCTAssertFalse(again)
        XCTAssertEqual(session.message, .alreadyThere)
    }

    func testEveryPlaceHasItsNameInBothLanguages() {
        XCTAssertEqual(Set(PhoneGrabCopy.places).count, 9)
        for language in ["ja", "en"] {
            for place in PhoneGrabCopy.places { XCTAssertNotEqual(CompositionNames.placeName(place, language: language), place) }
        }
    }
}

@MainActor private final class GrabBoard {
    struct Shift { let lines: [Int], about: [Int]? }
    var opened = 0
    var shifts: [Shift] = []
    var drawn: [[Int]] = []
    /// The moves of the draft each of `drawn` came from.
    var drawnMoves: [[FakeDraft.Move]] = []
    var saved: [[FakeDraft.Move]] = []
    var shiftError: HostError?
    var saveError: HostError?
}

/// A picture cut into three by hand: a flower with its shadow on the left, a stone in the middle.
private struct FakeDraft: PhoneGrabDrafting {
    struct Move: Equatable { let lines: [Int], dx: Double, dy: Double }
    let board: GrabBoard
    let moves: [Move]
    var moveCount: Int { moves.count }

    static func svg(_ parts: String) -> String {
        "<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10' viewBox='0 0 10 10'>\(parts)</svg>"
    }

    private static func piece(_ lines: [Int], x: Double) -> GrabPiece {
        GrabPiece(lines: lines, instructions: lines, box: CGRect(x: x, y: 0.4, width: 0.2, height: 0.2), dx: -0.1...0.5, dy: -0.4...0.4)
    }

    func units(at point: CGPoint?, reach: Double?) async throws -> (units: [GrabUnit], picked: Int?) {
        let flower = GrabUnit(id: 0, title: "camellia", text: "a circle", alone: Self.piece([0], x: 0.1), together: Self.piece([0, 1], x: 0.1))
        let stone = GrabUnit(id: 1, title: nil, text: "a square", alone: Self.piece([2], x: 0.5), together: Self.piece([2], x: 0.5))
        return ([flower, stone], point.flatMap { $0.x < 0.4 ? 0 : $0.x < 0.8 ? 1 : nil })
    }

    func layers(instructions: [Int]) async throws -> GrabLayers {
        await MainActor.run { board.drawn.append(instructions); board.drawnMoves.append(moves) }
        return GrabLayers(below: Self.svg("<rect width='10' height='10' fill='white'/>"), held: Self.svg("<circle cx='2' cy='5' r='1' fill='red'/>"),
                          above: Self.svg("<rect x='5' y='4' width='2' height='2' fill='gray'/>"))
    }

    func shifted(lines: [Int], to destination: GrabDestination) async throws -> (draft: any PhoneGrabDrafting, dx: Double, dy: Double) {
        try await MainActor.run {
            if let error = board.shiftError { throw error }
            let move: Move
            switch destination {
            case .by(let dx, let dy):
                board.shifts.append(.init(lines: lines, about: nil))
                move = Move(lines: lines, dx: dx, dy: dy)
            case .place(_, let about):
                board.shifts.append(.init(lines: lines, about: about))
                move = Move(lines: lines, dx: 0.3, dy: 0)
            }
            return (FakeDraft(board: board, moves: moves + [move]), move.dx, move.dy)
        }
    }
}
