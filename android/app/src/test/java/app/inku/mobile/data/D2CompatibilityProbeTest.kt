package app.inku.mobile.data

import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class D2CompatibilityProbeTest {
    @Test fun savedPluginContextReportsSavedLanguage() {
        fun context(language: String) = JSONObject().put("config", JSONObject().put("language", language)
            .put("definitions", JSONArray()).put("macro_summaries", JSONArray()).put("compiler", JSONObject.NULL))
            .put("document", JSONObject().put("macro_locks", JSONArray())).toString()
        fun answer(language: String) = SavedWorkCore.call(JSONObject().put("action", "work_plugin_context")
            .put("work_kind", "saved").put("language", "ja").put("disabled_packages", JSONArray().put("Nature.leaves"))
            .put("context_bytes", context(language)))
        assertEquals("en", answer("en").getString("language"))
        assertEquals("ja", answer("ja").getString("language"))
    }
}
