import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

/// The cases of `web/src/lib/features/history/hand-moves.test.ts` about the words.
@MainActor final class HandMovesTests: XCTestCase {
    private let display = DisplaySettings()

    private func move(_ titles: [String], _ dx: Double, _ dy: Double, _ things: [Int] = []) -> String {
        let names = titles.map { "\"\($0)\"" }.joined(separator: ",")
        return #"{"titles":[\#(names)],"things":\#(things),"dx":\#(dx),"dy":\#(dy)}"#
    }
    private func edge(_ metadata: String, kind: String = "layout_change") -> LineageEdge {
        LineageEdge(id: "e", parentNodeID: "p", childNodeID: "c", derivationKind: kind, metadataJSON: metadata, at: 1)
    }
    private func edge(_ moves: [String]) -> LineageEdge { edge(#"{"moves":[\#(moves.joined(separator: ","))]}"#) }
    private func in2(_ words: () -> String?) -> [String?] {
        ["ja", "en"].map { display.preferences.language = $0; return words() }
    }
    private func text(_ moves: String...) -> [String?] {
        in2 { HandMove.text(HandMove.recorded(on: edge(moves)), display: display) }
    }

    func testALayoutChangeNamesWhatWasMovedByHandAndWhereTo() {
        XCTAssertEqual(text(move(["椿"], 0.2, 0.05)), ["椿を右へ", "椿: to the right"])
        XCTAssertEqual(text(move(["椿"], -0.02, -0.3)), ["椿を上へ", "椿: up"])
        XCTAssertEqual(text(move(["椿"], 0.2, -0.15)), ["椿を右上へ", "椿: to the upper right"])
        XCTAssertEqual(text(move(["椿"], 0.2, 0.1)), ["椿を右下へ", "椿: to the lower right"], "half of the longer way is named")
        XCTAssertEqual(text(move(["椿"], 0.00004, 0)), [nil, nil], "less than the core keeps is no move")
        XCTAssertEqual(text(move(["椿", "影"], 0.2, 0), move(["月"], 0, 0.1)), ["椿 ほか 2 つ", "椿 and 2 more"])
        // The same thing's moves are one; a thing back where it was did not move.
        XCTAssertEqual(text(move(["椿"], 0.3, 0), move(["月"], 0, 0.1), move(["椿"], -0.3, 0)), ["月を下へ", "月: down"])
        XCTAssertEqual(text(move(["椿"], 0.3, 0), move(["椿"], -0.3, 0)), [nil, nil])
        // One title can be two things: their numbers tell them apart, or their being moved together.
        XCTAssertEqual(text(move(["花"], 0.2, 0, [1]), move(["花"], -0.2, 0, [2])), ["花 ほか 1 つ", "花 and 1 more"])
        XCTAssertEqual(text(move(["花", "花"], 0.2, 0)), ["花 ほか 1 つ", "花 and 1 more"])
        // Without names, only where to.
        XCTAssertEqual(text(move([], -0.2, 0.2)), ["左下へ", "to the lower left"])
        XCTAssertEqual(text(move([], 0.2, 0), move([], 0.1, 0), move([], 0, 0.1)), ["右へ・下へ", "to the right, down"])
    }

    func testOnlyMovesWithAnAmountAreMovesByHand() {
        let moved = #"{"moves":[\#(move(["椿"], 0.2, 0, [1]))]}"#
        XCTAssertEqual(in2 { derivationText(edge(moved), display: display) }, ["配置（椿を右へ）", "Placement (椿: to the right)"])
        XCTAssertEqual(in2 { derivationText(nil, display: display) }, ["起点", "Origin"])
        display.preferences.language = "ja"
        // "Leave it to chance" records which layer went where; a deleted parent leaves an empty record.
        for left in [#"{"moves":[{"layer":0,"from":"右下","to":"左上"}]}"#, "{}", "", #"{"moves":null}"#, #"{"moves":[null,{"dx":"x","dy":1}]}"#] {
            XCTAssertEqual(derivationText(edge(left), display: display), "配置", left)
        }
        XCTAssertEqual(derivationText(edge(moved, kind: "color_arrangement_change"), display: display), "配色")
        let long = edge([move([String(repeating: "あ", count: 40)], 0.2, 0)])
        XCTAssertEqual(derivationText(long, display: display), "配置（\(String(repeating: "あ", count: 16))…を右へ）")
        XCTAssertEqual(derivationWhole(long, display: display), "配置（\(String(repeating: "あ", count: 40))を右へ）")
        XCTAssertEqual(derivationWhole(edge(moved), display: display), "", "nothing was cut")
    }

    /// The iPhone's series page and the "Change" row read this, and say of a move by hand what they did.
    func testTheDetailOfTheOtherChangesIsAsBefore() {
        display.preferences.language = "ja"
        XCTAssertNil(compositionDerivationDetail(edge([move(["椿"], 0.2, 0, [1])]), display: display))
        let placed = edge(#"{"place":{"title":"椿","at":"center"}}"#)
        XCTAssertEqual(derivationText(placed, display: display), "配置")
        XCTAssertTrue(compositionDerivationDetail(placed, display: display)?.hasPrefix("椿: 置き場の外 → ") == true)
    }

    func testAThingMovedByHandIsNoLongerShownWhereItWas() throws {
        display.preferences.language = "ja"
        let places = [try ExactJSON(data: Data(#"{"thing":3,"at":"center"}"#.utf8))]
        func place(_ number: String?) -> String? { CompositionSection.shownPlace(of: number, places: places, movedThings: [1, 3], display: display) }
        XCTAssertEqual(place("1"), "手で動かした")
        XCTAssertNil(place("2")); XCTAssertNil(place(nil))
        XCTAssertTrue(place("3")?.hasSuffix("（配置を変えて移した）") == true, "the layout was changed after the move by hand")
    }
}
