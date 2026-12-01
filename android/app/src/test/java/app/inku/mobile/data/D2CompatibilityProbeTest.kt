package app.inku.mobile.data

import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class D2CompatibilityProbeTest {
    @Test fun legacyHistoryJsonRetainsItsDdl() {
        val text = JSONObject().put("schema", "inku.history_item").put("saijiki", "inku.saijiki.v4")
            .put("normalized_ddl", "赤い円。").toString()
        assertEquals("赤い円。", DdlExport.parse(text).ddl)
    }

    @Test fun legacyV2ExpandedDdlKeepsOrigin() {
        val text = JSONObject().put("schema", "inku.ddl-export.v2").put("saijiki", "inku.saijiki.v4")
            .put("expanded_ddl", "赤い円。").toString()
        val imported = DdlExport.parse(text)
        assertEquals("赤い円。", imported.ddl)
        assertEquals("legacy_expanded", imported.ddlSourceOrigin)
    }

    @Test fun exportAndImportPreserveOriginAndNullDdl() {
        val file = DdlExport.build("赤い円。", "ja", null, null, JSONObject(), "legacy_expanded")
        assertEquals("legacy_expanded", file.getString("ddl_source_origin"))
        assertEquals("legacy_expanded", DdlExport.parse(file.toString()).ddlSourceOrigin)
        val empty = DdlExport.build(null, "ja", null, null, JSONObject())
        assertTrue(empty.isNull("ddl"))
        assertFalse(empty.has("ddl_source_origin"))
        assertEquals(null, DdlExport.parse(empty.toString()).ddl)
    }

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
