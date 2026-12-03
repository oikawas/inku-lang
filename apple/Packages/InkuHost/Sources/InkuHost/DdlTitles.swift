import Foundation
import InkuCore

/// Core title rules; display callers fall back to unmodified text if core cannot read it.
public enum DdlTitles {
    private static func rows(_ text: String) throws -> [(NSRange, String)] {
        try EditorTextSpans.titles(text).map { ($0.range, $0.value) }
    }

    public static func name(_ line: String) -> String? {
        guard let rows = try? rows(line), rows.count == 1,
              rows[0].0 == NSRange(location: 0, length: (line as NSString).length) else { return nil }
        return rows[0].1
    }

    public static func lineRanges(_ text: String) -> [NSRange] { (try? rows(text).map(\.0)) ?? [] }

    public static func firstSentenceLine(_ text: String) -> String? {
        let ranges = lineRanges(text)
        var offset = 0
        for line in text.components(separatedBy: "\n") {
            let content = line.hasSuffix("\r") ? String(line.dropLast()) : line
            let range = NSRange(location: offset, length: (content as NSString).length)
            if !ranges.contains(range), !content.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return content }
            offset += (line as NSString).length + 1
        }
        return nil
    }

    public static func withoutTitleLines(_ text: String) -> String {
        (try? InkuCore.withoutDdlTitleLines(text)) ?? text
    }

    public static func withoutTitleLinesForDrawing(_ text: String) throws -> String {
        try InkuCore.withoutDdlTitleLines(text)
    }
}
