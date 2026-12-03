import Foundation
import InkuCore

/// The composition forms a "change the composition form" refinement may ask for (Web `composition-form.ts`
/// `COMPOSITION_FORMS`, Server `pipeline_product.py`). The core decides the form from them through
/// `authoring.composition.form`.
public enum CompositionForm {
    /// Read once from the core's composition vocabulary (`InkuCore.compositionNames()`), in the core's order.
    public static let all: [String] = {
        guard let table = (try? JSONSerialization.jsonObject(with: InkuCore.compositionNames())) as? [String: Any] else { return [] }
        return (table["forms"] as? [[String: Any]] ?? []).compactMap { $0["id"] as? String }
    }()
    public static let derivationKind = "composition_form_change"

    /// Server `pipeline_product.py`: a form is accepted only when drawing in words with composition on, and only one
    /// of the seven.
    static func validate(_ request: GenerationRequest) throws {
        guard request.descriptionCompositionForm != nil || request.descriptionCompositionMainLaw != nil || request.descriptionCompositionThesis != nil else { return }
        guard case .description = request.authoring, request.drawRoute == "read_and_draw",
              request.descriptionComposition == true,
              request.descriptionCompositionForm.map(all.contains) ?? true else {
            throw HostError("invalid_authoring_options")
        }
    }
}
