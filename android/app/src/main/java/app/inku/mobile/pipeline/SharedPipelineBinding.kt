package app.inku.mobile.pipeline

import org.json.JSONObject

/** Thin byte transport implemented by the Android JNI bridge. */
interface SharedPipelineBinding {
    fun placementStates(inputBytes: ByteArray): ByteArray = throw PipelineHostException("placement_unavailable")
    fun placementRewrite(inputBytes: ByteArray): ByteArray = throw PipelineHostException("placement_unavailable")
    fun versionReport(): String
    fun step(snapshotBytes: ByteArray, inputEnvelopeBytes: ByteArray): ByteArray
    fun onpuFromWork(inputBytes: ByteArray): ByteArray =
        """{"error":"binding_onpu_unavailable"}""".encodeToByteArray()
    fun canvasRegistry(): String
    /** Range names and exact bounds; an older binding leaves the DDL display unfolded. */
    fun compositionRanges(): String =
        """{"schema":"inku.composition-ranges.v1","ranges":[]}"""
    /** The core's names for a composition's record (`composition_names`); an older binding has none. */
    fun compositionNames(): String =
        """{"schema":"inku.composition-names.v1","forms":[]}"""
    fun resolvePalette(inputBytes: ByteArray): ByteArray
    fun resolveMacroCatalog(inputBytes: ByteArray): ByteArray
    fun renderSaved(inputBytes: ByteArray): ByteArray
    fun stepSvgLimitedV2(snapshotBytes: ByteArray, inputEnvelopeBytes: ByteArray, maxSvgBytes: Long): NativeSvgOutput {
        val request = JSONObject().put("action", "step_svg_limited_v2")
            .put("snapshot", if (snapshotBytes.isEmpty()) JSONObject.NULL else snapshotBytes.decodeToString())
            .put("input", inputEnvelopeBytes.decodeToString()).put("max_svg_bytes", maxSvgBytes)
        val response = JSONObject(savedWork(request.toString().encodeToByteArray()).decodeToString())
        if (response.optString("outcome") != "ok") throw PipelineHostException("step_svg_limited_v2_refused")
        return NativeSvgOutput(response.getJSONObject("envelope").toString().encodeToByteArray(),
            if (response.isNull("svg")) null else response.getString("svg"))
    }
    fun savedWork(inputBytes: ByteArray): ByteArray = NativePipelineBridge.savedWork(inputBytes)
    fun renderSavedSvgLimited(inputBytes: ByteArray, maxSvgBytes: Long): NativeSvgOutput =
        NativeSvgOutput(renderSaved(inputBytes), null)

    /** Selects other composition ranges without a model; an older binding leaves them alone. */
    fun recompose(inputBytes: ByteArray): ByteArray =
        """{"error":"unavailable"}""".encodeToByteArray()

    /** Saved-work changes are owned by the shared core. */
    fun savedVariants(inputBytes: ByteArray): ByteArray =
        """{"error":"unavailable"}""".encodeToByteArray()

    /** Provider request and response semantics are owned by the shared core. */
    fun providerWire(inputBytes: ByteArray): ByteArray =
        """{"error":"unavailable"}""".encodeToByteArray()

    /**
     * How the image a work is written from is prepared and the drawing shown
     * beside it (`inku.image-input-policy.v1`). A binding without it refuses
     * rather than letting Kotlin pick the sizes.
     */
    fun imageInputPolicy(): String =
        throw PipelineHostException("binding_image_unavailable")

    /** `{"original": [w, h]}` in, `inku.image-canvas.v1` or `{"error"}` out. */
    fun imageCanvas(inputBytes: ByteArray): ByteArray =
        """{"error":"unavailable"}""".encodeToByteArray()

    /** The `draw_image_review` SVG for a snapshot waiting on it: `{"svg"}` or `{"error"}`. */
    fun imageReviewSvg(snapshotBytes: ByteArray, requestBytes: ByteArray): ByteArray =
        """{"error":"unavailable"}""".encodeToByteArray()

    /** The shared record's three states; an older binding reports no recorded ranges. */
    fun completionRangeStates(inputBytes: ByteArray): ByteArray =
        """{"schema":"inku.completion-range-states.v1","ranges":[]}""".encodeToByteArray()

    /** Author-facing reasons for withheld plugin sentences; a host without it has none. */
    fun explainPluginDiagnostics(inputBytes: ByteArray): ByteArray =
        """{"schema":"inku.plugin-diagnostics.v1","plugins":[]}""".encodeToByteArray()

    /**
     * The provider attempt in flight for a stored snapshot, as
     * `{"provider_attempt": {...} | null}`; a host without the call reports none.
     */
    fun providerAttempt(snapshotBytes: ByteArray): ByteArray =
        """{"provider_attempt":null}""".encodeToByteArray()

    /** Reprojects an opaque snapshot using the host facts kept alongside it. */
    fun pipelineView(requestBytes: ByteArray): ByteArray = NativePipelineBridge.savedWork(requestBytes)

    fun runProgress(snapshotBytes: ByteArray): ByteArray =
        """{"run_progress":null}""".encodeToByteArray()

    /**
     * The description every layer reads, with the author's leading numbers and
     * bracketed comments cut by the one shared rule. A binding without it
     * refuses rather than passing the labels through to the core.
     */
    fun pipelineDescription(text: String): String =
        throw PipelineHostException("binding_description_labels_unavailable")

    fun descriptionHash(text: String): String = NativePipelineBridge.descriptionHash(text)
    fun descriptionSourceLabels(text: String): String = NativePipelineBridge.descriptionSourceLabels(text)
    fun renderHash(itemJson: String): String? = NativePipelineBridge.renderHash(itemJson)
    fun canonicalJson(valueJson: String): String? = NativePipelineBridge.canonicalJson(valueJson)
    fun resolveInstructionLanguage(text: String, requested: String?, fallback: String): String? =
        NativePipelineBridge.resolveInstructionLanguage(text, requested, fallback)
    fun normalizeInstructionLanguage(value: String?, default: String): String? =
        NativePipelineBridge.normalizeInstructionLanguage(value, default)

}
