package app.inku.mobile.pipeline

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * 「配置を変える」 asks the core's `place` with the inputs the Swift host's
 * `compositionPlace` sends, so the `place` the edge records names its thing.
 * The work is a saved one from the device (鰊漁の船, 2026-11-28).
 */
class CompositionPlaceJniTest {
    private val ddl = "画面比1:1。\n背景を白で埋める。\n\n「水の上」\n画面の横0.5、縦0.6の位置に、幅1.0、高さ0.8の青の薄い刷きの四角を1個置く。\n\n" +
        "「鰊漁の船」\n画面の横0.208333〜0.458333、縦0.208333〜0.458333の範囲に、青と紫を交互にして、幅0.045、高さ0.018の塗りの楕円を12個散らす。"

    private val ownRecord = JSONObject()
        .put("things", JSONArray("[0, 2, 1]"))
        .put(
            "answer",
            JSONObject().put(
                "things",
                JSONArray(
                    """[{"kind":"surface","quote":"鰊漁の船","role":"focal","thing":1,"what":"鰊漁の船団"},""" +
                        """{"kind":"surface","quote":"水の上","role":"field","thing":2,"what":"水面"}]""",
                ),
            ),
        )

    private fun place(record: WorkCompositionRecord): JSONObject {
        val config = JSONObject(
            SharedPipelineConfigBuilder(NativePipelineBridge).build(
                SharedPipelineConfigRequest("ja", "square", "default", renderSeed = 7L, plugins = PluginInstallation.bundled(false)),
            ).configJson,
        )
        val request = CompositionRecords.placeRequest(config, ddl, record, "鰊漁の船", "center", JSONObject())
        val answer = JSONObject(NativePipelineBridge.chunkMoves(request.toString().encodeToByteArray()).toString(Charsets.UTF_8))
        assertEquals(answer.toString(), "ok", answer.getString("outcome"))
        return answer.getJSONObject("place")
    }

    /** The edge keeps the core's four fields of the place (composition_rules.rs), as Swift saves them. */
    @Test
    fun theRecordedPlaceHasSwiftsFourFieldsAndNamesItsThing() {
        val place = place(WorkCompositionRecord(ownRecord, null, null, null))
        val metadata = CompositionEdgeMetadata.ask(
            NativePipelineBridge::compositionRules,
            CompositionEdgeMetadata.request(
                "layout_change",
                JSONObject().put("derivation_metadata", JSONObject().put("place", place)),
                "node-parent",
                null,
                historyFound = true,
                descriptionLocked = false,
            ),
        )
        val recorded = metadata.getValue("place") as JSONObject
        assertEquals(setOf("title", "thing", "at_from", "at"), recorded.keys().asSequence().toSet())
        assertEquals("鰊漁の船", recorded.getString("title"))
        assertEquals(1, recorded.getInt("thing"))
        assertEquals("third_left", recorded.getString("at_from"))
        assertEquals("center", recorded.getString("at"))
    }

    @Test
    fun anInheritedRecordIsReadWhenTheWorkHasNoneOfItsOwn() {
        val place = place(WorkCompositionRecord(null, ownRecord, "replay", null))
        assertEquals(1, place.getInt("thing"))
    }
}
