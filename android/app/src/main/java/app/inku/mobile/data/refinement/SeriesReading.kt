package app.inku.mobile.data.refinement

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.llm.isLocalVisionModel
import app.inku.mobile.pipeline.CompositionEdgeMetadata
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PipelineHostException
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.pipeline.SketchInput
import org.json.JSONObject

/** What makes a model read a saved work's description again on the phone's series. */
internal sealed interface SeriesReading {
    data object Model : SeriesReading

    sealed interface Composition : SeriesReading

    data class Form(val form: String) : Composition

    /** [form] is the work's own, which stays. */
    data class MainLaw(val law: String, val form: String?) : Composition

    /** [promptDigest] names the prompt a proposed thesis came from; an author's has none. */
    data class Thesis(val text: String, val promptDigest: String? = null) : Composition
}

/** What the author chose, as the core's composition rules read it for the edge. */
internal fun SeriesReading.Composition.settings(modelId: String): JSONObject = JSONObject()
    .put("stage1_model", modelId)
    .put("stage2_model", modelId)
    .apply {
        when (val chosen = this@settings) {
            is SeriesReading.Form -> put("composition_form", chosen.form)
            is SeriesReading.MainLaw -> putOpt("composition_form", chosen.form).put("composition_main_law", chosen.law)
            is SeriesReading.Thesis -> put("composition_thesis", chosen.text)
                .put("composition_thesis_source", if (chosen.promptDigest == null) "author" else "proposed")
                .putOpt("composition_thesis_prompt_digest", chosen.promptDigest)
        }
    }

/**
 * The request of one such drawing, field by field as Swift
 * `AppModel.makeRefinementRequest`: the canvas, the colors, the seeds, Wild and
 * the process words stay the work's, and so does what it was read with. The
 * seeds and the process words are left out here; `prepare` takes the parent's.
 *
 * [context] is the work's saved drawing context, [placement] the describe default.
 */
internal fun seriesReadingRequest(
    item: HistoryItemEntity,
    description: String,
    context: JSONObject?,
    reading: SeriesReading,
    modelId: String,
    placement: PositionNotation,
): PaintRequest {
    val parent = RefinementParent.of(item, description)
    val composition = reading as? SeriesReading.Composition
    val record = context?.optJSONObject("description_ddl")
    val sketched = item.sketchRequested ?: item.sketchState?.let { it != "off" && it != "not_applicable" } ?: false
    val prose = item.sketchText?.takeIf(String::isNotEmpty)
    return PaintRequest(
        description = description,
        stage1Model = modelId,
        stage2Model = modelId,
        colorCatalogId = parent.catalogId,
        canvasAspect = parent.canvasAspect,
        autoRepair = true,
        // `prepare` resolves the language the parent asked for again; a work that kept none keeps the answer.
        instructionLang = item.instructionLangResolved.takeIf { item.instructionLangRequested == null },
        // A new composition takes a sketch in any case: the saved one, or else a new one.
        sketch = if (prose != null) SketchInput(text = prose, grain = item.sketchGrain) else SketchInput(requested = composition != null || sketched),
        // An on-device model draws by stages, whatever the work was drawn by.
        readAndDraw = composition != null || (item.drawRoute == "read_and_draw" && !isLocalVisionModel(modelId)),
        descriptionComposition = composition != null || (item.compositionRequested ?: (record?.optJSONObject("composition") != null)),
        descriptionReview = composition == null &&
            context?.optJSONObject("config")?.optJSONObject("description_ddl")?.optBoolean("review") == true,
        placement = placement,
        compositionForm = (reading as? SeriesReading.Form)?.form ?: (reading as? SeriesReading.MainLaw)?.form,
        compositionMainLaw = (reading as? SeriesReading.MainLaw)?.law,
        compositionThesis = (reading as? SeriesReading.Thesis)?.text,
        renderWild = parent.renderWild,
        parentHistoryId = item.id,
        saveHistory = false,
    )
}

/** What saving that drawing records; [edge] is the core's metadata of a composition. */
internal fun seriesReadingPlan(item: HistoryItemEntity, request: PaintRequest, reading: SeriesReading, edge: Map<String, Any?>): RefinementPlan =
    if (reading is SeriesReading.Model) {
        ComparisonPlanner.modelPlan(request.stage1Model, RefinementParent.of(item, request.description),
            if (request.readAndDraw) "read_and_draw" else "stages", request.placement)
    } else {
        RefinementPlan(
            element = null,
            route = RefinementRoute.Paint,
            catalogId = request.colorCatalogId,
            canvasAspect = request.canvasAspect,
            seeds = PaintSeeds(),
            derivationKind = CompositionEdgeMetadata.COMPOSITION_FORM_CHANGE,
            derivationMetadata = edge,
            stage1Model = request.stage1Model,
            stage2Model = request.stage2Model,
            placement = request.placement,
        )
    }

/**
 * What the edge of a new composition records, or the core's refusal thrown.
 * [parentAnswer] is the composition the work shows, its own or the one it keeps from an ancestor.
 */
internal fun seriesCompositionEdge(item: HistoryItemEntity, parentAnswer: JSONObject?, settings: JSONObject, descriptionLocked: Boolean): Map<String, Any?> =
    CompositionEdgeMetadata.ask(NativePipelineBridge::compositionRules, CompositionEdgeMetadata.request(
        derivationKind = CompositionEdgeMetadata.COMPOSITION_FORM_CHANGE,
        settings = settings,
        parentNodeId = item.lineageNodeId ?: throw PipelineHostException("lineage_parent_unavailable"),
        parentAnswer = parentAnswer,
        historyFound = !item.trashed,
        descriptionLocked = descriptionLocked,
    ))

/**
 * The request that draws a work's edited [text] (Swift
 * `AppModel.makeSavedWorkEditRequest`): [defaults] is what new words would be
 * drawn with, and the canvas, Wild and the process words stay the work's.
 */
internal fun seriesWordsRequest(item: HistoryItemEntity, text: String, defaults: PaintRequest): PaintRequest = defaults.copy(
    description = text,
    originalText = text,
    canvasAspect = RefinementParent.of(item, text).canvasAspect,
    // The saved prose tells of the saved words only.
    sketch = when {
        item.sketchText.isNullOrEmpty() -> SketchInput()
        text == app.inku.mobile.ui.sourceTextOf(item) -> SketchInput(text = item.sketchText, grain = item.sketchGrain)
        else -> SketchInput(requested = true)
    },
    renderWild = RefinementParent.of(item, text).renderWild,
    kotei = null,
    parentHistoryId = item.id,
)

internal const val DESCRIPTION_EDIT_KIND = "description_edit"
