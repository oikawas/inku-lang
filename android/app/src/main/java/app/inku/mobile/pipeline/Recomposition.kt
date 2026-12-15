package app.inku.mobile.pipeline

import app.inku.mobile.data.DdlSource
import java.util.concurrent.CancellationException
import org.json.JSONObject

enum class RecomposeMode(val id: String) {
    Principled("principled"),
    Chance("chance"),
}

data class RecompositionMove(val layer: Int, val from: String, val to: String)

/** Temporary candidate information; the reading is not saved with a work. */
data class RecompositionInfo(
    val moves: List<RecompositionMove> = emptyList(),
    val unchangedReason: String? = null,
)

internal data class RecomposedDdl(val source: String, val info: RecompositionInfo)

internal class LayoutUnavailable(val reason: String) : Exception(reason)

/** Only these two outcomes forbid starting a candidate with a new seed. */
internal fun RecomposedDdl.sourceForDrawing(): String {
    when (val reason = info.unchangedReason) {
        "missing_placement_record", "no_eligible_placement" -> throw LayoutUnavailable(reason)
    }
    return source
}

/** Rust alone decides the ranges; a failed selection keeps the original DDL. */
internal fun recomposeDdl(
    binding: SharedPipelineBinding,
    source: String,
    config: PreparedPipelineConfig,
    mode: RecomposeMode,
    workId: String,
    seed: Long,
    /** The layers the work's laws placed, which keep their place (server `pipeline_compat.py`). */
    lawsLayersJson: String? = null,
    migrationPlacement: JSONObject? = null,
): RecomposedDdl {
    fun unchanged(reason: String) = RecomposedDdl(source, RecompositionInfo(unchangedReason = reason))
    try {
        val input = JSONObject()
            .put("config", JSONObject(config.configJson))
            .put("source", source)
            .put("mode", mode.id)
            .put("seed", java.lang.Long.toUnsignedString(seed))
            .put("work_id", workId)
            .put("migration_placement", migrationPlacement)
            .also { request -> lawsLayersJson?.let { request.put("laws_layers", JSONObject(it)) } }
        val output = JSONObject(binding.recompose(input.toString().encodeToByteArray()).toString(Charsets.UTF_8))
        if (output.has("error")) return unchanged(output.optString("error", "recompose_failed"))
        if (output.optString("schema") != "inku.composition-recompose.v1") {
            return unchanged("invalid_response")
        }
        return when (output.getString("outcome")) {
            "recomposed" -> {
                val selected = output.getString("source")
                require(DdlSource.hasBody(selected))
                val moves = output.getJSONArray("moves")
                val info = RecompositionInfo(moves = (0 until moves.length()).map { index ->
                    val move = moves.getJSONObject(index)
                    val layer = move.getInt("layer")
                    require(layer >= 0)
                    RecompositionMove(layer, move.getString("from"), move.getString("to"))
                })
                RecomposedDdl(selected, info)
            }
            "unchanged" -> unchanged(output.getString("reason"))
            else -> unchanged("invalid_response")
        }
    } catch (error: Exception) {
        if (error is CancellationException) throw error
        return unchanged("recompose_failed")
    } catch (_: LinkageError) {
        return unchanged("binding_unavailable")
    }
}
