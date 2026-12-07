package app.inku.mobile.pipeline

import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.ModelResponse
import kotlinx.coroutines.CancellationException
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/**
 * Commit and execution stores that live only as long as one package check.
 * A plugin's examples are drawn without touching the works database, as Swift
 * draws them over a throwaway database (`PluginPackageRepository.check`).
 */
class MemoryPipelineStores : PipelineCommitStore, PipelineExecutionStore {
    private val commitCount = AtomicInteger()
    private val executions = ConcurrentHashMap<String, ByteArray>()

    /** How many authoring commits the check made (only ever in memory). */
    val commits: Int get() = commitCount.get()
    val executionCount: Int get() = executions.size

    override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String {
        commitCount.incrementAndGet()
        val action = JSONObject(actionJson)
        val payload = action.getJSONObject("payload")
        return JSONObject().put("tag", "visible_normalized_ddl_committed").put("identity", action.getJSONObject("identity"))
            .put("ddl_digest", payload.getString("ddl_digest"))
            .put("revision", payload.getJSONObject("authority").getJSONObject("next_state").get("revision"))
            .put("authority_digest", payload.getString("authority_digest")).toString()
    }

    override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) {
        executions[executionId] = stateBytes.copyOf()
    }

    override suspend fun compareAndSet(ownerId: String, executionId: String, expectedSequence: String, nextSequence: String, stateBytes: ByteArray): Boolean {
        executions[executionId] = stateBytes.copyOf()
        return true
    }

    override suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String,
        expectedState: ByteArray, nextState: ByteArray): Boolean {
        if (executions[executionId]?.contentEquals(expectedState) != true) return false
        executions[executionId] = nextState.copyOf()
        return true
    }

    override suspend fun load(ownerId: String, executionId: String): ByteArray? = executions[executionId]?.copyOf()
}

/** A provider that refuses every call: an example is a DDL and never asks a model (Swift `PluginExampleNoProvider`). */
object PluginExampleNoProvider : ModelProvider {
    override val providerId = "plugin-example"
    override suspend fun generate(request: ModelRequest): ModelResponse = throw PipelineHostException("plugin_example_provider_forbidden")
}

/** Draws a plugin package's examples for core's `check_finish` (Swift `PluginPackageRepository.check`). */
object PluginExamples {
    /** Swift `PluginPackageRepository.exampleReasons`: each diagnostic's and omission's reason, string or object. */
    fun reasons(delivery: JSONObject?): JSONArray {
        val out = JSONArray()
        if (delivery == null) return out
        fun accept(value: Any?) {
            if (value is String && value.isNotEmpty()) out.put(value) else if (value is JSONObject) out.put(value)
        }
        for (key in listOf("upstream_diagnostics", "downstream_diagnostics")) {
            val items = delivery.optJSONArray(key) ?: continue
            for (i in 0 until items.length()) accept(items.optJSONObject(i)?.opt("reason"))
        }
        val omissions = delivery.optJSONArray("resource_omissions")
        if (omissions != null) for (i in 0 until omissions.length()) accept(omissions.optJSONObject(i)?.optJSONObject("cause")?.opt("reason"))
        return out
    }

    /**
     * A pipeline of its own over memory stores and the refusing provider; it
     * never reaches Room or a model. [plugins] is what new works are drawn
     * with when every package is on (Swift draws with `HostSettings()`).
     */
    fun pipeline(plugins: PluginInstallation, stores: MemoryPipelineStores = MemoryPipelineStores(),
        binding: SharedPipelineBinding = NativePipelineBridge): AndroidWorkPipeline =
        AndroidWorkPipeline(binding, PluginExampleNoProvider, stores, stores, readHistory = { null }, plugins = { plugins })

    /** The `check_finish` drawings for every entry of `check_start.draw`. */
    suspend fun draw(started: JSONObject, pipeline: AndroidWorkPipeline): JSONArray {
        val imported = started.optJSONArray("imported").let { array ->
            if (array == null) emptyList() else (0 until array.length()).map { array.getJSONObject(it) }
                .map { ImportedPluginDefinition(it.getJSONObject("definition").toString(), it.optString("note", "")) }
        }
        val drawings = JSONArray()
        val draw = started.optJSONArray("draw") ?: JSONArray()
        for (i in 0 until draw.length()) {
            val example = draw.getJSONObject(i)
            drawings.put(drawOne(pipeline, example.optString("id"), example.optString("language", "ja"), example.optString("ddl"), imported))
        }
        return drawings
    }

    /**
     * One example with Swift's values: default catalogue, square paper, seed 1
     * and composition seed 1, no Wild, no paper declaration, nothing saved.
     */
    suspend fun drawOne(pipeline: AndroidWorkPipeline, id: String, language: String, ddl: String,
        imported: List<ImportedPluginDefinition>): JSONObject {
        val request = PaintRequest("", stage1Model = "plugin-example:none", stage2Model = "plugin-example:none",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = false, renderSeed = 1L, compositionSeed = 1L,
            instructionLang = language, renderWild = false, importedPlugins = imported, saveHistory = false, declareCanvas = false)
        return try {
            val result = pipeline.composeFromDdl(ddl, request)
            val view = result.pipelineView
            val reasons = reasons(view?.deliveryJson?.let(::JSONObject))
            val marks = view?.scoreJson?.let { JSONObject(it).optJSONArray("instructions")?.length() } ?: 0
            val svg = result.displaySvg
            val stopped = if (reasons.length() == 0 && svg.isEmpty()) JSONArray().put("example_not_drawn") else reasons
            drawing(id, svg, marks, stopped)
        } catch (stop: PipelineInteractionRequired) {
            // Swift's host returns the stopped view; Android throws it.
            val reasons = reasons(stop.view.deliveryJson?.let(::JSONObject))
            drawing(id, "", 0, if (reasons.length() == 0) JSONArray().put("example_not_drawn") else reasons)
        } catch (error: CancellationException) {
            throw error
        } catch (error: PipelineHostException) {
            drawing(id, "", 0, JSONArray().put(error.code))
        } catch (error: Exception) {
            drawing(id, "", 0, JSONArray().put("example_not_drawn"))
        }
    }

    private fun drawing(id: String, svg: String, marks: Int, reasons: JSONArray): JSONObject =
        JSONObject().put("id", id).put("svg", svg).put("marks", marks).put("reasons", reasons)
}
