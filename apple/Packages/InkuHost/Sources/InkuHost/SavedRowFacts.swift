import Foundation
import InkuPersistence

/// Map shared row facts only to columns that already exist in Swift's history table.
enum SavedRowFacts {
    static func parentModelsUnrecorded(_ parent: SavedWork?) -> Bool {
        guard let parent else { return false }
        return [parent.stage1Model, parent.stage2Model].allSatisfy { value in
            value.map { LibraryModelFilter.value($0).isEmpty } ?? true
        }
    }

    static func setCatalogLabels(_ work: inout SavedWork, catalogs: [ExactJSON]) {
        guard let id = work.renderColorCatalogID,
              let catalog = catalogs.first(where: { $0["id"].string == id }) else { return }
        work.renderColorCatalogName = catalog["name"].string
        work.renderColorCatalogSub = catalog["sub"].string
    }

    static func work(_ row: ExactJSON, id: String, at: Int64, svg: String, elapsedMS: Int64,
                     visibility: String, lineageNodeID: String) throws -> SavedWork {
        func scalar(_ key: String) -> String? { row[key].string ?? row[key].number }
        func document(_ key: String) -> String? { row[key].object == nil && row[key].array == nil ? nil : row[key].text }
        guard let input = row["input"].string, row["score"].object != nil,
              let renderHash = row["render_hash"].string, let descriptionHash = row["description_hash"].string else {
            throw HostError("saved_row_facts_invalid")
        }
        var work = SavedWork(id: id, at: at, input: input, score: row["score"].text, svg: svg,
            sourceText: row["source_text"].string, ddl: row["ddl"].string, elapsedMS: elapsedMS,
            stage1Model: row["stage1_model"].string, stage2Model: row["stage2_model"].string,
            catalogID: row["catalog_id"].string, renderEngineID: row["render_engine_id"].string,
            renderEngineVersion: scalar("render_engine_version"), renderColorCatalogID: row["render_color_catalog_id"].string,
            renderColorProfile: document("render_color_profile"), renderColorMap: document("render_color_map"),
            renderCanvasAspect: row["render_canvas_aspect"].string, renderCanvasAspectID: row["render_canvas_aspect_id"].string,
            renderCanvasAspectRatio: row["render_canvas_aspect_ratio"].number.flatMap(Double.init),
            renderSeed: scalar("render_seed"), renderWild: row["render_wild"].bool,
            compositionSeed: scalar("composition_seed"), interpretationSeed: scalar("interpretation_seed"),
            variationAmplitude: scalar("variation_amplitude"), variationSeed: scalar("variation_seed"),
            seedText: scalar("seed_text"), instructionLangRequested: row["instruction_lang_requested"].string,
            instructionLangResolved: row["instruction_lang_resolved"].string,
            sketchText: row["sketch_text"].string, sketchGrain: row["sketch_grain"].string, sketchState: row["sketch_state"].string,
            renderLimits: document("render_limits"), renderHash: renderHash, descriptionHash: descriptionHash,
            historyVisibility: visibility, lineageNodeID: lineageNodeID)
        work.drawRoute = row["draw_route"].string
        work.positionNotation = row["draw_options"]["placement"].string
        work.sketchRequested = row["sketch_requested"].string
        work.compositionRequested = row["composition_requested"].string
        // The process words as they took effect (core saved_row, P9 2026-12-06); none for a picture or a direct DDL.
        work.koteiRequested = row["kotei_requested"].string
        work.catalogMode = row["catalog_mode"].string
        // The core puts a title on the row only for a generated one (saved_row.rs); a child's inherited
        // title is filled from its parent where the parent is read.
        work.title = row["title"].string
        return work
    }
}
