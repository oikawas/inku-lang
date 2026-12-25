import CoreGraphics
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

/// The cases of the Web's `session.test.ts` that have a meaning on a device: the drafts, the drawings and the time wait
/// until the test lets them go.
@MainActor final class GrabSessionTests: XCTestCase {
    private var it = Bench()

    override func setUp() async throws { it = Bench() }

    // MARK: Pointing, taking, moving

    func testAThingIsPointedAtTakenMovedAndLetGo() async {
        await it.enter()
        it.session.hover(at: CGPoint(x: 0.3, y: 0.3), reach: 0.02)
        XCTAssertEqual(it.board.points, [], "the pointer has not stopped yet")
        it.run(GrabSession.hoverRest)
        await it.until { self.it.session.pointed?.id == 1 }
        XCTAssertEqual(it.session.frame, .init(box: Bench.moon.together.box, move: .zero, rests: false))
        it.board.holdsLayers = true
        XCTAssertTrue(it.session.down(at: CGPoint(x: 0.3, y: 0.3), reach: 0.02))
        XCTAssertEqual(it.session.held?.unit.id, 1, "what is here was known already")
        XCTAssertTrue(it.session.dragging)
        it.session.drag(CGSize(width: 0.1, height: 0))
        XCTAssertNil(it.session.layers, "only the frame moves until the three are here")
        XCTAssertEqual(it.session.frame, .init(box: Bench.moon.together.box, move: CGSize(width: 0.1, height: 0), rests: false))
        await it.answerLayers()
        await it.until { self.it.session.layers != nil }
        XCTAssertEqual(it.session.layers?.drawnAt, .zero)
        XCTAssertNil(it.session.frame)
        it.session.drag(CGSize(width: 0.2, height: 9))
        XCTAssertEqual(it.session.move, CGSize(width: 0.2, height: 0.5), "stopped at the paper's edge")
        XCTAssertEqual(it.session.picture?.way(to: it.session.move), CGSize(width: 0.2, height: 0.5))
        XCTAssertEqual(it.board.shifts.count, 0, "nothing is asked while it moves")
        it.session.lift()
        XCTAssertFalse(it.session.down(at: .zero, reach: 0.02), "the next waits for it")
        await it.until { self.it.board.layerAsks.count == 2 }
        XCTAssertNotNil(it.session.layers, "the three stay where they are until the one is ready")
        XCTAssertTrue(it.session.hasUnkeptMoves)
        XCTAssertFalse(it.session.canKeep)
        await it.answerLayers()
        await it.until { self.it.session.canKeep }
        XCTAssertNil(it.session.layers)
        XCTAssertEqual(it.session.picture?.way(to: CGSize(width: 1, height: 1)), .zero, "at rest it follows nothing")
        XCTAssertEqual(it.session.result, .init(unit: Bench.moon, place: nil))
        XCTAssertEqual(it.board.points, [0.3])
        it.session.end()
        XCTAssertNil(it.session.picture)
        XCTAssertEqual(it.session.phase, .off)
        XCTAssertEqual(it.timers.count, 0)
    }

    func testOneThingKeepsOneMoveAndAnotherAddsOne() async {
        await it.enter()
        await it.move(2, 0.1, 0)
        await it.expectMoves([.init([2, 3], 0.1, 0)])
        // What lies over it is another set now; the lines are still those of the first hold.
        it.board.units = [Bench.moon, Bench.unit(2, over: [5])]
        let asked = it.board.layerAsks.count
        await it.press(2)
        XCTAssertNotNil(it.session.layers, "put down last, it is in three already")
        XCTAssertEqual(it.board.layerAsks.count, asked)
        it.session.drag(CGSize(width: 0.1, height: 0.2))
        await it.letGo()
        await it.expectMoves([.init([2, 3], 0.2, 0.2)])
        await it.move(1, 0, 0.3)
        await it.expectMoves([.init([2, 3], 0.2, 0.2), .init([1], 0, 0.3)])
        await it.move(1, 0, -0.3)
        await it.expectMoves([.init([2, 3], 0.2, 0.2)])
        await it.move(2, 0.1, 0)
        XCTAssertEqual(it.session.moveCount, 2, "another thing was held in between")
    }

    func testBackWhereItWasTheSavedPictureShowsAgain() async {
        await it.enter()
        await it.move(1, 0.1, 0)
        await it.press(1)
        it.session.drag(CGSize(width: -0.1, height: 0))
        let asked = (it.board.shifts.count, it.board.layerAsks.count)
        await it.letGo()
        XCTAssertEqual(it.board.shifts.count, asked.0); XCTAssertEqual(it.board.layerAsks.count, asked.1)
        XCTAssertNil(it.session.picture)
        XCTAssertEqual(it.session.moveCount, 0)
        XCTAssertFalse(it.session.canKeep); XCTAssertFalse(it.session.hasUnkeptMoves)
    }

    func testWithOrWithoutWhatLiesOverIt() async {
        await it.enter()
        await it.move(2, 0.1, 0.2)
        XCTAssertTrue(it.session.showsScope)
        XCTAssertEqual(it.session.frame?.rests, true)
        it.board.shiftError = HostError("undrawable")
        it.session.setTogether(false)
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.session.held?.together, true, "refused, it stays as it was")
        XCTAssertEqual(it.session.notice, .cannotPlace)
        await it.expectMoves([.init([2, 3], 0.1, 0.2)])
        it.board.shiftError = nil
        it.session.setTogether(false)
        await it.until { self.it.session.ready }
        await it.expectMoves([.init([2], 0.1, 0.2)])
        await it.move(1, 0.1, 0)
        XCTAssertFalse(it.session.showsScope, "nothing lies over the moon")
    }

    func testAPressWithoutAMoveChangesNothing() async {
        await it.enter()
        it.session.down(at: it.point(1), reach: 0.02)
        it.session.lift()
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.board.layerAsks.count, 0)
        XCTAssertEqual(it.session.held?.unit.id, 1)
        XCTAssertFalse(it.session.canKeep)
    }

    func testLetGoBeforeTheThingIsKnownTheMoveStillCounts() async {
        await it.enter()
        it.session.down(at: it.point(1), reach: 0.02)
        it.session.drag(CGSize(width: 0.1, height: 0.1))
        XCTAssertTrue(it.session.hasUnkeptMoves)
        it.session.lift()
        await it.until { self.it.session.canKeep }
        await it.expectMoves([.init([1], 0.1, 0.1)])
        // Before the three are here.
        it.board.holdsLayers = true
        it.session.down(at: it.point(2), reach: 0.02)
        await it.until { self.it.board.waitingLayers == 1 }
        it.session.drag(CGSize(width: 0.1, height: 0))
        it.session.lift()
        await it.until { self.it.board.waitingLayers == 2 }
        it.board.holdsLayers = false
        await it.answerLayers()
        await it.until { self.it.session.canKeep }
        XCTAssertNil(it.session.layers)
        await it.expectMoves([.init([1], 0.1, 0.1), .init([2, 3], 0.1, 0)])
    }

    func testACancelledPullGoesBackToWhatWasHeldBefore() async {
        await it.enter()
        await it.move(2, 0.1, 0)
        await it.press(1)
        await it.until { self.it.session.layers != nil }
        it.session.drag(CGSize(width: 0.3, height: 0))
        XCTAssertEqual(it.session.escape(), .cancelledPull)
        XCTAssertTrue(it.session.goingBack)
        XCTAssertEqual(it.session.returns, 1)
        XCTAssertEqual(it.session.move, .zero)
        it.run(GrabSession.wayBack)
        XCTAssertFalse(it.session.goingBack)
        XCTAssertNil(it.session.layers)
        XCTAssertNotNil(it.session.whole)
        XCTAssertEqual(it.session.held?.unit.id, 2)
        XCTAssertEqual(it.session.move, CGSize(width: 0.1, height: 0))
        XCTAssertEqual(it.session.moveCount, 1)
        // Cancelled before the thing was known: nothing at all.
        it.session.down(at: it.point(1), reach: 0.02) { _ in XCTFail("cancelled"); return false }
        it.session.lift(cancelled: true)
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.session.held?.unit.id, 2)
        // The next thing may be taken while the last one is still on its way back.
        await it.press(1)
        await it.until { self.it.session.layers != nil }
        it.session.drag(CGSize(width: 0.3, height: 0))
        it.session.cancelPull()
        await it.press(2)
        XCTAssertEqual(it.session.held?.unit.id, 2)
        XCTAssertEqual(it.session.move, CGSize(width: 0.1, height: 0))
        XCTAssertFalse(it.waits(GrabSession.wayBack))
    }

    func testWhereNothingIsItIsSaidOrThePaperIsMoved() async {
        await it.enter()
        var told: [Bool] = []
        it.session.down(at: CGPoint(x: 0.95, y: 0.9), reach: 0.02) { told.append($0); return true }
        await it.until { self.it.session.ready }
        XCTAssertNil(it.session.notice, "the paper is moved instead")
        it.session.down(at: CGPoint(x: 0.95, y: 0.9), reach: 0.02) { told.append($0); return false }
        XCTAssertEqual(told, [true, true], "known already, it is told before the press returns")
        XCTAssertEqual(it.session.notice, .nothingHere)
        it.session.down(at: CGPoint(x: 0.95, y: 0.1), reach: 0.02) { told.append($0); return false }
        it.session.lift()
        await it.until { self.it.session.ready }
        XCTAssertEqual(told, [true, true, false])
        XCTAssertNil(it.session.held)
    }

    func testARefusedMoveGoesBackAndSaysWhy() async {
        await it.enter()
        await it.move(1, 0.1, 0)
        it.board.shiftError = HostError("paper")
        await it.press(1)
        it.session.drag(CGSize(width: 0.2, height: 0))
        await it.letGo()
        XCTAssertEqual(it.session.notice, .unrecorded)
        XCTAssertEqual(it.session.move, CGSize(width: 0.1, height: 0))
        XCTAssertTrue(it.session.goingBack)
        it.run(GrabSession.wayBack)
        XCTAssertNotNil(it.session.whole)
        await it.expectMoves([.init([1], 0.1, 0)])
        // A picture that cannot be drawn is refused the same way.
        it.board.shiftError = nil
        it.board.drawError = HostError("svg_too_large")
        await it.move(1, 0.1, 0)
        XCTAssertEqual(it.session.notice, .failed("svg_too_large"))
        it.run(GrabSession.wayBack)
        XCTAssertEqual(it.session.move, CGSize(width: 0.1, height: 0))
        XCTAssertTrue(it.session.canKeep)
    }

    func testOnlyTheLastPlacePointedAtIsAskedForWhileOneIsAnswered() async {
        await it.enter()
        it.board.holdsUnits = true
        func stop(_ x: Double) { it.session.hover(at: CGPoint(x: x, y: 0.5), reach: 0.02); it.run(GrabSession.hoverRest) }
        stop(0.1)
        await it.until { self.it.board.points == [0.1] }
        stop(0.2); stop(0.3)
        XCTAssertEqual(it.board.points, [0.1], "the first has not been answered yet")
        it.board.answerUnits()
        await it.until { self.it.board.points == [0.1, 0.3] }
        XCTAssertNil(it.session.pointed, "the pointer is no longer there")
        // A press waits in the same place, and takes the last hover's with it.
        it.session.down(at: CGPoint(x: 0.7, y: 0.5), reach: 0.02)
        it.board.answerUnits()
        await it.until { self.it.board.points == [0.1, 0.3, 0.7] }
        XCTAssertNil(it.session.held)
        it.board.holdsUnits = false
        it.board.answerUnits()
        await it.until { self.it.session.held != nil }
        it.session.end()
        // A new work does not wait for the answers of the last one.
        await it.enter()
        it.board.holdsUnits = true
        stop(0.4)
        await it.until { self.it.board.points.last == 0.4 }
        it.session.hover(at: nil)
        it.board.holdsUnits = false
        it.board.answerUnits()
        await it.rest()
        XCTAssertNil(it.session.pointed, "the pointer has left the picture")
    }

    func testTheLightDoesNotStayWhereThePointerWas() async {
        await it.enter()
        it.session.hover(at: CGPoint(x: 0.4, y: 0.4), reach: 0.02)
        it.run(GrabSession.hoverRest)
        await it.until { self.it.session.pointed?.id == 1 }
        it.session.hover(at: CGPoint(x: 0.45, y: 0.4), reach: 0.02)
        XCTAssertEqual(it.session.pointed?.id, 1, "still within the thing")
        it.session.hover(at: CGPoint(x: 0.6, y: 0.4), reach: 0.02)
        XCTAssertNil(it.session.pointed, "gone before the next answer")
    }

    // MARK: The list and the places

    func testThePlacesAreToldApart() async {
        await it.enter()
        it.board.placed = CGSize(width: 0.1, height: 0.1)
        it.session.place(Bench.boat, at: .center)
        XCTAssertTrue(it.session.hasUnkeptMoves, "a first move still being drawn"); XCTAssertEqual(it.session.writing?.text, "1")
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.board.shifts.last, .init(lines: [2, 3], place: "center", about: [2]))
        await it.expectMoves([.init([2, 3], 0.1, 0.1)])
        XCTAssertEqual(it.session.result, .init(unit: Bench.boat, place: .center))
        it.session.place(Bench.boat, at: .center)
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.session.moveCount, 1)
        XCTAssertEqual(it.session.notice, .alreadyThere)
        it.board.shiftError = HostError("unchanged")
        it.session.place(Bench.boat, at: .goldenUL)
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.session.moveCount, 0, "its first place is a move back")
        XCTAssertNil(it.session.whole); XCTAssertNil(it.session.notice)
        it.session.place(Bench.boat, at: .goldenUL)
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.session.notice, .alreadyThere)
    }

    func testAPlaceItCannotGoTowardIsToldApartFromTheOneItIsAt() async {
        // Up and down not at all.
        let wide = Bench.unit(1, box: CGRect(x: 0.1, y: 0.7, width: 0.4, height: 0.2), dx: -0.1...0.5, dy: 0...0)
        it.board.units = [wide]
        await it.enter()
        XCTAssertEqual([GrabPlace.thirdTop, .thirdLeft, .center].map { it.session.reach(wide, to: $0) }, [.stuck, .ok, .short])
        it.session.place(wide, at: .thirdTop)
        XCTAssertEqual(it.board.shifts.count, 0)
        XCTAssertEqual(it.session.notice, .cannotPlace)
        it.board.shiftError = HostError("unchanged")
        it.session.place(wide, at: .center)
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.session.notice, .cannotPlace, "not moving at all is not being there")
        it.board.shiftError = nil
        it.board.placed = CGSize(width: 0.2, height: 0)
        it.session.place(wide, at: .center)
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.session.result, .init(unit: wide, place: nil), "stopped short, it has moved, but not to the place")
        XCTAssertEqual(it.session.reach(wide, to: .center), .stuck, "it is as near as it gets")
    }

    func testTheListOpensAtTheThingMovedLastAndEscapeClosesItBeforeLeaving() async {
        await it.enter()
        it.session.showList(true)
        XCTAssertEqual(it.session.chosen?.id, 1)
        XCTAssertEqual(it.session.frame?.box, Bench.moon.together.box)
        await it.move(2, 0.1, 0)
        it.session.showList(true)
        XCTAssertEqual(it.session.chosen?.id, 2)
        XCTAssertEqual(it.session.escape(), .closedList)
        XCTAssertFalse(it.session.listOpen)
        XCTAssertEqual(it.session.escape(), .leave)
        XCTAssertTrue(it.session.isOpen, "leaving is asked about first")
        it.session.end()
        XCTAssertEqual(it.session.escape(), .none)
    }

    func testTheChosenThingIsFramedWhereItIsNowAndOnlyWhileTheListIsOpen() async {
        await it.enter()
        it.session.showList(true)
        XCTAssertEqual(it.session.chosen?.id, 1)
        // The chosen thing is moved, then another is pulled: what was chosen stands elsewhere than when it was chosen.
        let moved = Bench.unit(1, box: CGRect(x: 0.5, y: 0.1, width: 0.2, height: 0.2))
        it.board.units[0] = moved
        await it.move(2, 0.1, 0)
        XCTAssertEqual(it.session.chosen?.id, 1)
        XCTAssertEqual(it.session.frame, .init(box: moved.together.box, move: .zero, rests: false))
        it.session.showList(false)
        XCTAssertEqual(it.session.frame, .init(box: Bench.boat.together.box, move: CGSize(width: 0.1, height: 0), rests: true),
                       "the thing moved last, which the band's two choices act on")
    }

    func testOneWorkTakesSoManyMoves() async {
        it.board.units = (0...32).map { Bench.unit($0) }
        await it.enter()
        for id in 0..<32 {
            it.session.place(it.board.units[id], at: .center)
            await it.until { self.it.session.ready }
        }
        XCTAssertEqual(it.session.moveCount, 32)
        let asked = it.board.shifts.count
        it.board.picks = 32
        it.session.down(at: CGPoint(x: 0.01, y: 0.01), reach: 0.02)
        await it.until { self.it.session.ready }
        XCTAssertEqual(it.session.notice, .full)
        XCTAssertEqual(it.session.held?.unit.id, 31)
        XCTAssertFalse(it.waits(GrabSession.noticeShown), "it stays")
        it.session.place(it.board.units[32], at: .center)
        XCTAssertEqual(it.board.shifts.count, asked)
        it.board.picks = 31
        it.session.down(at: CGPoint(x: 0.9, y: 0.01), reach: 0.02)
        await it.until { self.it.session.dragging }
        it.session.drag(CGSize(width: 0.1, height: 0))
        await it.letGo()
        XCTAssertEqual(it.session.moveCount, 32, "the same thing goes on")
        XCTAssertTrue(it.session.canKeep)
    }

    // MARK: What is said

    func testTheWordsAboutAStepGoAndThoseAboutThePictureStay() async {
        await it.enter()
        func refused() async {
            it.board.shiftError = HostError("undrawable")
            it.session.place(Bench.moon, at: .center)
            await it.until { self.it.session.ready }
            XCTAssertEqual(it.session.notice, .cannotPlace)
        }
        func over(_ x: Double) async {
            it.session.hover(at: CGPoint(x: x, y: 0.3), reach: 0.02)
            it.run(GrabSession.hoverRest)
            await it.rest()
        }
        await refused()
        it.run(GrabSession.noticeShown)
        XCTAssertNil(it.session.notice)
        await refused()
        it.session.choose(Bench.boat)
        XCTAssertNil(it.session.notice)
        await refused()
        it.session.showList(true)
        XCTAssertNil(it.session.notice)
        await refused()
        await over(0.3)
        XCTAssertEqual(it.session.notice, .cannotPlace, "the pointer is over the refused thing itself")
        await over(0.7)
        XCTAssertNil(it.session.notice)

        it = Bench()
        it.board.units = []
        await it.enter()
        XCTAssertEqual(it.session.notice, .nothingToMove)
        it.session.choose(nil)
        it.session.hover(at: CGPoint(x: 0.5, y: 0.5), reach: 0.02)
        XCTAssertEqual(it.session.notice, .nothingToMove)
        XCTAssertFalse(it.waits(GrabSession.noticeShown))
        XCTAssertFalse(it.session.down(at: CGPoint(x: 0.5, y: 0.5), reach: 0.02))
    }

    func testAWorkThatCannotBeMovedSaysSoAndWhatMayPassIsTriedAgain() async {
        for (code, notice) in [("fitted", GrabSession.Notice.fitted), ("old_score", .tooOld), ("saved_performance_context_unavailable", .unrecorded),
                               ("work_not_found", .unrecorded)] {
            it = Bench()
            it.board.openError = HostError(code)
            await it.enter()
            XCTAssertEqual(it.session.notice, notice)
            XCTAssertFalse(it.session.stalled); XCTAssertFalse(it.session.ready)
            XCTAssertFalse(it.session.down(at: CGPoint(x: 0.3, y: 0.3), reach: 0.02))
            it.session.again()
            XCTAssertEqual(it.session.phase, .on)
        }
        for (code, notice) in [("authoring_busy_or_unavailable", GrabSession.Notice.busy), ("disk", .failed("disk"))] {
            it = Bench()
            it.board.openError = HostError(code)
            await it.enter()
            XCTAssertEqual(it.session.notice, notice)
            XCTAssertTrue(it.session.stalled)
            XCTAssertFalse(it.waits(GrabSession.noticeShown), "said until it is tried again")
            it.board.openError = nil
            it.session.again()
            XCTAssertEqual(it.session.phase, .entering)
            await it.until { self.it.session.ready }
            XCTAssertNil(it.session.notice); XCTAssertFalse(it.session.stalled)
        }
    }

    func testAMoveThatTakesItsTimeIsCalledDrawing() async {
        await it.enter()
        it.board.holdsLayers = true
        it.session.place(Bench.moon, at: .center)
        XCTAssertFalse(it.session.slow)
        it.run(GrabSession.slowAfter)
        XCTAssertTrue(it.session.slow)
        await it.answerLayers()
        await it.until { self.it.session.ready }
        XCTAssertFalse(it.session.slow)
        XCTAssertEqual(it.timers.count, 0)
    }

    // MARK: Leaving and keeping

    func testAnswersThatComeAfterTheWorkHasChangedDoNothing() async {
        await it.enter()
        it.board.holdsLayers = true
        it.session.place(Bench.moon, at: .center)
        await it.until { self.it.board.waitingLayers == 1 }
        it.session.follow(workID: "work")
        XCTAssertTrue(it.session.isOpen)
        it.session.follow(workID: "another")
        XCTAssertFalse(it.session.isOpen); XCTAssertFalse(it.session.hasUnkeptMoves)
        await it.answerLayers()
        await it.rest()
        XCTAssertNil(it.session.picture); XCTAssertEqual(it.session.moveCount, 0)
        XCTAssertEqual(it.session.phase, .off); XCTAssertNil(it.session.workID)
        // Entering that is given up.
        it.session.begin(workID: "work")
        it.session.end()
        await it.rest()
        XCTAssertEqual(it.session.phase, .off); XCTAssertTrue(it.session.units.isEmpty)
    }

    func testAFailedSaveLeavesTheMovesAndASavedOneItsPictureUntilTheWorkIsThere() async {
        await it.enter()
        XCTAssertFalse(it.session.hasUnkeptMoves); XCTAssertNil(it.session.writing)
        await it.move(1, 0.1, 0)
        XCTAssertTrue(it.session.hasUnkeptMoves); XCTAssertEqual(it.session.writing?.holdsUnsavedWriting, true)
        for (code, notice) in [("authoring_busy_or_unavailable", GrabSession.Notice.busy), ("lineage_parent_unavailable", .gone), ("disk", .failed("disk"))] {
            it.board.saveError = HostError(code)
            it.session.keep()
            XCTAssertEqual(it.session.phase, .saving)
            await it.until { self.it.session.phase == .on }
            XCTAssertEqual(it.session.notice, notice)
            XCTAssertFalse(it.waits(GrabSession.noticeShown), "until the next step")
            XCTAssertTrue(it.session.canKeep); XCTAssertTrue(it.session.hasUnkeptMoves)
        }
        it.board.saveError = CancellationError()
        it.session.keep()
        await it.until { self.it.session.phase == .on }
        XCTAssertNil(it.session.notice, "the author stopped it")
        it.board.saveError = nil
        let before = it.board.saved.count
        it.session.keep(); it.session.keep()
        XCTAssertFalse(it.session.hasUnkeptMoves, "nothing is left to lose"); XCTAssertNil(it.session.writing); XCTAssertTrue(it.session.hasSavesUnderWay)
        XCTAssertEqual(it.session.escape(), .none)
        await it.until { self.it.shown == ["child"] }
        XCTAssertEqual(it.board.saved.count, before + 1)
        XCTAssertEqual(it.board.saved.last, [.init([1], 0.1, 0)])
        XCTAssertEqual(it.prepared, ["<svg/>"]); XCTAssertFalse(it.session.hasSavesUnderWay)
        it.session.follow(workID: "child")
        XCTAssertNotNil(it.session.whole, "the moved picture stays until the saved one is on the canvas")
        it.session.pictureShown(workID: "work")
        XCTAssertTrue(it.session.isOpen)
        it.session.pictureShown(workID: "child")
        XCTAssertFalse(it.session.isOpen)
        // A picture that never comes does not hold the canvas for good.
        await it.enter()
        await it.move(1, 0.1, 0)
        it.session.keep()
        await it.until { self.it.waits(GrabSession.shownAtLatest) }
        it.run(GrabSession.shownAtLatest)
        XCTAssertFalse(it.session.isOpen)
    }

    func testTheAuthorMayGoOnWhileItIsSaved() async {
        for fails in [false, true] {
            it = Bench()
            await it.enter()
            await it.move(1, 0.1, 0)
            it.board.saveError = fails ? HostError("disk") : nil
            it.board.holdsSave = true
            it.session.keep()
            await it.until { self.it.board.saveIsWaiting }
            it.session.follow(workID: "other")
            XCTAssertEqual(it.session.phase, .off); XCTAssertTrue(it.session.hasSavesUnderWay, "ending the app is still asked about")
            // Moving things in the other work is not disturbed by the answer.
            await it.enter("other")
            it.board.answerSave()
            await it.until { !self.it.session.hasSavesUnderWay }
            await it.until { !self.it.away.isEmpty }
            XCTAssertEqual(it.away, [fails ? "failed(\"disk\")" : "child"])
            XCTAssertEqual(it.shown, []); XCTAssertEqual(it.session.phase, .on); XCTAssertNil(it.session.notice)
        }
    }

    func testAnotherZoomDrawsTheMovedPictureAgain() async {
        await it.enter()
        it.session.canvas = .init(width: 300, height: 300, zoom: 2)
        await it.rest()
        XCTAssertEqual(it.drawn, [], "there is none yet")
        await it.move(1, 0.1, 0)
        let drawn = it.drawn.count
        it.session.canvas.zoom = 3
        await it.until { self.it.drawn.count == drawn + 1 }
        XCTAssertEqual(it.drawn.last?.zoom, 3)
        await it.rest()
        XCTAssertEqual(it.session.whole?.way(to: .zero), .zero)
        XCTAssertEqual(it.session.whole?.drawnAt, CGSize(width: 0.1, height: 0))
    }

    // MARK: With the core, the library and the renderer

    func testAThingOfASavedWorkIsMovedAndKeptAsOneNewWork() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("grab-session-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: OfflineTransport())
        await app.initialize()
        let drew = await app.drawNewDDL("背景を白で埋める。\n画面の横0.3、縦0.6の位置に、直径0.2の赤の塗りの円を1個置く。")
        XCTAssertTrue(drew, app.errorText ?? app.status)
        let parent = try XCTUnwrap(app.selectedWork)
        var kept: [SavedWork] = []
        let session = GrabSession(source: .canvas(app), painter: .init(renderer: DisplayRenderer(windows: .cpu)),
                                  outcome: .init(saved: { kept.append($0); await app.showSavedRefinement($0) }, savedAway: { _ in }, lost: { _ in }))
        session.canvas = .init(width: 128, height: 128)
        session.begin(workID: parent.id)
        await it.until { session.phase == .on }
        XCTAssertNil(session.notice)
        XCTAssertTrue(session.down(at: CGPoint(x: 0.3, y: 0.6), reach: 0.02))
        await it.until { session.layers != nil }
        XCTAssertNotNil(session.layers?.glow)
        session.drag(CGSize(width: 0.2, height: 0))
        session.lift()
        await it.until { session.ready }
        XCTAssertEqual(session.move.width, 0.2, accuracy: 1e-4)
        XCTAssertNotNil(session.whole)
        session.place(try XCTUnwrap(session.units.first), at: .center)
        await it.until { session.ready }
        XCTAssertEqual(session.result?.place, .center); XCTAssertEqual(session.moveCount, 1)
        session.place(try XCTUnwrap(session.units.first), at: .center)
        await it.until { session.ready }
        XCTAssertEqual(session.notice, .alreadyThere)
        session.keep()
        await it.until { !kept.isEmpty && app.selectedWork?.id == kept.first?.id }
        let child = try XCTUnwrap(kept.first)
        XCTAssertEqual(session.phase, .saved)
        session.follow(workID: child.id); session.pictureShown(workID: child.id)
        XCTAssertFalse(session.isOpen)
        let node = try XCTUnwrap(child.lineageNodeID), edge = try await app.auxiliaryDatabase().edge(childNodeID: node)
        XCTAssertEqual(edge?.derivationKind, "layout_change"); XCTAssertEqual(edge?.parentNodeID, parent.lineageNodeID)

        var old = parent
        old.id = "old"; old.score = #"{"version":"0.9.0"}"#; old.lineageNodeID = "n-old"
        try await app.auxiliaryDatabase().save(old, node: LineageNode(id: "n-old", historyID: "old", at: 1))
        for (id, notice) in [("old", GrabSession.Notice.tooOld), ("missing", .unrecorded)] {
            session.begin(workID: id)
            await it.until { session.phase == .on }
            XCTAssertEqual(session.notice, notice)
            session.end()
        }
    }

    // MARK: Words and old works

    func testEveryNoticeAndResultHasItsWords() throws {
        for language in ["ja", "en"] {
            let display = DisplaySettings()
            display.preferences.language = language
            for notice in [GrabSession.Notice.nothingHere, .nothingToMove, .fitted, .tooOld, .unrecorded, .cannotPlace, .alreadyThere, .full, .busy, .gone] {
                XCTAssertFalse(GrabCopy.text(notice, display: display).isEmpty, "\(notice)")
            }
            XCTAssertEqual(GrabCopy.text(.failed("why"), display: display), "why")
            let named = GrabSession.Result(unit: Bench.moon, place: nil), nameless = GrabUnit(id: 7, title: nil, text: "a circle", alone: Bench.moon.alone, together: Bench.moon.alone)
            let place = GrabPlace.center.name(language: language), japanese = language == "ja"
            XCTAssertEqual(GrabCopy.text(named, display: display), japanese ? "「thing 1」を動かしました。" : "Moved thing 1.")
            XCTAssertEqual(GrabCopy.text(.init(unit: Bench.moon, place: .center), display: display), japanese ? "「thing 1」を\(place)へ動かしました。" : "Moved thing 1 to \(place).")
            XCTAssertEqual(GrabCopy.text(.init(unit: nameless, place: nil), display: display), japanese ? "動かしました。" : "Moved.")
            XCTAssertEqual(GrabCopy.text(.init(unit: nameless, place: .center), display: display), japanese ? "\(place)へ動かしました。" : "Moved to \(place).")
        }
        XCTAssertEqual(GrabCopy.cut(" 0123456789abcdef "), "0123456789abcdef")
        XCTAssertEqual(GrabCopy.cut("0123456789abcdefg"), "0123456789abcdef…")
    }

    func testAScoreOlderThanTheTenthEditionIsTooOld() {
        for version in ["0.9.9", "0.1.0", "0.10", "x", ""] { XCTAssertTrue(GrabSource.isTooOld(score: "{\"version\":\"\(version)\"}"), version) }
        for version in ["0.10.0", "0.27.0", "1.0.0"] { XCTAssertFalse(GrabSource.isTooOld(score: "{\"version\":\"\(version)\"}"), version) }
        XCTAssertTrue(GrabSource.isTooOld(score: "{}"))
    }

    func testTheNinePlaces() {
        XCTAssertEqual(GrabPlace.of(CGRect(x: 0.4, y: 0.4, width: 0.2, height: 0.2)), .center)
        XCTAssertEqual(GrabPlace.of(CGRect(x: 0.28, y: 0.6, width: 0.1, height: 0.2)), .thirdLeft)
        XCTAssertNil(GrabPlace.of(CGRect(x: 0, y: 0, width: 0.1, height: 0.1)))
    }
}

// MARK: - A picture by hand

@MainActor private final class Board {
    struct Shift: Equatable { let lines: [Int], place: String?, about: [Int]? }
    var units = [Bench.moon, Bench.boat]
    /// The things under the points asked for, unless `picks` names one.
    var picks: Int?
    var points: [Double] = []
    var shifts: [Shift] = []
    var layerAsks: [[Int]] = []
    var saved: [[Draft.Move]] = []
    var placed = CGSize(width: 0.1, height: 0.1)
    var openError: (any Error)?, shiftError: (any Error)?, drawError: (any Error)?, saveError: (any Error)?
    var holdsLayers = false, holdsUnits = false, holdsSave = false
    private var layerWaits: [CheckedContinuation<Void, Never>] = [], unitWaits: [CheckedContinuation<Void, Never>] = [], saveWaits: [CheckedContinuation<Void, Never>] = []
    var waitingLayers: Int { layerWaits.count }
    var saveIsWaiting: Bool { !saveWaits.isEmpty }

    func waitForLayers() async { if holdsLayers { await withCheckedContinuation { layerWaits.append($0) } } }
    func waitForUnits() async { if holdsUnits { await withCheckedContinuation { unitWaits.append($0) } } }
    func waitForSave() async { if holdsSave { await withCheckedContinuation { saveWaits.append($0) } } }
    func answerLayers() { let waits = layerWaits; layerWaits = []; waits.forEach { $0.resume() } }
    func answerUnits() { let waits = unitWaits; unitWaits = []; waits.forEach { $0.resume() } }
    func answerSave() { let waits = saveWaits; saveWaits = []; waits.forEach { $0.resume() } }
}

private struct Draft: GrabDrafting {
    struct Move: Equatable {
        let lines: [Int], dx: Double, dy: Double
        init(_ lines: [Int], _ dx: Double, _ dy: Double) { self.lines = lines; self.dx = dx; self.dy = dy }
        static func == (a: Move, b: Move) -> Bool { a.lines == b.lines && abs(a.dx - b.dx) < 1e-9 && abs(a.dy - b.dy) < 1e-9 }
    }
    let board: Board
    var moves: [Move] = []
    var moveCount: Int { moves.count }

    @MainActor func units(at point: CGPoint?, reach: Double?) async throws -> (units: [GrabUnit], picked: Int?) {
        guard let point else { return (board.units, nil) }
        board.points.append(point.x)
        await board.waitForUnits()
        return (board.units, board.picks ?? (point.x < 0.5 ? 1 : point.x < 0.9 ? 2 : nil))
    }

    @MainActor func layers(instructions: [Int]) async throws -> GrabLayers {
        board.layerAsks.append(instructions)
        await board.waitForLayers()
        return GrabLayers(below: nil, held: "held", above: nil)
    }

    @MainActor func shifted(lines: [Int], to destination: GrabDestination) async throws -> (draft: any GrabDrafting, dx: Double, dy: Double) {
        var next = self
        switch destination {
        case .by(let dx, let dy):
            board.shifts.append(.init(lines: lines, place: nil, about: nil))
            next.moves.append(Move(lines, dx, dy))
        case .place(let place, let about):
            board.shifts.append(.init(lines: lines, place: place, about: about))
            next.moves.append(Move(lines, board.placed.width, board.placed.height))
        }
        if let error = board.shiftError { throw error }
        return (next, next.moves.last!.dx, next.moves.last!.dy)
    }
}

@MainActor private final class Bench {
    static func unit(_ id: Int, over: [Int] = [], box: CGRect = CGRect(x: 0.282, y: 0.282, width: 0.2, height: 0.2),
                     dx: ClosedRange<Double> = -0.5...0.5, dy: ClosedRange<Double> = -0.5...0.5) -> GrabUnit {
        func piece(_ lines: [Int]) -> GrabPiece { GrabPiece(lines: lines, instructions: lines.map { $0 - 1 }, box: box, dx: dx, dy: dy) }
        return GrabUnit(id: id, title: "thing \(id)", text: "", alone: piece([id]), together: piece([id] + over))
    }
    static let moon = unit(1), boat = unit(2, over: [3])

    private final class Timer { let delay: Duration, run: @MainActor () -> Void
        init(_ delay: Duration, _ run: @escaping @MainActor () -> Void) { self.delay = delay; self.run = run }
    }
    let board = Board()
    private(set) var timers: [ObjectIdentifier: Any] = [:]
    var shown: [String] = [], away: [String] = [], prepared: [String] = []
    var drawn: [GrabSession.Canvas] = []
    private var spots = 0

    private(set) lazy var session = GrabSession(
        source: GrabSource(open: { [board] _ in
            if let error = board.openError { throw error }
            return Draft(board: board)
        }, save: { [board] draft in
            board.saved.append((draft as! Draft).moves)
            await board.waitForSave()
            if let error = board.saveError { throw error }
            return SavedWork(id: "child", at: 2, input: "", score: "{}", svg: "<svg/>")
        }, describe: { ($0 as? HostError)?.code ?? "?" }),
        painter: .init(draw: { [unowned self, board] _, at, _, canvas, show in
            drawn.append(canvas)
            if let error = board.drawError { throw error }
            show(GrabPicture(below: nil, held: Self.image, above: nil, glow: nil, drawnAt: at))
        }, prepare: { [unowned self] svg, _ in prepared.append(svg) }),
        outcome: .init(saved: { [unowned self] in shown.append($0.id) }, savedAway: { [unowned self] in away.append($0.id) },
                       lost: { [unowned self] in away.append("\($0)") }),
        after: { [unowned self] delay, run in
            let timer = Timer(delay, run), id = ObjectIdentifier(timer)
            timers[id] = timer
            return { self.timers[id] = nil }
        })

    private static let image = CGContext(data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                         bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!.makeImage()!

    func waits(_ delay: Duration) -> Bool { timers.values.contains { ($0 as! Timer).delay == delay } }
    /// Lets the time of these timers pass.
    func run(_ delay: Duration) {
        for (id, timer) in timers where (timer as! Timer).delay == delay { timers[id] = nil; (timer as! Timer).run() }
    }

    func until(_ done: () -> Bool, file: StaticString = #filePath, line: UInt = #line) async {
        for _ in 0..<3_000 where !done() { try? await Task.sleep(for: .milliseconds(1)) }
        XCTAssertTrue(done(), "it never came", file: file, line: line)
    }
    /// Long enough for what is already under way.
    func rest() async { try? await Task.sleep(for: .milliseconds(30)) }

    func enter(_ id: String = "work") async {
        session.begin(workID: id)
        await until { session.phase == .on }
    }
    /// Another point on this thing each time, so that it is asked for.
    func point(_ id: Int) -> CGPoint {
        spots += 1
        return CGPoint(x: id == 1 ? 0.3 : 0.7, y: 0.05 + 0.04 * Double(spots % 20))
    }
    func press(_ id: Int) async {
        XCTAssertTrue(session.down(at: point(id), reach: 0.02))
        await until { session.dragging }
    }
    func letGo() async {
        session.lift()
        await until { session.ready }
    }
    func move(_ id: Int, _ dx: Double, _ dy: Double) async {
        await press(id)
        session.drag(CGSize(width: dx, height: dy))
        await letGo()
    }
    func answerLayers() async {
        await until { board.waitingLayers > 0 }
        board.answerLayers()
    }
    /// What would be saved.
    func expectMoves(_ moves: [Draft.Move], file: StaticString = #filePath, line: UInt = #line) async {
        XCTAssertEqual(session.draftForChecks.map { ($0 as! Draft).moves }, moves, file: file, line: line)
    }
}
