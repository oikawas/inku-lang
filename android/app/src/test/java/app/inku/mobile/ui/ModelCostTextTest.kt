package app.inku.mobile.ui

import app.inku.mobile.data.ModelCatalog
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

/** Model details show an absent cost as N/A and the core's 0 as 0 (the author, 2026-12-08). */
class ModelCostTextTest {
    private fun model(id: String, record: String) =
        ModelCatalog.EMPTY.classify(JSONObject(record).put("id", id).put("labels", JSONArray()))

    @Test
    fun aCostIsWrittenInDollarsDownToCents() {
        fun text(value: Any?, free: Boolean = false) = modelCostText(
            JSONObject().put("cost_usd_llm", value ?: JSONObject.NULL).apply { if (free) put("cost_free", true) },
            "cost_usd_llm", "N/A", "無償")
        assertEquals("無償", text(0.0, free = true))
        assertEquals("$0.01", text(0.0102))
        assertEquals("$1.12", text(1.1205))
        assertEquals("$0.28", text(0.2783))
        assertEquals("$12.30", text(12.3))
        // Half-up from the decimal form.
        assertEquals("$0.13", text(0.125))
        assertEquals("$0.48", text(0.475))
        // Under half a cent, and a 0 on a row the core did not mark free.
        assertEquals("$0.00", text(0.0042))
        assertEquals("$0.00", text(0))
        // A marked row's priced cost is still money.
        assertEquals("$0.01", text(0.0102, free = true))
        assertEquals("N/A", text(null))
        assertEquals("N/A", text(null, free = true))
        assertEquals("N/A", text(-1.0))
        assertEquals("N/A", modelCostText(JSONObject(), "cost_usd_llm", "N/A", "無償"))
    }

    @Test
    fun theCoreGivesAFreeProvidersModelZeroAndLeavesOthersAbsent() {
        val vision = """{"purposes":["llm","vision"]}"""
        val free = modelCostRecord(model("free-model", vision), "nvidia")
        assertEquals("Free", modelCostText(free, "cost_usd_llm", "N/A", "Free"))
        assertEquals("Free", modelCostText(free, "cost_usd_vision", "N/A", "Free"))
        // A model without Vision gets no Vision cost; the row reads N/A, as Web's empty field.
        val llmOnly = modelCostRecord(model("free-llm", """{"purposes":["llm"]}"""), "ollama")
        assertEquals("Free", modelCostText(llmOnly, "cost_usd_llm", "N/A", "Free"))
        assertEquals("N/A", modelCostText(llmOnly, "cost_usd_vision", "N/A", "Free"))
        // A paid provider's unpriced model stays N/A; a priced one keeps its cost.
        assertEquals("N/A", modelCostText(modelCostRecord(model("gemma-x", vision), "gemini"), "cost_usd_llm", "N/A", "Free"))
        val priced = modelCostRecord(model("priced", """{"purposes":["llm"],"cost_usd_llm":0.5}"""), "openai")
        assertEquals("$0.50", modelCostText(priced, "cost_usd_llm", "N/A", "Free"))
        // Without a provider the record is read as it is.
        assertEquals("N/A", modelCostText(modelCostRecord(model("free-model", vision), null), "cost_usd_llm", "N/A", "Free"))
    }

    @Test
    fun theCatalogsOwnModelsReadAsTheAuthorAsked() {
        val catalog = ModelCatalog(app.inku.mobile.data.catalogRequest("catalog").getJSONObject("catalog"))
        fun cost(provider: String, id: String) = modelCostText(modelCostRecord(catalog.resolve(provider, id), provider), "cost_usd_llm", "N/A", "Free")
        assertEquals("Free", cost("nvidia", "mistralai/mistral-nemotron"))
        assertEquals("$0.01", cost("openai", "gpt-6-luna"))
        assertEquals("$1.12", cost("anthropic", "claude-fable-5-2"))
        // Gemma on the Gemini API is marked free in the catalog; the other Gemini rows are not (the author, 2026-12-10).
        assertEquals("Free", cost("gemini", "gemma-4-31b-it"))
        assertEquals("N/A", cost("gemini", "gemini-3.8-flash"))
    }

    @Test
    fun theAuthorsSavedPurposesDecideWhichCostsTheCoreGives() {
        val catalog = ModelCatalog(app.inku.mobile.data.catalogRequest("catalog").getJSONObject("catalog"))
        val gemma = catalog.resolve("nvidia", "google/gemma-4-31b-it")
        fun cost(key: String, ticked: List<String>?) = modelCostText(modelCostRecord(gemma, "nvidia", ticked), key, "N/A", "Free")
        // Ticked for both in the picker, as the Server's stored settings carry it.
        assertEquals("Free", cost("cost_usd_llm", listOf("llm", "vision")))
        assertEquals("Free", cost("cost_usd_vision", listOf("llm", "vision")))
        // Nothing saved: the catalog row serves Vision only.
        assertEquals("N/A", cost("cost_usd_llm", null))
        assertEquals("Free", cost("cost_usd_vision", null))
        // An explicit empty selection serves nothing.
        assertEquals("N/A", cost("cost_usd_llm", emptyList()))
        assertEquals("N/A", cost("cost_usd_vision", emptyList()))
    }

    @Test
    fun theGivenZeroDoesNotReachTheRecord() {
        val source = model("free-model", """{"purposes":["llm"]}""")
        modelCostRecord(source, "nvidia")
        assertFalse(source.record.has("cost_usd_llm"))
    }
}
