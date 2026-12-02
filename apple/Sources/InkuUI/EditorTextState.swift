import CoreText
import Foundation

/// State shared by the native editors. Byte keys preserve distinct Unicode spellings.
struct EditorTextState {
    private var language: (source: Data, key: String, value: String)?
    private var descriptionLines: [Data: [InkuEditorMark]] = [:]

    mutating func completionLanguage(_ text: String, completions: DdlCompletions) -> String {
        let source = Data(text.utf8)
        if let language, language.source == source, language.key == completions.languageKey { return language.value }
        let value = completions.language(text)
        language = (source, completions.languageKey, value)
        return value
    }

    func completionMatch(text: String, caret: Int, active: CompositionRanges.NumericRange?,
                         completions: DdlCompletions, language: String) -> DdlCompletions.Match? {
        let body = active.map { NSRange(location: $0.bodyStart, length: $0.bodyEnd - $0.bodyStart) }
        return completions.match(text: text, caret: caret, excluded: body, resolvedLanguage: language)
    }

    mutating func descriptionMarks(_ source: String) -> [InkuEditorMark] {
        var next: [Data: [InkuEditorMark]] = [:]
        var offset = 0
        var result: [InkuEditorMark] = []
        for line in source.components(separatedBy: "\n") {
            let key = Data(line.utf8)
            let local = next[key] ?? descriptionLines[key] ?? InkuEditorMark.descriptionLabels(line)
            next[key] = local
            result += local.map { InkuEditorMark(range: NSRange(location: $0.range.location + offset, length: $0.range.length), style: $0.style) }
            offset += line.utf16.count + 1
        }
        descriptionLines = next
        return result
    }
}

func inkuEditorGutterWidth(_ number: CTLine) -> CGFloat {
    max(34, ceil(CGFloat(CTLineGetTypographicBounds(number, nil, nil, nil)) + 18))
}
