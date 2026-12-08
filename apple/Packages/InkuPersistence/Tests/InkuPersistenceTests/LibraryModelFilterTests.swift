import Foundation
import Testing
@testable import InkuPersistence

/// I-773: the model filter of the library, as the Web's (v2.15.527 / Build 1603, `model-filter.ts`) and the Server's
/// (`model_filter.py`): the query on every listing path, the counts and the menu's choices.
struct LibraryModelFilterTests {
    private static let sol = "chatgpt:gpt-6.1-sol"
    private static let openAI = "openai:gpt-6.1-sol"
    private static let nim = "nvidia:google/gemma-4-31b-it"
    private static let gemma = "google/gemma-4-31b-it"

    /// Works: two of Sol (one starred), one of OpenAI's Sol written with blanks round it, one whose two steps name two
    /// values of one display name, two with no record (null and empty, blank and null), one of Sol in the trash.
    private static func database() async throws -> (InkuDatabase, URL) {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-model-filter-\(UUID().uuidString)")
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let works: [(String, String, String?, String?)] = [
            ("w-sol-starred", "a quiet field", sol, sol),
            ("w-sol", "a loud harbour", sol, sol),
            ("w-openai", "a grey shore", " \(openAI)\t", "\(openAI)\r\n"),
            ("w-two", "a wide river", nim, gemma),
            ("w-none", "an empty room", nil, ""),
            ("w-blank", "a bare wall", "  ", nil),
            ("w-trash", "a lost boat", sol, nil),
        ]
        for (index, (id, input, first, second)) in works.enumerated() {
            let at = Int64(index + 1)
            try await db.save(SavedWork(id: id, at: at, input: input, score: "{}", svg: "<svg/>",
                                        stage1Model: first, stage2Model: second, lineageNodeID: "node-" + id),
                              node: LineageNode(id: "node-" + id, historyID: id, at: at))
        }
        _ = try await db.setStarred(ids: ["w-sol-starred"], starred: true)
        _ = try await db.setTrashed(ids: ["w-trash"], trashed: true)
        return (db, folder)
    }

    private static func ids(_ db: InkuDatabase, _ query: LibraryQuery) async throws -> Set<String> {
        let page = try await db.libraryPage(query: query, limit: 100, includeSVG: false)
        #expect(page.total == page.items.count)
        return Set(page.items.map(\.id))
    }

    @Test func filterTrimsBlanksAndDropsRepeats() {
        #expect(LibraryModelFilter() == nil)
        #expect(LibraryModelFilter(models: ["", " \t", "\r\n"]) == nil)
        let filter = LibraryModelFilter(models: [" b\n", "a", "a\t", "b"])
        #expect(filter?.models == ["a", "b"])
        #expect(filter == LibraryModelFilter(models: ["b", "a"]))
        #expect(LibraryModelFilter(unrecorded: true)?.models == [])
        // Only ` \t\r\n`, the Server's blank: an ideographic space stays part of the value.
        #expect(LibraryModelFilter.value("\u{3000}x ") == "\u{3000}x")
    }

    @Test func countsEveryValueOutsideTheTrashOncePerWork() async throws {
        let (db, folder) = try await Self.database()
        defer { try? FileManager.default.removeItem(at: folder) }
        let counts = try await db.libraryModelCounts()
        #expect(counts == LibraryModelCounts(models: [
            LibraryModelCount(model: Self.sol, count: 2),
            LibraryModelCount(model: Self.gemma, count: 1),
            LibraryModelCount(model: Self.nim, count: 1),
            LibraryModelCount(model: Self.openAI, count: 1),
        ], unrecorded: 2))
        // The counts do not follow the other filters: a star or a search leaves them as they are.
        _ = try await db.setStarred(ids: ["w-sol"], starred: true)
        #expect(try await db.libraryModelCounts() == counts)
    }

    @Test func choicesFoldDisplayNamesAndPutNoRecordLast() async throws {
        let (db, folder) = try await Self.database()
        defer { try? FileManager.default.removeItem(at: folder) }
        let names = [Self.sol: "ChatGPT / gpt-6.1-sol", Self.nim: "Gemma", Self.gemma: "Gemma"]
        let choices = LibraryModelFilterChoice.choices(try await db.libraryModelCounts(), displayName: { names[$0] ?? "" },
                                                       unrecordedLabel: "モデルの記録なし")
        #expect(choices.map(\.label) == ["ChatGPT / gpt-6.1-sol", "Gemma", Self.openAI, "モデルの記録なし"])
        // The work whose steps name the two Gemma values counts under both (the Web's known double count).
        #expect(choices.map(\.count) == [2, 2, 1, 2])
        #expect(choices[1].filter.models == [Self.gemma, Self.nim])
        #expect(choices[3].filter == LibraryModelFilter(unrecorded: true))
        // Each choice lists exactly its works.
        for (choice, expected) in zip(choices, [["w-sol-starred", "w-sol"], ["w-two"], ["w-openai"], ["w-none", "w-blank"]]) {
            #expect(try await Self.ids(db, LibraryQuery(modelFilter: choice.filter)) == Set(expected))
        }
    }

    @Test func choicesOrderEqualCountsByCodeUnitsAndKeepTheChosenOne() throws {
        let counts = LibraryModelCounts(models: [
            LibraryModelCount(model: "x", count: 3), LibraryModelCount(model: "y", count: 3),
            LibraryModelCount(model: "z", count: 4), LibraryModelCount(model: " ", count: 9),
        ], unrecorded: 0)
        // U+FF21 sorts after U+1F600 by UTF-16 code units (JavaScript `<`), before it by scalars.
        let names = ["x": "\u{FF21}", "y": "\u{1F600}", "z": "z"]
        let choices = LibraryModelFilterChoice.choices(counts, displayName: { names[$0] ?? "" }, unrecordedLabel: "none")
        #expect(choices.map(\.label) == ["z", "\u{1F600}", "\u{FF21}"])
        // No "no record" entry when no work lacks a model.
        #expect(!choices.contains { $0.filter.unrecorded })
        let gone = LibraryModelFilterChoice(label: "Gone", filter: try #require(LibraryModelFilter(models: ["gone"])), count: 5)
        let shown = LibraryModelFilterChoice.shown(choices, selected: gone)
        #expect(shown.last == LibraryModelFilterChoice(label: "Gone", filter: gone.filter, count: 0))
        #expect(LibraryModelFilterChoice.shown(choices, selected: choices[0]) == choices)
        #expect(LibraryModelFilterChoice.shown(choices, selected: nil) == choices)
    }

    @Test func filterJoinsTheOtherFiltersOnEveryPath() async throws {
        let (db, folder) = try await Self.database()
        defer { try? FileManager.default.removeItem(at: folder) }
        let sol = LibraryModelFilter(models: [Self.sol])
        let none = LibraryModelFilter(unrecorded: true)
        let either = LibraryModelFilter(models: [Self.sol], unrecorded: true)
        #expect(try await Self.ids(db, LibraryQuery(modelFilter: sol)) == ["w-sol-starred", "w-sol"])
        // Blank round the recorded value does not hide the work; the chosen value is trimmed the same way.
        #expect(try await Self.ids(db, LibraryQuery(modelFilter: LibraryModelFilter(models: ["\t\(Self.openAI) "]))) == ["w-openai"])
        #expect(try await Self.ids(db, LibraryQuery(modelFilter: LibraryModelFilter(models: [Self.gemma]))) == ["w-two"])
        #expect(try await Self.ids(db, LibraryQuery(modelFilter: none)) == ["w-none", "w-blank"])
        // A choice's values and "no record" are alternatives.
        #expect(try await Self.ids(db, LibraryQuery(modelFilter: either)) == ["w-sol-starred", "w-sol", "w-none", "w-blank"])
        // The star, the search and the trash still apply.
        #expect(try await Self.ids(db, LibraryQuery(starred: true, modelFilter: sol)) == ["w-sol-starred"])
        #expect(try await Self.ids(db, LibraryQuery(text: "harbour", modelFilter: sol)) == ["w-sol"])
        #expect(try await Self.ids(db, LibraryQuery(text: "harbour", modelFilter: none)) == [])
        #expect(try await Self.ids(db, LibraryQuery(trashed: true, modelFilter: sol)) == ["w-trash"])
        // The canvas search (the history strip) is narrowed too, with and without its text.
        #expect(try await Self.ids(db, LibraryQuery(canvasSearch: true, modelFilter: sol)) == ["w-sol-starred", "w-sol"])
        #expect(try await Self.ids(db, LibraryQuery(text: "quiet", canvasSearch: true, modelFilter: sol)) == ["w-sol-starred"])
        #expect(try await Self.ids(db, LibraryQuery(text: "quiet", canvasSearch: true, modelFilter: none)) == [])
        // The position and the lineage groups read the same predicate.
        #expect(try await db.libraryIndex(id: "w-sol-starred", query: LibraryQuery(modelFilter: sol)) == 1)
        #expect(try await db.libraryIndex(id: "w-openai", query: LibraryQuery(modelFilter: sol)) == nil)
        let groups = try await db.libraryGroups(query: LibraryQuery(modelFilter: none), includeSVG: false)
        #expect(groups.total == 2)
        #expect(Set(groups.groups.map(\.representative.id)) == ["w-none", "w-blank"])
    }
}
