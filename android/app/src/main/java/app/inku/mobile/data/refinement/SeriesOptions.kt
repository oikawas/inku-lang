package app.inku.mobile.data.refinement

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.model.WorkColorSnapshot
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.SharedPipelineBinding
import java.math.BigInteger
import org.json.JSONArray
import org.json.JSONObject

/** The colors one work of a series was drawn with. A work without a record has none to compare. */
internal data class SeriesLook(val catalogId: String?, val colorMap: JSONObject?) {
    companion object {
        fun of(renderMetadataJson: String?): SeriesLook {
            val metadata = json(renderMetadataJson)
            val catalog = listOf("render_color_catalog_id", "catalog_id").firstNotNullOfOrNull { key ->
                (metadata.opt(key) as? String)?.takeIf(String::isNotBlank)
            }
            return SeriesLook(catalog, metadata.optJSONObject("render_color_map")?.takeIf { it.length() > 0 })
        }
    }
}

/** What one edge of a series changed, for a trashed work too. */
internal data class SeriesEdge(val kind: String, val parentNodeId: String, val metadataJson: String)

/**
 * What a series has already drawn, so that the next press draws something else
 * (Swift `PhoneSeriesRun`; `host_collection` of `fixtures/phone-series-choices.json`).
 * A catalog counts once anywhere in the series, an arrangement or a tool only
 * among [parentNodeId]'s own children.
 */
internal class SeriesHistory(val looks: List<SeriesLook>, edges: List<SeriesEdge>, parentNodeId: String) {
    val catalogs: Set<String> = (looks.mapNotNull(SeriesLook::catalogId) +
        edges.filter { it.kind == "catalog_change" }.mapNotNull { json(it.metadataJson).opt("catalog_id_to") as? String }).toSet()

    val arrangements: Set<String> = edges.filter { it.kind == "color_arrangement_change" && it.parentNodeId == parentNodeId }
        .mapNotNull { edge -> json(edge.metadataJson).let { if (it.isNull(INDEX)) null else it.get(INDEX).toString() } }.toSet()

    /** The tools a child was drawn with throughout. */
    val tools: Set<String> = edges.filter { it.kind == "tool_change" && it.parentNodeId == parentNodeId }.mapNotNull { edge ->
        val tools = json(edge.metadataJson).optJSONObject("tools") ?: return@mapNotNull null
        tools.keys().asSequence().mapNotNull { tools.opt(it) as? String }.toSet().singleOrNull()
    }.toSet()

    private companion object {
        const val INDEX = "color_arrangement_index"
    }
}

/** One way to change a work's colors. */
internal sealed interface SeriesColorOption {
    val catalogId: String
    val colorMap: Map<String, String>

    data class Catalog(override val catalogId: String, override val colorMap: Map<String, String>) : SeriesColorOption
    data class Arrangement(val index: BigInteger, override val catalogId: String, override val colorMap: Map<String, String>) : SeriesColorOption
}

/** What one press draws, and whether this kind of change was made before: that decides what a shortage says. */
internal class SeriesOptions<T>(val parent: HistoryItemEntity, val options: List<T>, val tried: Boolean)

/** Gathers the color options; the core chooses among them (`color_choice`). */
internal object SeriesColors {
    private const val ARRANGEMENTS = 8

    /** The first arrangements [used] does not name, over as many pages as that takes. */
    suspend fun unusedArrangements(used: Set<String>, page: suspend (BigInteger) -> ColorArrangementPage): List<BigInteger> {
        val found = mutableListOf<BigInteger>()
        var cursor: BigInteger? = BigInteger.ZERO
        while (cursor != null && found.size < ARRANGEMENTS) {
            val read = page(cursor)
            found += read.entries.filter { it.toString() !in used }
            cursor = read.nextCursor
        }
        return found.take(ARRANGEMENTS)
    }

    /** [options] in the shared order: the catalogs as they are listed, then the arrangements by page. */
    fun choose(
        scoreJson: String,
        svg: String,
        colors: WorkColorSnapshot,
        renderSeed: String?,
        options: List<SeriesColorOption>,
        taken: List<SeriesLook>,
        count: Int,
        binding: SharedPipelineBinding = NativePipelineBridge,
    ): List<SeriesColorOption> {
        val rows = JSONArray(options.mapIndexed { index, option ->
            JSONObject().put("id", index.toString())
                .put("group", if (option is SeriesColorOption.Catalog) "catalog_change" else "color_arrangement_change")
                .put("catalog_id", option.catalogId).put("color_map", JSONObject(option.colorMap))
        })
        val seen = JSONArray(taken.filter { it.catalogId != null && it.colorMap != null }
            .map { JSONObject().put("catalog_id", it.catalogId).put("color_map", it.colorMap) })
        val answer = SharedSavedVariants.call("color_choice", "\"score\":$scoreJson,\"svg\":${SharedSavedVariants.q(svg)}," +
            "\"color_map\":${SharedSavedVariants.stringMap(colors.colorMap)},\"catalog_id\":${SharedSavedVariants.q(colors.catalogId)}," +
            "\"render_seed\":${renderSeed?.let(SharedSavedVariants::q)},\"options\":$rows,\"taken\":$seen,\"count\":$count", binding).value
        val ids = answer.getJSONArray("ids")
        return (0 until ids.length()).map { options[ids.getString(it).toInt()] }
    }
}

private fun json(text: String?): JSONObject = runCatching { JSONObject(text.orEmpty()) }.getOrDefault(JSONObject())
