package app.inku.mobile.ui.settings

import app.inku.mobile.data.catalogRequest
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The drawing defaults' models come from the core's `normalize_user`, as the
 * iPhone's `DrawOptionsCore.normalized` reads them (author 2026-11-27: "core
 * の既定に揃える"). This sends the request in the shape `coreDrawDefaultModel`
 * builds and reads the answer where it reads it.
 */
class DrawDefaultsCoreTest {
    private fun providers() = JSONObject()
        .put("nvidia", JSONObject().put("models", JSONArray().put(JSONObject().put("id", "google/gemma-4-31b-it"))))
        .put("chatgpt", JSONObject().put("models", JSONArray().put(JSONObject().put("id", "gpt-6.1-terra"))))

    private fun models(settings: JSONObject, tab: String): JSONObject =
        catalogRequest("normalize_user", JSONObject()
            .put("settings", settings)
            .put("color_ids", JSONArray().put("default"))
            .put("providers", providers()))
            .getJSONObject("settings").getJSONObject("draw_defaults").getJSONObject(tab).getJSONObject("models")

    @Test
    fun theEarlierChoiceLiesOverTheReleaseForTheTextTabs() {
        val chosen = JSONObject().put("stage1_provider", "chatgpt").put("stage1_model", "gpt-6.1-terra")
        assertEquals("chatgpt:gpt-6.1-terra", models(chosen, DrawDefaultPurpose.Describe.key).getString("stage1"))
        assertEquals("chatgpt:gpt-6.1-terra", models(chosen, DrawDefaultPurpose.BatchText.key).getString("stage1"))
    }

    @Test
    fun anImageTabWithNoVisionChoiceGetsTheReleaseModel() {
        val chosen = JSONObject().put("stage1_provider", "chatgpt").put("stage1_model", "gpt-6.1-terra")
        val release = catalogRequest("release_defaults").getJSONObject("release").getJSONObject("tabs")
        for (purpose in listOf(DrawDefaultPurpose.Image, DrawDefaultPurpose.BatchImage)) {
            assertEquals(
                release.getJSONObject(purpose.key).getJSONObject("models").getString("vision"),
                models(chosen, purpose.key).getString("vision"),
            )
        }
    }
}
