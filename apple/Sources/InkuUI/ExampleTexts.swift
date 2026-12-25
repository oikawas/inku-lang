import Foundation
import InkuHost
import Observation

/// Japanese and English are two separate sets of examples, not translations of each other.
enum ExampleLanguage: String, CaseIterable, Sendable {
    case ja, en

    /// The language of the screen comes first.
    static func ordered(screen: String) -> [Self] { screen == "en" ? [.en, .ja] : [.ja, .en] }

    @MainActor func name(_ display: DisplaySettings) -> String {
        self == .ja ? display.webCopy("historyLanguageJapanese", "日本語") : display.webCopy("historyLanguageEnglish", "英語")
    }
}

/// One text being edited; the id keeps its box when the order changes.
struct ExampleRow: Identifiable, Equatable, Sendable {
    let id: Int
    var text: String
}

/// The example descriptions a new work may start from, and the copy of them being edited in the settings (Web
/// `features/examples/examples.svelte.ts`). The device keeps the languages the author changed; the core has the first
/// texts, the limits and the rules.
@MainActor @Observable final class ExampleTexts {
    typealias Lists = [ExampleLanguage: [String]]
    /// The languages the author changed, as they are kept.
    typealias Kept = [String: [String]]

    private(set) var saved: Lists
    private(set) var rows: [ExampleLanguage: [ExampleRow]]?
    private(set) var saving = false
    private(set) var saveError: String?
    private(set) var justSaved = false
    @ObservationIgnored private var nextID = 0
    @ObservationIgnored private let read: @MainActor () -> Kept?
    /// Returns why the texts were not written, or nil once they are.
    @ObservationIgnored private let write: @MainActor (Kept) async -> String?

    init(read: @escaping @MainActor () -> Kept?, write: @escaping @MainActor (Kept) async -> String?) {
        self.read = read
        self.write = write
        saved = Self.shown(read())
    }

    convenience init(display: DisplaySettings) {
        self.init(read: { display.preferences.exampleDescriptions }, write: { await display.saveExampleDescriptions($0) })
    }

    // MARK: - The core's rules

    static let first: Lists = lists(PipelineDefaults.settings["example_descriptions"])
    static let limits: (count: Int, text: Int) = {
        let limits = PipelineDefaults.settings["limits"]["example_descriptions"]
        guard let count = limits["count"].number.flatMap({ Int($0) }), let text = limits["text"].number.flatMap({ Int($0) }) else {
            preconditionFailure("Core example limits unavailable")
        }
        return (count, text)
    }()

    private nonisolated static func lists(_ value: ExactJSON) -> Lists {
        Dictionary(uniqueKeysWithValues: ExampleLanguage.allCases.map { ($0, (value[$0.rawValue].array ?? []).compactMap(\.string)) })
    }

    private nonisolated static func normalized(_ examples: ExactJSON, mode: String) throws -> (examples: Lists, saved: Kept) {
        let answer = try PipelineDefaults.call(.object(["action": .string("normalize_example_descriptions"), "mode": .string(mode),
                                                        "examples": examples]))
        let saved = lists(answer["saved"])
        return (lists(answer["examples"]), Dictionary(uniqueKeysWithValues: ExampleLanguage.allCases
            .filter { answer["saved"][$0.rawValue].array != nil }.map { ($0.rawValue, saved[$0] ?? []) }))
    }

    private nonisolated static func json(_ kept: Kept) -> ExactJSON { .object(kept.mapValues { .array($0.map(ExactJSON.string)) }) }

    private static func shown(_ kept: Kept?) -> Lists { (try? normalized(json(kept ?? [:]), mode: "round").examples) ?? first }

    /// What a settings file holds, without what the core would not take.
    nonisolated static func kept(raw: ExactJSON) -> Kept? {
        (try? normalized(raw, mode: "round").saved).flatMap { $0.isEmpty ? nil : $0 }
    }

    // MARK: - The copy being edited

    /// What the core would keep of a text: line breaks as one character, no space around it.
    private static func kept(_ text: String) -> String {
        text.replacingOccurrences(of: "\r\n", with: "\n").replacingOccurrences(of: "\r", with: "\n")
            .trimmingCharacters(in: DescriptionLabels.descriptionWhitespace)
    }
    private static func kept(_ rows: [ExampleRow]) -> [String] { rows.map { kept($0.text) }.filter { !$0.isEmpty } }
    /// By code point: Swift's `==` takes a composed and a decomposed kana for the same text.
    private static func same(_ a: [String], _ b: [String]) -> Bool {
        a.count == b.count && zip(a, b).allSatisfy { $0.unicodeScalars.elementsEqual($1.unicodeScalars) }
    }

    private func rows(of texts: [String]) -> [ExampleRow] {
        texts.map { nextID += 1; return ExampleRow(id: nextID, text: $0) }
    }

    func changed(_ language: ExampleLanguage) -> Bool {
        guard let rows = rows?[language] else { return false }
        return !Self.same(Self.kept(rows), saved[language] ?? [])
    }
    func tooLong(_ row: ExampleRow) -> Bool { Self.kept(row.text).unicodeScalars.count > Self.limits.text }
    var dirty: Bool { ExampleLanguage.allCases.contains(where: changed) }
    var canSave: Bool { !saving && dirty && rows?.values.joined().contains(where: tooLong) == false }

    /// The window or the settings page opens. What is being written stays; a language left alone follows what is kept.
    func load() {
        guard !saving else { return }
        let texts = Self.shown(read())
        for language in ExampleLanguage.allCases where rows != nil && !changed(language) && !Self.same(texts[language] ?? [], saved[language] ?? []) {
            rows?[language] = rows(of: texts[language] ?? [])
        }
        saved = texts
        justSaved = false
    }

    /// The settings page is open: it shows the rows, edited or not.
    func startEditing() {
        if rows == nil { rows = saved.mapValues { rows(of: $0) } }
    }

    func setText(_ text: String, of id: Int, in language: ExampleLanguage) {
        // A box that goes hands its text over once more; its row may be gone.
        guard let at = rows?[language]?.firstIndex(where: { $0.id == id }), rows?[language]?[at].text.unicodeScalars.elementsEqual(text.unicodeScalars) == false else { return }
        rows?[language]?[at].text = text
    }

    @discardableResult func add(_ language: ExampleLanguage) -> Int? {
        startEditing()
        guard let count = rows?[language]?.count, count < Self.limits.count else { return nil }
        let row = rows(of: [""])[0]
        rows?[language]?.append(row)
        return row.id
    }

    func remove(_ id: Int, in language: ExampleLanguage) { rows?[language]?.removeAll { $0.id == id } }

    /// One place up (-1) or down (1).
    func move(_ id: Int, by step: Int, in language: ExampleLanguage) {
        guard let list = rows?[language], let from = list.firstIndex(where: { $0.id == id }), list.indices.contains(from + step) else { return }
        rows?[language]?.swapAt(from, from + step)
    }

    /// The first texts of one language, put in the boxes; saved with the rest.
    func putBack(_ language: ExampleLanguage) {
        startEditing()
        rows?[language] = rows(of: Self.first[language] ?? [])
    }

    func isFirst(_ language: ExampleLanguage) -> Bool {
        Self.same(rows?[language].map(Self.kept) ?? saved[language] ?? [], Self.first[language] ?? [])
    }

    func discard() {
        rows = nil
        saveError = nil
        justSaved = false
        startEditing()
    }

    func save() async {
        guard canSave, let rows else { return }
        var wanted = read() ?? [:]
        for language in ExampleLanguage.allCases where changed(language) { wanted[language.rawValue] = Self.kept(rows[language] ?? []) }
        saving = true
        saveError = nil
        justSaved = false
        defer { saving = false }
        do {
            let answer = try Self.normalized(Self.json(wanted), mode: "refuse")
            if let reason = await write(answer.saved) { saveError = reason; return }
            saved = answer.examples
            self.rows = nil
            startEditing()
            justSaved = true
        } catch { saveError = error.localizedDescription }
    }
}

extension AppModel {
    /// A new work whose description is an example the author chose; nothing is drawn. `leaving` runs just before the
    /// work on screen goes. Returns false, with nothing changed, when the author stays with unsaved writing.
    func startFromExample(_ text: String, leaving: () -> Void = {}) async -> Bool {
        guard !isBusy, await mayStartNew(), !isBusy else { return false }
        leaving()
        newWork()
        placeExampleDescription(text)
        return true
    }

    /// The same for the iPhone's window, whose words are always a new work. Only the author's own words are asked
    /// about, by the confirmer of the list in front.
    func putExampleInPhoneBox(_ text: String, asking confirmer: InkuConfirmer) async -> Bool {
        if WritingBox(text: phoneDrawText, settled: phoneExampleText).holdsUnsavedWriting {
            guard await confirmer.ask(display.leaveConfirmation([.description], .replace)) == .run else { return false }
        }
        phoneExampleText = text
        phoneDrawText = text
        return true
    }
}
