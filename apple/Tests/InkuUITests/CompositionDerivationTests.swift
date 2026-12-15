import XCTest
import InkuPersistence
import InkuHost
@testable import InkuUI

final class CompositionDerivationTests: XCTestCase {
    @MainActor func testLayoutRefusalsAndLegacyRedraws() throws {
        let display = DisplaySettings()
        let refusals = ["missing_placement_record", "no_eligible_placement"]
        let redraws = ["nothing_to_move", "laws_placed", "not_canonical", "unsupported_sentence",
                       "unplaced_sentence", "author_range", "no_other_answer", "same_ranges", "unsolved",
                       "not_canonical_after", "binding_unavailable", "invalid_request", "internal_invariant",
                       "internal", "invalid_response", "recompose_failed"]
        XCTAssertEqual(Set(Recomposition.reasons.keys), Set(refusals + redraws))
        for reason in refusals + redraws {
            let result = Recomposition.unchanged(.principled, reason)
            display.preferences.language = "ja"
            let japanese = result.lines(display: display)
            XCTAssertEqual(japanese.first, Recomposition.reasons[reason])
            display.preferences.language = "en"
            let english = result.lines(display: display)
            XCTAssertNotEqual(english.first, japanese.first, reason)
            if refusals.contains(reason) {
                XCTAssertEqual(japanese.count, 1)
                XCTAssertEqual(english.count, 1)
                XCTAssertThrowsError(try result.sourceForDrawing(display: display)) {
                    XCTAssertEqual($0.localizedDescription, english.first)
                }
            } else {
                XCTAssertEqual(english.count, 2)
                XCTAssertNil(try result.sourceForDrawing(display: display))
            }
        }
    }

    @MainActor func testMigratedPlacementKeepsSeedOnlyRedraw() throws {
        let source = #"Place one blue circle at "bottom" (horizontal 0 to 1, vertical 2/3 to 1)."#
        let request = try Bootstrap().request(inputMode: "ddl", source: source, description: "", language: "en",
                                              catalogID: "default", canvasID: "square", seed: "42", wild: false,
                                              settings: HostSettings(), compositionSeed: "42")
        let config = try ExactJSON(data: request.configuration)
        let marker = Data(#"{"words":[],"consumed":false,"legacy_redraw":true}"#.utf8)
        for mode in [Recomposition.Mode.principled, .chance] {
            XCTAssertEqual(Recomposition.choose(configuration: config, source: source, mode: mode, seed: "43").reason,
                           "missing_placement_record")
            let choice = Recomposition.choose(configuration: config, source: source, mode: mode, seed: "43",
                                              migrationPlacement: marker)
            XCTAssertEqual(choice.reason, "nothing_to_move")
            XCTAssertNil(try choice.sourceForDrawing(display: DisplaySettings()))
        }
    }

    @MainActor func testThesisHeadMatchesWebFourteenUnicodeScalars() {
        let display = DisplaySettings()
        let edge = LineageEdge(id: "e", parentNodeID: "p", childNodeID: "c", derivationKind: "composition_form_change",
            metadataJSON: #"{"thesis_from":"短い","thesis_to":"あいうえおかきくけこさしすせそた"}"#, at: 1)
        let detail = compositionDerivationDetail(edge, display: display)
        XCTAssertEqual(detail, "命題: 短い → あいうえおかきくけこさしすせ…")
    }
}
