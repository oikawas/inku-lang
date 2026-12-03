import Foundation
import InkuCore

/// The core's `saved_work` `editor_text_spans`: title lines and description-label ranges with their UTF-16 offsets,
/// so the host does not convert scalar offsets itself.
enum EditorTextSpans {
    struct Row { let range: NSRange; let value: String }

    private static func rows(_ answer: [String: Any], _ key: String) throws -> [Row] {
        guard let rows = answer[key] as? [[String: Any]] else { throw HostError("provider_core_invalid") }
        return try rows.map { row in
            guard let start = row["start_utf16"] as? Int, let end = row["end_utf16"] as? Int, start >= 0, end >= start,
                  let value = row["value"] as? String else { throw HostError("provider_core_invalid") }
            return Row(range: NSRange(location: start, length: end - start), value: value)
        }
    }

    private static func ask(_ text: String) throws -> [String: Any] {
        let request = try JSONSerialization.data(withJSONObject: ["action": "editor_text_spans", "text": text])
        guard let answer = try JSONSerialization.jsonObject(with: InkuCore.savedWork(request)) as? [String: Any],
              answer["outcome"] as? String == "ok" else { throw HostError("provider_core_invalid") }
        return answer
    }

    static func titles(_ text: String) throws -> [Row] { try rows(ask(text), "titles") }
    static func labels(_ text: String) throws -> [Row] { try rows(ask(text), "labels") }
}
