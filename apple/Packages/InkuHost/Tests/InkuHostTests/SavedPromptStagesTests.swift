import Foundation
import XCTest
@testable import InkuHost

final class SavedPromptStagesTests: XCTestCase {
    private static func entry(_ action: String, _ system: String, message: String = "message") -> ExactJSON {
        .object(["action": .string(action), "identity": .object(["attempt": .integer(1)]),
                 "prompt": .object(["system": .string(system), "message": .string(message)])])
    }

    // Failure: a saved work dropped the sketch, the composition reading, the laws or the colors, kept the
    // catalog choice, an earlier attempt, or the order the prompt tab shows.
    func testSavedWorkKeepsTheLastPromptOfEachShownStageInCallOrder() throws {
        let journal: ExactJSON = .array([
            Self.entry("generate_sketch", "sketch system", message: "sketch message"),
            Self.entry("select_description_catalog", "catalog system"),
            Self.entry("generate_normalized_ddl", "stage1 first"),
            Self.entry("generate_normalized_ddl", "stage1 retry"),
            Self.entry("place_words", "placement system"),
            Self.entry("read_composition", "composition system", message: "composition message"),
            Self.entry("choose_laws", "laws first", message: "laws message"),
            Self.entry("choose_laws", "laws again", message: "laws message again"),
            Self.entry("choose_colors", "colors system", message: "colors message"),
            Self.entry("complete_visible_ddl_holes", "stage2 system"),
        ])
        let record = try SavedPresentation.capture(delivery: .object([:]), rendered: .object(["metadata": .object([:])]),
            prompts: journal.data, events: Data("[]".utf8), configuration: .object([:]), document: .object(["source": .string("")]))
        let saved = try SavedWorkPresentation(context: .object(["host": .object(["presentation": record])]))
        let prompts = try XCTUnwrap(saved.promptJSON.map { try ExactJSON(data: $0).array })
        XCTAssertEqual(prompts?.map { $0["action"].string ?? "" },
                       ["select_description_catalog", "generate_sketch", "generate_normalized_ddl", "place_words", "read_composition", "choose_laws", "choose_colors",
                        "complete_visible_ddl_holes"])
        XCTAssertEqual(prompts?.map { $0["prompt"]["system"].string ?? "" },
                       ["catalog system", "sketch system", "stage1 retry", "placement system", "composition system", "laws again", "colors system", "stage2 system"])
        XCTAssertEqual(prompts?[1]["prompt"]["message"].string, "sketch message")
        XCTAssertEqual(prompts?[5]["prompt"]["message"].string, "laws message again")
        XCTAssertEqual(saved.promptStages, ["catalog", "sketch", "stage1", "placement", "composition", "laws", "colors", "stage2"])
    }

    // Failure: a work saved before the record named its stages read its sketch and reading as "not sent".
    func testEarlierSavedWorkKeptStageOneAndTwoOnly() throws {
        var record = try SavedPresentation.capture(delivery: .object([:]), rendered: .object(["metadata": .object([:])]),
            prompts: nil, events: Data("[]".utf8), configuration: .object([:]), document: .object(["source": .string("")]))
        record["prompt_stages"] = .null
        XCTAssertEqual(try SavedWorkPresentation(context: .object(["host": .object(["presentation": record])])).promptStages, ["stage1", "stage2"])
    }

    func testCatalogStageIsOnlyKeptWhenDescriptionCatalogWasActuallyChosen() throws {
        func capture(_ entries: [ExactJSON]) throws -> SavedWorkPresentation {
            let record = try SavedPresentation.capture(delivery: .object([:]), rendered: .object(["metadata": .object([:])]),
                prompts: ExactJSON.array(entries).data, events: Data("[]".utf8), configuration: .object([:]), document: .object([:]))
            return try SavedWorkPresentation(context: .object(["host": .object(["presentation": record])]))
        }
        XCTAssertFalse(try capture([Self.entry("generate_normalized_ddl", "system")]).promptStages.contains("catalog"))
        XCTAssertTrue(try capture([Self.entry("select_description_catalog", "system")]).promptStages.contains("catalog"))
        XCTAssertFalse(try capture([Self.entry("write_image_ddl", "system")]).promptStages.contains("catalog"))
    }
    func testCatalogReadingAndChoiceAreDistinctAndLegacyIsPreserved() throws {
        func entry(_ id: String, _ message: String) -> ExactJSON {
            .object(["action": .string("select_description_catalog"), "prompt": .object(["prompt_id": .string(id), "message": .string(message)])])
        }
        func capture(_ entries: [ExactJSON]) throws -> SavedWorkPresentation {
            let record = try SavedPresentation.capture(delivery: .object([:]), rendered: .object([:]), prompts: ExactJSON.array(entries).data,
                events: Data("[]".utf8), configuration: .object([:]), document: .object([:]))
            return try SavedWorkPresentation(context: .object(["host": .object(["presentation": record])]))
        }
        let reading = "inku.description-color-reading-prompt.v1"
        let choice = "inku.description-catalog-choice-prompt.v1"
        let modern = try capture([entry(reading, "first"), entry(reading, "retry"), entry(choice, "choice")])
        XCTAssertEqual(modern.promptStages.prefix(2), ["catalog_reading", "catalog"])
        let prompts = try XCTUnwrap(modern.promptJSON).withUnsafeBytes { try ExactJSON(data: Data($0)).array }
        XCTAssertEqual(prompts?.map { $0["prompt"]["message"].string ?? "" }, ["retry", "choice"])
        let legacy = try capture([entry("old-prompt", "legacy")])
        XCTAssertEqual(legacy.promptStages, ["catalog", "sketch", "stage1", "placement", "composition", "laws", "colors", "stage2"])
    }

}
