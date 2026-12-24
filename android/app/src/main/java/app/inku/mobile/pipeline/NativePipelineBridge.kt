package app.inku.mobile.pipeline

/** SVG is detached so JSON escaping cannot consume the protocol's byte allowance. */
data class NativeSvgOutput(val jsonBytes: ByteArray, val svg: String?)

/** A saved work's picture split at the held instructions; a part that draws nothing is null, and so is every part of a refusal. */
data class NativeSavedLayers(val jsonBytes: ByteArray, val below: String?, val held: String?, val above: String?)

/** Synchronous owned-byte transport; the host owns scheduling and all effects. */
object NativePipelineBridge : SharedPipelineBinding {
    init {
        System.loadLibrary("inku_render_android")
    }

    external override fun versionReport(): String
    external override fun step(snapshotBytes: ByteArray, inputEnvelopeBytes: ByteArray): ByteArray
    external override fun onpuFromWork(inputBytes: ByteArray): ByteArray
    external fun onpuSynthNew(onpuBytes: ByteArray): Long
    external fun onpuSynthRender(handle: Long, output: FloatArray)
    external fun onpuSynthFade(handle: Long, kind: Int, frames: Int)
    external fun onpuSynthPosition(handle: Long): Long
    external fun onpuSynthFree(handle: Long)
    external override fun canvasRegistry(): String
    external override fun compositionRanges(): String
    external override fun compositionNames(): String
    external override fun resolvePalette(inputBytes: ByteArray): ByteArray
    external override fun resolveMacroCatalog(inputBytes: ByteArray): ByteArray
    external override fun renderSavedSvgLimited(inputBytes: ByteArray, maxSvgBytes: Long): NativeSvgOutput
    external override fun renderSavedLayers(inputBytes: ByteArray, maxSvgBytes: Long): NativeSavedLayers
    external override fun explainPluginDiagnostics(inputBytes: ByteArray): ByteArray
    external override fun recompose(inputBytes: ByteArray): ByteArray
    external fun chunkMoves(inputBytes: ByteArray): ByteArray
    /** The core's composition rules (`composition_rules_json`): the metadata a refinement edge records. */
    external fun compositionRules(inputBytes: ByteArray): ByteArray
    /** The core's saved-work grouping by description (`description_groups`), shared with Server, Web and Swift. */
    external fun descriptionGroups(inputBytes: ByteArray): ByteArray
    external override fun savedVariants(inputBytes: ByteArray): ByteArray
    /** The frames of a work being put together (`line_animation`): `{"frames"}`, or `{"error", "message"}`. */
    external fun lineAnimation(inputBytes: ByteArray): ByteArray
    /** The core's request for other theses and its reading of the answer (`composition_theses`). */
    external fun compositionTheses(inputBytes: ByteArray): ByteArray
    external override fun providerWire(inputBytes: ByteArray): ByteArray
    external override fun imageInputPolicy(): String
    external override fun imageCanvas(inputBytes: ByteArray): ByteArray
    external override fun imageReviewSvg(snapshotBytes: ByteArray, requestBytes: ByteArray): ByteArray
    external override fun placementStates(inputBytes: ByteArray): ByteArray
    external override fun placementRewrite(inputBytes: ByteArray): ByteArray
    external override fun providerAttempt(snapshotBytes: ByteArray): ByteArray
    external override fun runProgress(snapshotBytes: ByteArray): ByteArray
    external override fun pipelineDescription(text: String): String
    external override fun descriptionHash(text: String): String
    external override fun descriptionSourceLabels(text: String): String
    external fun ddlTitleLines(text: String): String
    external fun withoutDdlTitleLines(text: String): String
    external override fun renderHash(itemJson: String): String?
    external override fun canonicalJson(valueJson: String): String?
    external override fun resolveInstructionLanguage(text: String, requested: String?, fallback: String): String?
    external override fun normalizeInstructionLanguage(value: String?, default: String): String?

    /**
     * The experimental 3D viewer's input for one saved work (Web `snapshot()`):
     * `{"score": "<Score text>", "metadata": "<render metadata text>"}` in,
     * `{"json": "<input>"}` or `{"error": "<reason>"}` out.
     */
    external fun ddl3dSnapshot(inputBytes: ByteArray): ByteArray
    external fun lineageGenerations(inputBytes: ByteArray): ByteArray
    external override fun savedWork(inputBytes: ByteArray): ByteArray
    external fun workpackReadLine(line: ByteArray, lineNumber: Long): ByteArray
    external fun workpackPlan(request: ByteArray): ByteArray
    external fun workpackEncodeLine(request: ByteArray): ByteArray
    external fun modelCatalog(inputBytes: ByteArray): ByteArray
    external fun providerAdmission(inputBytes: ByteArray): ByteArray

    /** One saved Saijiki v1 unit in, the same unit in the current edition out (SPEC §3.3). */
    external fun migrateSaijikiV1(inputBytes: ByteArray): ByteArray
    /** One saved Saijiki v2 unit in, the same unit in the current edition out (SPEC §3.3). */
    external fun migrateSaijikiV2(inputBytes: ByteArray): ByteArray
    external fun migrateSaijikiV3(inputBytes: ByteArray): ByteArray
    external fun migrateSaijikiV4(inputBytes: ByteArray): ByteArray
    external fun migratePluginNames(inputBytes: ByteArray): ByteArray
    external fun pluginPackage(inputBytes: ByteArray): ByteArray
    external fun pluginCalls(inputBytes: ByteArray): ByteArray
}
