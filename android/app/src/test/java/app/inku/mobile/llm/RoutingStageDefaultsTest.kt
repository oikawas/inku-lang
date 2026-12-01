package app.inku.mobile.llm

import app.inku.mobile.data.db.ProviderSettingEntity
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class RoutingStageDefaultsTest {
    private fun row(id: String, models: String) = ProviderSettingEntity(id, id, "openai-compatible", "https://example.test", "key", models, true, false, 0)

    @Test fun eachStageUsesItsCurrentConfiguredProviderForAmbiguousNames() {
        val providers = listOf(row("openai", "[\"shared\"]"), row("ollama", "[\"shared\"]"))
        val selection = JSONObject().put("stage1_provider", "openai").put("stage2_provider", "ollama")
        val routing = ModelRouting(providers, userSettings = selection)
        assertEquals("openai", routing.target("shared", "pipeline", "stage1", "generate_sketch").getString("provider"))
        assertEquals("ollama", routing.target("shared", "pipeline", "stage2", "complete_visible_ddl_holes").getString("provider"))
    }
}
