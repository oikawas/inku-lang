package app.inku.mobile.pipeline

import app.inku.mobile.data.db.SaijikiV5
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The two core calls the phone's screens added reach the core and answer. */
class LineAnimationAndThesesJniTest {
    private fun call(native: (ByteArray) -> ByteArray, request: JSONObject): JSONObject =
        JSONObject(native(request.toString().encodeToByteArray()).decodeToString())

    @Test
    fun lineAnimationReturnsAFrameForEachInstructionAndTheEmptyPaper() {
        val config = SharedPipelineConfigBuilder(NativePipelineBridge).build(
            SharedPipelineConfigRequest("ja", "square", "default", renderSeed = 7L, plugins = PluginInstallation.bundled(false)),
        )
        val json = JSONObject(config.configJson)
        val compiler = json.getJSONObject("compiler").apply { remove("stage15_variation") }
        val maps = JSONObject().apply { config.renderColorMaps.forEach { (id, colors) -> put(id, JSONObject(colors)) } }
        val render = SavedWorkCore.call(JSONObject().put("action", "render_options").put("compiler_options", compiler).put("color_maps", maps))
        val answer = call(NativePipelineBridge::lineAnimation, JSONObject()
            .put("document", JSONObject().put("source", "赤い円を1個置く。\n青い四角を1個置く。").put("language", "ja")
                .put("macro_locks", JSONArray()).put("saijiki", SaijikiV5.EDITION))
            .put("definitions", json.getJSONArray("definitions"))
            .put("compiler", compiler)
            .put("options", render.getJSONObject("options").put("render_seed", "7").put("wild", false))
            .put("clip", render.getJSONObject("clip"))
            .put("saved_svg", "").put("show_ddl", false).put("font_family", "sans-serif"))
        assertTrue(answer.toString().take(400), answer.has("frames"))
        val frames = answer.getJSONArray("frames")
        assertEquals(listOf(0, 1, 2), (0 until frames.length()).map { frames.getJSONObject(it).getInt("instruction_count") })
        assertTrue(frames.getJSONObject(2).getString("svg").startsWith("<svg"))
    }

    @Test
    fun compositionThesesBuildsTheRequestToSend() {
        val answer = call(NativePipelineBridge::compositionTheses, JSONObject()
            .put("action", "request").put("description", "夜の海に、小さな灯りがひとつ。").put("language", "ja"))
        assertEquals(answer.toString().take(400), "ok", answer.getString("outcome"))
        assertEquals("inku.description-theses-prompt.v1", answer.getString("prompt_id"))
        assertTrue(answer.getJSONObject("request").toString().contains("夜の海に、小さな灯りがひとつ。"))
    }
}
