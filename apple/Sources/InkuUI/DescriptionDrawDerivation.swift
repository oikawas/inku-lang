import Foundation
import InkuHost

/// Which edge a drawing from the describe tab writes: Web `derivation.ts` `submitDerivationKind`, as its caller in
/// `features/work/state.svelte.ts` `submit` asks it. A fork from a held work is a description edit; otherwise one
/// edge, one cause, so changed words are a description edit and unchanged words a replay. Apple carries no canvas
/// aspect change as a derivation, and Web's caller never sends a grain change from this tab, so neither row is here.
enum DescriptionDrawDerivation {
    /// `parentSource` is the shown work's `source_text`, else its `input`; without one the words count as unchanged,
    /// as Web compares the input with itself. The edges are trimmed as Web's `trimBatchWhitespace` trims them
    /// (`features/batch/batch-lines.ts`; `DescriptionLabels.descriptionWhitespace` holds the same characters).
    static func kind(hasParent: Bool, fork: Bool, description: String, parentSource: String?) -> String {
        guard hasParent else { return "new" }
        if fork { return "description_edit" }
        func trimmed(_ text: String) -> String { text.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace) }
        return trimmed(description) == trimmed(parentSource ?? description) ? "replay" : "description_edit"
    }
}
