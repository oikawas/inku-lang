package app.inku.mobile.pipeline

import app.inku.mobile.data.refinement.SharedSavedVariants
import org.json.JSONArray
import org.json.JSONObject

/** Fractions of the paper's width and height. */
data class GrabBox(val left: Double, val top: Double, val right: Double, val bottom: Double)

/** What moves with one hold: the instruction lines and the drawn instructions, their box, and how far they may go. */
data class GrabPiece(
    val lines: List<Int>,
    val instructions: List<Int>,
    val box: GrabBox,
    val dx: ClosedRange<Double>,
    val dy: ClosedRange<Double>,
)

/** One thing of a picture that can be held. [together] contains [alone], and equals it when nothing comes along. */
data class GrabUnit(val id: Int, val title: String?, val text: String, val alone: GrabPiece, val together: GrabPiece)

/** The things that can be moved; [picked] is the id of the one under the finger. */
class GrabFound(val units: List<GrabUnit>, val picked: Int?)

/** The picture in the order it is painted: under the held thing, the thing itself, and over it. SVG. */
class GrabLayers(val below: String?, val held: String, val above: String?)

sealed interface GrabTo {
    data class By(val dx: Double, val dy: Double) : GrabTo

    /** One of the nine places, for the middle of the lines [about]. */
    data class Place(val at: String, val about: List<Int>) : GrabTo
}

/** The core's own name of why it does not do this. */
class GrabRefused(val reason: String) : Exception(reason)

/** A work and the moves laid over it. Nothing is written until it is saved, and a move makes another draft. */
class GrabDraft internal constructor(
    val workId: String,
    internal val parentScoreJson: String,
    internal val request: PaintRequest,
    internal val render: AndroidWorkPipeline.SavedRenderRequest,
    internal val scene: GrabScene,
) {
    val moveCount: Int get() = scene.moves.size

    internal fun renderInput(): String = render.drawing(scene.scoreJson).inputJson

    internal fun units(point: Pair<Double, Double>?, reach: Double?): GrabFound {
        val fields = buildString {
            append("\"render\":").append(renderInput())
            point?.let { append(",\"point\":[${it.first},${it.second}]") }
            reach?.let { append(",\"reach\":$it") }
        }
        val answer = JSONObject(scene.ask("grab_map", fields))
        val units = answer.getJSONArray("units")
        return GrabFound(
            (0 until units.length()).mapNotNull { index -> grabUnit(units.getJSONObject(index)) },
            if (answer.isNull("picked")) null else answer.getInt("picked"),
        )
    }

    internal fun shifted(lines: List<Int>, to: GrabTo): GrabShifted {
        val next = scene.shifted(lines, to)
        val move = next.moves.last()
        return GrabShifted(GrabDraft(workId, parentScoreJson, request, render, next), move.dx, move.dy)
    }
}

/** The draft after a move, and how far the thing really went. */
class GrabShifted(val draft: GrabDraft, val dx: Double, val dy: Double)

/** What the core reads beside the DDL and the Score: the work's configuration, its composition records and its kind of edge. */
internal data class GrabFacts(
    val configJson: String,
    val ownRecordJson: String?,
    val inheritedRecordJson: String?,
    val derivationKind: String?,
)

/** One move as it was made, enough to make it again, and the [record] the lineage keeps of it. */
internal class GrabMove(val lines: List<Int>, val dx: Double, val dy: Double, val record: Map<String, Any?>)

/** The DDL and the Score after [moves]. The Score is always the text that was saved or that the core wrote. */
internal class GrabScene(
    val facts: GrabFacts,
    val ddl: String,
    val scoreJson: String,
    val moves: List<GrabMove> = emptyList(),
) {
    /** The core's answer as it was written; [fields] is the inside of a JSON object. */
    fun ask(action: String, fields: String): String {
        val request = "{\"action\":\"$action\",\"config\":${facts.configJson},\"ddl\":${JSONObject.quote(ddl)}," +
            "\"own_record\":${facts.ownRecordJson},\"inherited_record\":${facts.inheritedRecordJson}," +
            "\"derivation_kind\":${facts.derivationKind?.let(JSONObject::quote)},$fields}"
        val raw = NativePipelineBridge.chunkMoves(request.encodeToByteArray()).toString(Charsets.UTF_8)
        val answer = JSONObject(raw)
        if (answer.optString("outcome") != "ok") {
            // A request the core cannot read answers `error` alone.
            throw GrabRefused(answer.optString("reason").ifEmpty { answer.optString("error", "grab_unavailable") })
        }
        return raw
    }

    fun shifted(lines: List<Int>, to: GrabTo): GrabScene {
        val destination = when (to) {
            is GrabTo.By -> "{\"dx\":${to.dx},\"dy\":${to.dy}}"
            is GrabTo.Place -> "{\"at\":${JSONObject.quote(to.at)},\"about\":${to.about}}"
        }
        val raw = ask("shift", "\"score\":$scoreJson,\"lines\":$lines,\"to\":$destination")
        val answer = JSONObject(raw)
        val move = answer.getJSONObject("move")
        val made = GrabMove(lines, move.getDouble("dx"), move.getDouble("dy"), SharedSavedVariants.metadata(move))
        return GrabScene(facts, answer.getString("ddl"), SharedSavedVariants.rawObjectValue(raw, "score"), moves + made)
    }

    companion object {
        /** The metadata of the lineage edge that [moves] make. */
        fun derivationMetadata(moves: List<GrabMove>): Map<String, Any?> = mapOf("moves" to moves.map { it.record })
    }
}

private fun grabUnit(value: JSONObject): GrabUnit? {
    val alone = value.optJSONObject("alone")?.let(::grabPiece) ?: return null
    val together = value.optJSONObject("together")?.let(::grabPiece) ?: return null
    return GrabUnit(value.getInt("id"), if (value.isNull("title")) null else value.getString("title"),
        value.getString("text"), alone, together)
}

private fun grabPiece(value: JSONObject): GrabPiece {
    val box = value.getJSONArray("box")
    fun room(key: String) = value.getJSONArray(key).let { it.getDouble(0)..it.getDouble(1) }
    fun JSONArray.ints() = (0 until length()).map(::getInt)
    return GrabPiece(value.getJSONArray("lines").ints(), value.getJSONArray("instructions").ints(),
        GrabBox(box.getDouble(0), box.getDouble(1), box.getDouble(2), box.getDouble(3)), room("dx"), room("dy"))
}

/** [json] with the value of [key] replaced by [value], and every other value as it is written. */
internal fun replacingRawValue(json: String, key: String, value: String): String =
    JSONObject(json).keys().asSequence().joinToString(",", "{", "}") { name ->
        JSONObject.quote(name) + ":" + if (name == key) value else SharedSavedVariants.rawObjectValue(json, name)
    }
