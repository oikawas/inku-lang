import Foundation
import InkuHost
import SwiftUI

/// Which words of a work's description each titled section of its instructions came from. A title prints the words the
/// drawing quoted, numbered from the second when two things share them (「月」「月2」, core `composed_thing_titles`).
enum InstructionSections {
    struct Phrase: Equatable, Sendable {
        /// The words, in the description.
        let range: Range<String.Index>
        /// The title of the section to open, as `PhoneInstructionsView(section:)` takes it.
        let section: String
    }

    /// The section titles in source order, each once and without the empty title that only ends a section.
    static func names(in ddl: String) -> [String] {
        let source = ddl as NSString
        var seen = Set<String>()
        return DdlTitles.lineRanges(ddl).compactMap { DdlTitles.name(source.substring(with: $0)) }
            .filter { !$0.isEmpty && seen.insert($0).inserted }
    }

    /// The phrases in the description's order. They never overlap: the longer name takes its words first, and names
    /// that share their words take the first, second, … place where they stand. A name that is not there, or that finds
    /// no place left, has no phrase.
    static func phrases(in description: String, ddl: String) -> [Phrase] {
        let names = names(in: ddl)
        let all = Set(names)
        let wanted = names.enumerated().map { order, name in
            let (base, number) = numbered(name)
            let quotesNumber = !all.contains(base) && !occurrences(of: name, in: description).isEmpty
            return (name: name, words: quotesNumber ? name : base, number: quotesNumber ? 1 : number, order: order)
        }.sorted { ($1.words.count, $0.number, $0.order) < ($0.words.count, $1.number, $1.order) }
        var phrases: [Phrase] = []
        for item in wanted {
            guard let range = occurrences(of: item.words, in: description)
                .first(where: { range in !phrases.contains { $0.range.overlaps(range) } }) else { continue }
            phrases.append(Phrase(range: range, section: item.name))
        }
        return phrases.sorted { $0.range.lowerBound < $1.range.lowerBound }
    }

    /// 「月2」 → 月 and 2. A name with no such number is its own words.
    private static func numbered(_ name: String) -> (words: String, number: Int) {
        let digits = name.reversed().prefix { $0.isASCII && $0.isNumber }.count
        let words = String(name.dropLast(digits))
        guard digits > 0, !words.isEmpty, let number = Int(name.suffix(digits)), number >= 2 else { return (name, 1) }
        return (words, number)
    }

    /// Latin words match whole and in either case ("sun" is not in "sunset").
    private static func occurrences(of words: String, in text: String) -> [Range<String.Index>] {
        guard !words.isEmpty else { return [] }
        func latin(_ character: Character?) -> Bool { character.map { $0.isASCII && ($0.isLetter || $0.isNumber) } ?? false }
        var found: [Range<String.Index>] = []
        var start = text.startIndex
        while let range = text.range(of: words, options: .caseInsensitive, range: start..<text.endIndex) {
            let before = range.lowerBound > text.startIndex ? text[text.index(before: range.lowerBound)] : nil
            let after = range.upperBound < text.endIndex ? text[range.upperBound] : nil
            if !(latin(words.first) && latin(before)), !(latin(words.last) && latin(after)) { found.append(range) }
            start = range.upperBound
        }
        return found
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
                run.underlineStyle = .single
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
