import Foundation
import InkuHost
import InkuPersistence

/// The generation information's "Score (JSON)" tab (2026-12-07): Web `scoreJsonPayload` (`+page.svelte`), the
/// work's facts in Web's order and then `score`. A field Swift does not record (`render_hash_short`) is left out,
/// as Web leaves out an undefined one; the score keeps its own pretty form.
enum ScoreJSONPayload {
    struct Facts: Equatable {
        var ddlVersion: String?
        var ddlEngineVersion: String?
        var uiLanguage: String?
        var tokensIn: UInt64?
        var tokensOut: UInt64?
        var derivationKind: String?
        var derivationMetadataJSON: String?
    }

    static func facts(_ information: SavedGenerationInformation?) -> Facts {
        guard let information else { return Facts() }
        return Facts(ddlVersion: information.presentation?.provenance?.ddlVersion,
                     ddlEngineVersion: information.presentation?.provenance?.ddlEngineVersion,
                     uiLanguage: information.presentation?.provenance?.uiLanguage,
                     tokensIn: information.tokenTotalValue(input: true), tokensOut: information.tokenTotalValue(input: false),
                     derivationKind: information.edge?.derivationKind, derivationMetadataJSON: information.edge?.metadataJSON)
    }

    static func fields(_ work: SavedWork, facts: Facts) -> [(String, ExactJSON)] {
        var fields: [(String, ExactJSON)] = []
        func text(_ key: String, _ value: String?) { if let value { fields.append((key, .string(value))) } }
        /// A column that holds a JSON document is shown as that document, else as its text.
        func document(_ key: String, _ value: String?) {
            guard let value else { return }
            fields.append((key, (try? ExactJSON(data: Data(value.utf8))) ?? .string(value)))
        }
        text("stage1_model", work.stage1Model)
        text("stage2_model", work.stage2Model)
        text("render_platform", work.renderPlatform)
        text("render_build_number", work.renderBuildNumber)
        document("render_color_profile", work.renderColorProfile)
        text("render_engine_id", work.renderEngineID)
        text("render_engine_version", work.renderEngineVersion)
        text("ddl_version", facts.ddlVersion)
        text("ddl_engine_version", facts.ddlEngineVersion)
        text("render_canvas_aspect", work.renderCanvasAspect)
        text("render_canvas_aspect_id", work.renderCanvasAspectID)
        if let ratio = work.renderCanvasAspectRatio { fields.append(("render_canvas_aspect_ratio", .number(String(ratio)))) }
        text("instruction_lang_requested", work.instructionLangRequested)
        text("instruction_lang_resolved", work.instructionLangResolved)
        let metadata = facts.derivationMetadataJSON.flatMap { try? ExactJSON(data: Data($0.utf8)) }
        let resolved: ExactJSON = .optional(work.instructionLangResolved)
        fields.append(("stage1_instruction_lang", metadata?["stage1_language"].string.map(ExactJSON.string) ?? resolved))
        fields.append(("stage2_instruction_lang", metadata?["stage2_language"].string.map(ExactJSON.string) ?? resolved))
        text("ui_lang", facts.uiLanguage)
        text("render_hash", work.renderHash)
        text("render_color_catalog_id", work.renderColorCatalogID)
        text("render_color_catalog_name", work.renderColorCatalogName)
        text("render_color_catalog_sub", work.renderColorCatalogSub)
        document("render_color_map", work.renderColorMap)
        text("render_seed", work.renderSeed)
        text("composition_seed", work.compositionSeed)
        text("interpretation_seed", work.interpretationSeed)
        text("description_hash", work.descriptionHash)
        fields.append(("elapsed_ms", work.elapsedMS.map { .number(String($0)) } ?? .null))
        fields.append(("tokens_in", facts.tokensIn.map { .number(String($0)) } ?? .null))
        fields.append(("tokens_out", facts.tokensOut.map { .number(String($0)) } ?? .null))
        text("derivation_kind", facts.derivationKind)
        if facts.derivationKind != nil, let metadata { fields.append(("derivation_metadata", metadata)) }
        return fields
    }

    /// The facts in order, then `score` (the saved Score as the tab showed it before the wrapper).
    static func text(_ work: SavedWork, facts: Facts) -> String {
        var rows = fields(work, facts: facts).map { ExactJSON.string($0.0).text + " : " + indented($0.1.prettyText) }
        let score = (try? ExactJSON(data: Data(work.score.utf8))).map { indented($0.prettyText) } ?? ExactJSON.string(work.score).text
        rows.append(ExactJSON.string("score").text + " : " + score)
        return "{\n" + rows.map { "  " + $0 }.joined(separator: ",\n") + "\n}"
    }

    private static func indented(_ text: String) -> String {
        text.replacingOccurrences(of: "\n", with: "\n  ")
    }
}

/// Web `buildWithPlatform` (`web/src/lib/renderBuild.ts`): the build that drew a work with its device, as in
/// "608 (apple-macos)". Each device numbers its builds separately. The device alone when there is no build;
/// nothing when there is neither.
enum RenderBuild {
    static func text(platform: String?, build: String?) -> String {
        guard let build, !build.isEmpty else { return platform ?? "" }
        guard let platform, !platform.isEmpty else { return build }
        return "\(build) (\(platform))"
    }
}
