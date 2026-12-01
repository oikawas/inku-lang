package app.inku.mobile.llm

import app.inku.mobile.data.ProviderSettingsCodec
import app.inku.mobile.data.catalogRequest
import app.inku.mobile.data.db.ProviderSettingEntity
import org.json.JSONObject
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.Assert.assertEquals
import org.json.JSONArray
import java.io.File
import app.inku.mobile.pipeline.NativePipelineBridge

class AndroidD1LocalProbeTest {
    @Test fun inspectionOfUnpublishedModelRemainsAvailable() {
        val provider = JSONObject().put("active", true).put("kind", "openai_compatible")
            .put("models", JSONArray().put(JSONObject().put("id", "candidate").put("purposes", JSONArray().put("llm"))))
            .put("enabled_models", JSONObject().put("candidate", false))
        val request = JSONObject().put("host", "android").put("operation", "model_inspection")
            .put("inspection_kind", "text").put("stage", "stage1").put("ref", "ollama-cloud:candidate")
            .put("providers", JSONObject().put("ollama-cloud", provider))
            .put("keys", JSONObject().put("ollama-cloud", true))
        val answer = catalogRequest("send_target", request)
        assertEquals(true, answer.getBoolean("available"))
        assertTrue(answer.isNull("reason"))
    }
    @Test fun unpublishedCandidateCanBeInspectedThroughAndroidAdapter() {
        val provider = ProviderSettingEntity("ollama-cloud", "Ollama Cloud", "openai-compatible",
            "https://ollama.com/v1", "encrypted", "[]", true, false, 0)
        val routing = ModelRouting(listOf(provider), available = mapOf("ollama-cloud" to listOf("candidate")),
            purposes = mapOf("ollama-cloud" to mapOf("candidate" to listOf("llm"))))
        val target = routing.target("ollama-cloud:candidate", "model_inspection", "stage1", inspectionKind = "text")
        assertEquals(false, target.getBoolean("offered"))
        assertEquals(true, target.getBoolean("available"))
    }

    @Test fun choicesAndSendTargetReflectUpdatedPublicationAndCredentials() {
        val row = ProviderSettingEntity("openai", "OpenAI", "openai-compatible", "https://api.openai.com/v1", "encrypted",
            "[\"test-d1\"]", true, false, 0)
        fun decision(provider: ProviderSettingEntity) = ModelRouting(listOf(provider), purposes =
            mapOf("openai" to mapOf("test-d1" to listOf("llm", "vision"))))
        val before = decision(row)
        assertTrue(before.target("openai:test-d1", "camera", "vision").getBoolean("available"))
        val choices = before.choices("camera", "vision").getJSONObject("groups")
            .getJSONObject("openai").getJSONArray("models")
        assertTrue((0 until choices.length()).map(choices::getJSONObject).any {
            it.getString("ref") == "openai:test-d1" && it.getBoolean("offered")
        })
        val withoutKey = decision(row.copy(encryptedApiKey = null)).target("openai:test-d1", "camera", "vision")
        assertEquals("api_key_missing", withoutKey.getString("reason"))
        val unpublished = decision(row.copy(publishedModelsJson = "[]")).target("openai:test-d1", "camera", "vision")
        assertEquals("model_not_offered", unpublished.getString("reason"))
    }
    @Test fun migrationQualifiesOnlyBareModelsOwnedOnlyByPlan() {
        val api = ProviderSettingEntity("openai", "OpenAI", "openai-compatible", "https://example.test", null,
            "[\"shared\"]", true, false, 0)
        val original = JSONObject().put("stage1_model", "plan-only").put("stage2_model", "shared")
        val migrated = migratePlanOnlySelection(original, listOf(api), listOf("plan-only", "shared"))
        assertEquals("chatgpt:plan-only", migrated.getString("stage1_model"))
        assertEquals("chatgpt", migrated.getString("stage1_provider"))
        assertEquals("shared", migrated.getString("stage2_model"))
        assertEquals("plan-only", original.getString("stage1_model"))
        val qualified = JSONObject().put("stage1_model", "openai:plan-only")
        assertEquals("openai:plan-only", migratePlanOnlySelection(qualified, listOf(api), listOf("openai:plan-only")).getString("stage1_model"))
    }
    @Test fun sharedRoutingCasesMatchThroughAndroidJni() {
        val fixture = JSONObject(File(requireNotNull(System.getProperty("inku.modelRoutingCases"))).readText())
        val cases = fixture.getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val request = JSONObject(fixture.getJSONObject("base").toString())
            merge(request, row.getJSONObject("request"))
            val answer = JSONObject(NativePipelineBridge.modelCatalog(request.toString().toByteArray()).decodeToString())
            checkExpected(row.getString("name"), row.getJSONObject("expected"), answer)
        }
    }

    private fun merge(base: JSONObject, patch: JSONObject) {
        patch.keys().forEach { key ->
            val value = patch.get(key)
            if (value is JSONObject && base.opt(key) is JSONObject) merge(base.getJSONObject(key), value)
            else base.put(key, value)
        }
    }

    private fun checkExpected(path: String, expected: Any, actual: Any) {
        when (expected) {
            is JSONObject -> expected.keys().forEach { key ->
                assertTrue("$path.$key missing", (actual as JSONObject).has(key))
                checkExpected("$path.$key", expected.get(key), actual.get(key))
            }
            is JSONArray -> {
                actual as JSONArray
                assertEquals(path, expected.length(), actual.length())
                for (i in 0 until expected.length()) checkExpected("$path[$i]", expected.get(i), actual.get(i))
            }
            else -> assertEquals(path, expected, actual)
        }
    }
    @Test fun defaultLocalModelIsAvailableToSendTarget() {
        val id = "local-litert-lm:gemma-4-e2b"
        val row = ProviderSettingEntity("local-litert-lm", "LiteRT-LM", "litert-lm", "local://litert-lm", null,
            "[\"$id\"]", true, true, 0)
        val providers = JSONObject().put(row.providerId, ProviderSettingsCodec.toRoutingCore(row))
        val request = JSONObject().put("host", "android").put("operation", "pipeline").put("effect", "generate_sketch")
            .put("stage", "stage1").put("ref", id).put("providers", providers).put("keys", JSONObject())
        val answer = catalogRequest("send_target", request)
        assertTrue(answer.toString(), answer.getBoolean("available"))
        val camera = catalogRequest("send_target", request.put("operation", "camera"))
        assertTrue(camera.toString(), camera.getBoolean("available"))
    }
}
