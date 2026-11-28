package app.inku.mobile.data.model

import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONObject

data class CanvasRatio(val width: Int, val height: Int) {
    val label: String get() = "$width:$height"
}

data class CanvasFitQuestion(val basis: CanvasRatio, val paperId: String)

/** The core reads the declaration in the document's resolved language. */
fun canvasFitQuestion(
    ddl: String, savedDdl: String?, drawnOn: String?, paperId: String, language: String,
    compositionRules: (ByteArray) -> ByteArray = NativePipelineBridge::compositionRules,
): CanvasFitQuestion? {
    val request = JSONObject().put("action", "declared_canvas_ratio").put("source", ddl).put("language", language)
    val answer = JSONObject(compositionRules(request.toString().encodeToByteArray()).decodeToString())
    check(answer.getString("outcome") == "ok") { "declared_canvas_ratio_failed" }
    val declared = answer.getJSONObject("result").optJSONObject("declared")?.let {
        CanvasRatio(it.getInt("width_units"), it.getInt("height_units"))
    }
    fun aspect(id: String?): CanvasRatio? = CanvasAspects.find(id)?.let { CanvasRatio(it.widthUnits, it.heightUnits) }
    val basis = declared ?: aspect(drawnOn).takeIf { savedDdl != null && ddl == savedDdl }
    val paper = aspect(paperId)
    return if (basis == null || paper == null || basis.width.toLong() * paper.height == paper.width.toLong() * basis.height) null
        else CanvasFitQuestion(basis, paperId)
}
