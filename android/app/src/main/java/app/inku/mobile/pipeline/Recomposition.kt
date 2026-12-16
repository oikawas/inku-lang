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

internal data class RecomposedDdl(val source: String, val info: RecompositionInfo, val placementRecordJson: String? = null)

internal class LayoutUnavailable(val reason: String) : Exception(reason)

/** A normal unchanged result can still refuse a drawing. */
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
    placementRecord: JSONObject? = null,
): RecomposedDdl {
    fun composition(record: JSONObject?): Boolean {
        val rows = record?.optJSONArray("placements") ?: return false
        return (0 until rows.length()).any { rows.optJSONObject(it)?.optString("by") == "composition" }
    }
    fun validRecord(record: JSONObject?): Boolean {
        if (record?.optString("schema") != "inku.placement-record.v1" || !composition(record)) return false
        val rows = record.getJSONArray("placements")
        return (0 until rows.length()).all { i ->
            val row = rows.optJSONObject(i) ?: return@all false
            row.opt("kind") is String && row.opt("by") is String && row.opt("sentence") is String &&
                row.opt("words") is String && row.optJSONArray("numbers")?.let { numbers ->
                    numbers.length() > 0 && (0 until numbers.length()).all { numbers.opt(it) is String }
                } == true
        }
    }
    val needsRecord = composition(placementRecord)
    fun unchanged(reason: String) = RecomposedDdl(source, RecompositionInfo(unchangedReason = reason), placementRecord?.toString())
    fun failure(reason: String): RecomposedDdl {
        if (needsRecord) throw LayoutUnavailable(reason)
        return unchanged(reason)
    }
    try {
        val input = JSONObject()
            .put("config", JSONObject(config.configJson))
            .put("source", source)
            .put("mode", mode.id)
            .put("seed", java.lang.Long.toUnsignedString(seed))
            .put("work_id", workId)
            .put("migration_placement", migrationPlacement)
            .put("placement_record", placementRecord)
            .also { request -> lawsLayersJson?.let { request.put("laws_layers", JSONObject(it)) } }
        val output = JSONObject(binding.recompose(input.toString().encodeToByteArray()).toString(Charsets.UTF_8))
        if (output.has("error")) return failure(output.optString("error", "recompose_failed"))
        if (output.optString("schema") != "inku.composition-recompose.v1") {
            return failure("invalid_response")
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
                val record = output.optJSONObject("placement_record")
                if (needsRecord && (!validRecord(record) ||
                        moves.length() == 0)) return failure("invalid_response")
                RecomposedDdl(selected, info, record?.toString())
            }
            "unchanged" -> {
                val reason = output.getString("reason")
                if (reason in setOf("binding_unavailable", "invalid_request", "internal_invariant", "internal",
                        "invalid_response", "recompose_failed")) failure(reason) else unchanged(reason)
            }
            else -> failure("invalid_response")
        }
    } catch (error: Exception) {
        if (error is LayoutUnavailable || error is CancellationException) throw error
        return failure("recompose_failed")
    } catch (_: LinkageError) {
        return failure("binding_unavailable")
    }
}
