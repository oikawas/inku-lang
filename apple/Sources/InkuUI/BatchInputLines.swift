import Foundation
import InkuHost

/// The editor and the journal count physical input lines, including empty lines.
public enum BatchInputLines {
    public static func normalizedText(_ text: String) -> String {
        let answer = linesAnswer(text)
        guard let normalized = answer["text"].string else { preconditionFailure("Core batch lines unavailable") }
        return normalized
    }

    public static func physicalLines(in text: String) -> [String] {
        lines(in: text).map(\.text)
    }

    public static func entries(in text: String) -> [(line: Int, text: String)] {
        lines(in: text).filter { !$0.text.isEmpty }
    }

    private static func linesAnswer(_ text: String) -> ExactJSON {
        guard let answer = try? PipelineDefaults.call(.object(["action": .string("batch_lines"), "text": .string(text)])) else {
            preconditionFailure("Core batch lines unavailable")
        }
        return answer
    }

    private static func lines(in text: String) -> [(line: Int, text: String)] {
        guard let rows = linesAnswer(text)["lines"].array else { preconditionFailure("Core batch lines unavailable") }
        return rows.map { row in
            guard let line = row["line"].number.flatMap(Int.init), let text = row["text"].string else {
                preconditionFailure("Core batch line invalid")
            }
            return (line, text)
        }
    }

    /// Web `numberedBatchLines(prompt, paintable)` (batch/resume.ts:48-56, `+page.svelte:513`): the lines a run sends,
    /// numbered over every physical line. A line left with nothing to draw once the author's numbers and comments are
    /// cut is not sent, and its number is skipped, so a work still carries the line it was written on.
    public static func paintableEntries(in text: String) -> [(line: Int, text: String)] {
        paintableEntries(in: text, isPaintable: DescriptionLabels.hasDrawableText)
    }

    static func paintableEntries(in text: String, isPaintable: (String) -> Bool) -> [(line: Int, text: String)] {
        paintableEntries(entries(in: text), isPaintable: isPaintable)
    }

    static func paintableEntries(_ entries: [(line: Int, text: String)], isPaintable: (String) -> Bool) -> [(line: Int, text: String)] {
        entries.filter { isPaintable($0.text) }
    }

    /// Web `batch.nonEmpty`: the count shown under the box, the same lines the run sends.
    public static func paintableCount(in text: String) -> Int { paintableEntries(in: text).count }
}
