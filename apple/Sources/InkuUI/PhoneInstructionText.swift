import Foundation
import InkuCore
import InkuHost
import SwiftUI

/// Which words of a work's description each titled section of its instructions came from, as the shared core reads
/// them (`saved_work` `instruction_sections`).
struct InstructionSections: Equatable, Sendable {
    struct Phrase: Equatable, Sendable {
        /// The words, in the description.
        let range: Range<String.Index>
        /// The title of the section to open, as `PhoneInstructionsView(section:)` takes it.
        let section: String
    }

    /// The section titles in source order, each once and without the empty title that only ends a section.
    private(set) var names: [String] = []
    /// The phrases in the description's order. They never overlap.
    private(set) var phrases: [Phrase] = []

    /// Without an answer from the core the description is shown with no words to press.
    init(description: String, ddl: String) {
        let request = ExactJSON.object(["action": .string("instruction_sections"), "description": .string(description), "ddl": .string(ddl)])
        guard let answer = try? ExactJSON(data: InkuCore.savedWork(request.data)), answer["outcome"].string == "ok" else { return }
        names = (answer["sections"].array ?? []).compactMap(\.string)
        phrases = (answer["phrases"].array ?? []).compactMap { row in
            guard let start = row["start_utf16"].number.flatMap(Int.init), let end = row["end_utf16"].number.flatMap(Int.init), end >= start,
                  let range = Range(NSRange(location: start, length: end - start), in: description),
                  let section = row["section"].string else { return nil }
            return Phrase(range: range, section: section)
        }
    }
}

/// The saijiki word behind a coloured word of the instructions. `DdlHighlighter` gives only the range and the category.
struct SaijikiWordTable {
    private let words: [String: [(token: DdlTokenClass, id: String, language: String)]]

    init(saijiki: [SaijikiCategory]) {
        var words: [String: [(token: DdlTokenClass, id: String, language: String)]] = [:]
        for category in saijiki {
            let token = DdlTokenClass(categoryKey: category.id)
            for word in category.words {
                words[word.japanese.lowercased(), default: []].append((token, word.id, "ja"))
                if let english = word.english, !english.isEmpty {
                    words[english.lowercased(), default: []].append((token, word.id, "en"))
                }
            }
        }
        self.words = words
    }

    /// The same words can stand in two categories; the colour says which one. A place name is coloured apart from its
    /// category, so it falls back to the words alone.
    func word(_ surface: String, token: DdlTokenClass) -> PhoneSaijikiWord? {
        guard let found = words[surface.lowercased()], let word = found.first(where: { $0.token == token }) ?? found.first else { return nil }
        return PhoneSaijikiWord(selection: .builtin(word.id), language: word.language)
    }
}

/// A word whose explanation is open, named in the language it was written in.
struct PhoneSaijikiWord: Hashable, Identifiable {
    let selection: SaijikiView.Selection
    let language: String
    var id: Self { self }
}

/// The instructions as the iPhone's full screen shows them: one row a line, so a long text is laid out as it is reached.
struct PhoneInstructionText {
    struct Row: Identifiable {
        /// The line's number in the source.
        let id: Int
        let section: Int
        let startsSection: Bool
        /// The section's title; nil for a sentence.
        let title: String?
        let text: AttributedString
    }

    private(set) var rows: [Row] = []
    /// The words the rows' links name by index.
    private(set) var words: [PhoneSaijikiWord] = []

    init() {}

    init(ddl: String, highlighter: DdlHighlighter, table: SaijikiWordTable, plugins: [NSRange: String] = [:]) {
        let source = ddl as NSString
        let titles = Set(DdlTitles.lineRanges(ddl))
        let marks = highlighter.marks(ddl)
        var next = 0, offset = 0, section = 0
        var starts = false
        for (number, line) in ddl.components(separatedBy: "\n").enumerated() {
            let content = line.hasSuffix("\r") ? String(line.dropLast()) : line
            let range = NSRange(location: offset, length: (content as NSString).length)
            offset += (line as NSString).length + 1
            var lineMarks: [InkuEditorMark] = []
            while next < marks.count, marks[next].range.location < NSMaxRange(range) {
                lineMarks.append(marks[next]); next += 1
            }
            if titles.contains(range) {
                section += 1; starts = true
                guard let name = DdlTitles.name(content), !name.isEmpty else { continue }
                rows.append(Row(id: number, section: section, startsSection: true, title: name, text: AttributedString(name)))
                starts = false
            } else if !content.trimmingCharacters(in: .whitespaces).isEmpty {
                let text = sentence(source, range: range, marks: lineMarks, table: table, plugins: plugins)
                rows.append(Row(id: number, section: section, startsSection: starts, title: nil, text: text))
                starts = false
            }
        }
    }

    func heading(_ name: String?) -> Row? { name.flatMap { name in rows.first { $0.title == name } } }

    func word(for url: URL) -> PhoneSaijikiWord? {
        guard url.scheme == Self.scheme, let index = url.host().flatMap(Int.init), words.indices.contains(index) else { return nil }
        return words[index]
    }

    private static let scheme = "inku-word"
    private static let numbers = try! NSRegularExpression(pattern: "[0-9０-９]+(?:[.．:：/〜~][0-9０-９]+)*")

    private mutating func sentence(_ source: NSString, range: NSRange, marks: [InkuEditorMark], table: SaijikiWordTable,
                                   plugins: [NSRange: String]) -> AttributedString {
        var text = AttributedString()
        var position = range.location
        for mark in marks {
            let shown = NSIntersectionRange(mark.range, range)
            guard shown.length > 0, shown.location >= position else { continue }
            text += Self.plain(source.substring(with: NSRange(location: position, length: shown.location - position)))
            let surface = source.substring(with: shown)
            var run = AttributedString(surface)
            run.foregroundColor = mark.style.textColor
            let word: PhoneSaijikiWord? = if let id = plugins[mark.range] {
                PhoneSaijikiWord(selection: .plugin(id), language: surface.contains("｛") ? "ja" : "en")
            } else if case .token(let token) = mark.style, token != .emotion, token != .plugin {
                table.word(surface, token: token)
            } else { nil }
            if let word {
                let index = words.firstIndex(of: word) ?? words.count
                if index == words.count { words.append(word) }
                run.link = URL(string: "\(Self.scheme)://\(index)")
            }
            text += run
            position = NSMaxRange(shown)
        }
        return text + Self.plain(source.substring(with: NSRange(location: position, length: NSMaxRange(range) - position)))
    }

    /// Numbers stand back, so the words can be read.
    private static func plain(_ text: String) -> AttributedString {
        var result = AttributedString()
        let source = text as NSString
        var position = 0
        for match in numbers.matches(in: text, range: NSRange(location: 0, length: source.length)) {
            result += AttributedString(source.substring(with: NSRange(location: position, length: match.range.location - position)))
            var number = AttributedString(source.substring(with: match.range))
            number.foregroundColor = .secondary
            result += number
            position = NSMaxRange(match.range)
        }
        return result + AttributedString(source.substring(from: position))
    }
}

extension InkuEditorMark.Style {
    /// The mark's ink alone, for text that is read rather than edited.
    var textColor: Color {
        #if os(macOS)
        (attributes[.foregroundColor] as? NSColor).map(Color.init(nsColor:)) ?? .primary
        #else
        (attributes[.foregroundColor] as? UIColor).map(Color.init(uiColor:)) ?? .primary
        #endif
    }
}
