package app.inku.mobile.llm

import app.inku.mobile.data.db.ProviderSettingEntity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

class RoutingModelProviderTest {
    @Test
    fun `bare plan model follows stage default and explicit plan never falls back`() {
        val local = provider("local-litert-lm", models = "[\"local-litert-lm:gemma-4-e2b\"]", isDefaultLocal = true)
        val plan = ChatGptPlanView(models = listOf(ChatGptModel("plan-only", "plan-only")),
            publishedModels = listOf("plan-only"), activeSession = ChatGptSessionRef("profile", 1),
            connection = org.json.JSONObject().put("guide", true))
        val routing = ModelRouting(listOf(local), plan = plan, userSettings = org.json.JSONObject().put("stage1_provider", "local-litert-lm"))
        assertEquals("local-litert-lm", routing.target("plan-only", "pipeline", "stage1", "generate_sketch").getString("provider"))
        val planTarget = routing.target("chatgpt:plan-only", "pipeline", "stage1", "generate_sketch")
        assertEquals("chatgpt", planTarget.getString("provider"))
        assertEquals(true, planTarget.getBoolean("available"))
    }

    @Test
    fun `explicit provider and sole published owner are resolved by core`() {
        val local = provider("local-litert-lm", isDefaultLocal = true)
        val ollama = provider("ollama", models = "[\"qwen3.5:4b\"]")
        val routing = ModelRouting(listOf(local, ollama), userSettings = org.json.JSONObject().put("stage1_provider", "local-litert-lm"))
        for (ref in listOf("ollama:qwen3.5:4b", "qwen3.5:4b")) {
            val target = routing.target(ref, "pipeline", "stage1", "generate_sketch")
            assertEquals("ollama", target.getString("provider"))
            assertEquals("qwen3.5:4b", target.getString("model"))
        }
    }

    @Test
    fun `disabled provider keeps explicit identity but cannot be used`() {
        val disabled = provider("ollama", models = "[\"model\"]", isEnabled = false)
        val routing = ModelRouting(listOf(disabled))
        val target = routing.target("ollama:model", "pipeline", "stage1", "generate_sketch")
        assertEquals("ollama", target.getString("provider"))
        assertEquals(false, target.getBoolean("available"))
        assertEquals("provider_not_found", target.getString("reason"))
    }

    @Test
    fun `new settings are used for the next target`() {
        val provider = provider("openai", models = "[\"test-model\"]").copy(baseUrl = "https://api.openai.com/v1", encryptedApiKey = "encrypted")
        val first = ModelRouting(listOf(provider)).target("openai:test-model", "pipeline", "stage1", "generate_sketch")
        assertEquals(true, first.getBoolean("available"))
        val updated = ModelRouting(listOf(provider.copy(encryptedApiKey = null))).target("openai:test-model", "pipeline", "stage1", "generate_sketch")
        assertEquals("api_key_missing", updated.getString("reason"))
    }

    @Test
    fun `openai compatible requests remove only their own prefix`() {
        assertEquals(
            "qwen3.5:4b-q4_K_M",
            OpenAiCompatibleProvider.modelForRequest("ollama", "ollama:qwen3.5:4b-q4_K_M"),
        )
        assertEquals(
            "nvidia:qwen3.5:4b-q4_K_M",
            OpenAiCompatibleProvider.modelForRequest("ollama", "nvidia:qwen3.5:4b-q4_K_M"),
        )
    }

    /** Server builtins with `requires_api_key`; the cause is kept for the screen as `credentials_unavailable`. */
    @Test
    fun `every builtin that needs a key reports a missing key and local Ollama does not`() {
        for (id in listOf("openai", "anthropic", "gemini", "nvidia", "ollama-cloud")) {
            val missing = org.junit.Assert.assertThrows(id, app.inku.mobile.ui.i18n.InkuFailure::class.java) {
                RoutingModelProvider.remoteProvider(provider(id).copy(baseUrl = "https://example.invalid"))
            }
            assertEquals(id, "credentials_unavailable", missing.detail)
        }
        RoutingModelProvider.remoteProvider(provider("ollama").copy(baseUrl = "http://127.0.0.1:11434/v1"))
    }

    private fun provider(
        providerId: String,
        models: String = "[]",
        isEnabled: Boolean = true,
        isDefaultLocal: Boolean = false,
    ) = ProviderSettingEntity(
        providerId = providerId,
        displayName = providerId,
        kind = "openai-compatible",
        baseUrl = null,
        encryptedApiKey = null,
        publishedModelsJson = models,
        isEnabled = isEnabled,
        isDefaultLocal = isDefaultLocal,
        updatedAt = 0,
    )
}
