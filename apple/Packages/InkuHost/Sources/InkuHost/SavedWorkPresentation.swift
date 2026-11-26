import Foundation
import InkuCore

/// A save-identity snapshot. Missing legacy records stay missing; they are not
/// reconstructed from the latest execution or the current prompt edition.
public struct SavedWorkPresentation: Sendable {
    public let promptJSON: Data?
    /// The prompt-tab stages this work kept; a kept stage without a prompt called no model.
    public let promptStages: [String]
    public let deliveryJSON: Data?
    public let renderedJSON: Data?
    public let diagnosticsJSON: Data?
    public let eventsJSON: Data?
    public let provenance: GenerationProvenance?

    /// The saved prompt stage, including the two calls that share the catalog action.
    public static func promptStage(for record: ExactJSON) -> String? { SavedPresentation.promptStage(for: record) }

    init(context: ExactJSON) throws {
        let record = context["host"]["presentation"]
        guard record != .null else {
            promptJSON = nil; promptStages = []; deliveryJSON = nil; renderedJSON = nil
            diagnosticsJSON = nil; eventsJSON = nil
            provenance = nil
            return
        }
        guard record["schema"].string == "inku.swift-saved-presentation.v1",
              record["delivery"] == .null || record["delivery"].object != nil,
              record["prompts"] == .null || record["prompts"].array != nil,
              record["rendered"].object != nil,
              record["diagnostics"].object != nil, record["events"].array != nil,
              record.object != nil else { throw HostError("saved_presentation_invalid") }
        promptJSON = record["prompts"] == .null ? nil : record["prompts"].data
        promptStages = record["prompt_stages"].array?.compactMap(\.string) ?? SavedPresentation.earlierPromptStages
        deliveryJSON = record["delivery"] == .null ? nil : record["delivery"].data
        renderedJSON = record["rendered"].data
        diagnosticsJSON = record["diagnostics"].data
        eventsJSON = record["events"].data
        provenance = record["provenance"] == .null ? nil : try JSONDecoder().decode(GenerationProvenance.self, from: record["provenance"].data)
    }
}

enum SavedPresentation {
    /// Server `_SYSTEM_PROMPT_STAGES`: the actions the prompt tab shows, in the order a work calls them.
    static let promptStages = [("select_description_catalog", "catalog_reading"), ("select_description_catalog", "catalog"), ("read_description", "reading"), ("compose_description", "description_composition"),
                               ("write_description_ddl", "description_ddl"), ("review_description_ddl", "description_review"),
                               ("select_image_catalog", "image_catalog"), ("write_image_ddl", "image_ddl"),
                               ("review_image_ddl", "image_review"), ("generate_sketch", "sketch"), ("generate_normalized_ddl", "stage1"),
                               ("read_composition", "composition"), ("choose_laws", "laws"), ("choose_colors", "colors"),
                               ("complete_visible_ddl_holes", "stage2")]
    /// A work saved before 2026-10-13 kept Stage 1 and Stage 2 only.
    static let earlierPromptStages = ["stage1", "stage2"]

    static func promptStage(for record: ExactJSON) -> String? {
        guard let action = record["action"].string else { return nil }
        if action == "select_description_catalog" {
            return record["prompt"]["prompt_id"].string == "inku.description-color-reading-prompt.v1" ? "catalog_reading" : "catalog"
        }
        return promptStages.first { $0.0 == action }?.1
    }

    static func replay(context: ExactJSON, rendered: ExactJSON) throws -> ExactJSON {
        _ = try SavedWorkPresentation(context: context)
        var record = context["host"]["presentation"]
        if record == .null {
            // No compiler or prompt facts can be recovered from an older Score.
            record = .object(["schema": .string("inku.swift-saved-presentation.v1"),
                "prompts": .null, "delivery": .null, "diagnostics": .object([:])])
        }
        let metadata = rendered["metadata"]
        record["rendered"] = .object(["metadata": metadata])
        record["diagnostics"]["render_diagnostics"] = metadata["execution"]
        record["diagnostics"]["resource_execution"] = metadata["resource_execution"]
        record["diagnostics"] = withRenderWarnings(record["diagnostics"], metadata)
        record["events"] = .array([])
        return record
    }

    /// Server keeps the core's render warnings with the work only when this render raised any.
    static func withRenderWarnings(_ diagnostics: ExactJSON, _ metadata: ExactJSON) -> ExactJSON {
        guard var fields = diagnostics.object else { return diagnostics }
        if (metadata["render_warnings"].array ?? []).isEmpty { fields.removeValue(forKey: "render_warnings") }
        else { fields["render_warnings"] = metadata["render_warnings"] }
        return .object(fields)
    }

    static func capture(delivery: ExactJSON, rendered: ExactJSON, prompts: Data?, events: Data,
                        configuration: ExactJSON, document: ExactJSON, disabledPluginNames: [String] = [],
                        provenance: GenerationProvenance? = nil) throws -> ExactJSON {
        let records = try prompts.map { try ExactJSON(data: $0).array ?? [] } ?? []
        // Server records only the last actually requested prompt of each stage.
        let latest = promptStages.compactMap { _, stage in records.last { promptStage(for: $0) == stage } }
        let hasImage = records.contains { ["select_image_catalog", "write_image_ddl", "review_image_ddl"].contains($0["action"].string ?? "") }
        let hasReadAndDraw = records.contains { ["read_description", "compose_description", "write_description_ddl", "review_description_ddl"].contains($0["action"].string ?? "") }
        let hasCatalogChoice = records.contains { $0["action"].string == "select_description_catalog" }
        let hasCatalogReading = records.contains { promptStage(for: $0) == "catalog_reading" }
        let stages = promptStages.filter { entry in
            (hasImage || !entry.1.hasPrefix("image_")) && (entry.1 != "catalog" || (!hasImage && hasCatalogChoice))
                && (entry.1 != "catalog_reading" || (!hasImage && hasCatalogReading))
                && (hasReadAndDraw || !["reading", "description_composition", "description_ddl", "description_review"].contains(entry.1))
        }
        let metadata = rendered["metadata"]
        var diagnostics: ExactJSON = .object([
            "upstream_diagnostics": delivery["upstream_diagnostics"],
            "downstream_diagnostics": delivery["downstream_diagnostics"],
            "resource_omissions": delivery["resource_omissions"],
            "relation_omissions": delivery["relation_omissions"],
            "render_diagnostics": metadata["execution"],
            "resource_execution": metadata["resource_execution"],
        ])
        diagnostics = withRenderWarnings(diagnostics, metadata)
        let names = (document["macro_locks"].array ?? []).compactMap { $0["qualified_name"].string }.map(ExactJSON.string)
        let pluginInput: ExactJSON = .object(["source": document["source"],
            "upstream_diagnostics": delivery["upstream_diagnostics"], "enabled": .array(names),
            "disabled": .array(disabledPluginNames.map(ExactJSON.string))])
        diagnostics["plugin_diagnostics"] = try ExactJSON(data: InkuCore.explainPluginDiagnostics(pluginInput.data))
        return .object(["schema": .string("inku.swift-saved-presentation.v1"),
            "prompts": .array(latest), "prompt_stages": .array(stages.map { .string($0.1) }), "delivery": delivery,
            // The work owns its saved SVG; presentation keeps render diagnostics only.
            "rendered": .object(["metadata": metadata]), "diagnostics": diagnostics,
            "events": try ExactJSON(data: events),
            "provenance": try provenance.map { try ExactJSON(data: JSONEncoder().encode($0)) } ?? .null])
    }
}
