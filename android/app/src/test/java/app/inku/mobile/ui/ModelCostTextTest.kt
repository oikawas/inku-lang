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
    fun aCostIsWrittenAsAppleWritesIt() {
        fun text(value: Any?) = modelCostText(JSONObject().put("cost_usd_llm", value ?: JSONObject.NULL), "cost_usd_llm", "N/A")
        assertEquals("$0", text(0))
        assertEquals("$0.0042", text(0.0042))
        assertEquals("$0.042", text(0.0418))
        assertEquals("$0.28", text(0.2783))
        assertEquals("$1.2", text(1.234))
        assertEquals("$12", text(12.3))
        assertEquals("<$0.0001", text(0.00005))
        assertEquals("N/A", text(null))
        assertEquals("N/A", text(-1.0))
        assertEquals("N/A", modelCostText(JSONObject(), "cost_usd_llm", "N/A"))
    }

    @Test
    fun twoSignificantDigitsFollowCsPercentG() {
        // Each expected value is C's printf("%.2g") of the same double.
        mapOf(0.0102 to "0.01", 0.475 to "0.47", 0.000125 to "0.00013", 0.0001 to "0.0001",
            9.96 to "10", 99.6 to "1e+02", 123.0 to "1.2e+02", 0.5224 to "0.52").forEach { (value, expected) ->
            assertEquals("$value", expected, formatTwoSignificant(value))
        }
    }

    @Test
    fun theCoreGivesAFreeProvidersModelZeroAndLeavesOthersAbsent() {
        val vision = """{"purposes":["llm","vision"]}"""
        val free = modelCostRecord(model("free-model", vision), "nvidia")
        assertEquals("$0", modelCostText(free, "cost_usd_llm", "N/A"))
        assertEquals("$0", modelCostText(free, "cost_usd_vision", "N/A"))
        // A model without Vision gets no Vision cost; the row reads N/A, as Web's empty field.
        val llmOnly = modelCostRecord(model("free-llm", """{"purposes":["llm"]}"""), "ollama")
        assertEquals("$0", modelCostText(llmOnly, "cost_usd_llm", "N/A"))
        assertEquals("N/A", modelCostText(llmOnly, "cost_usd_vision", "N/A"))
        // A paid provider's unpriced model stays N/A; a priced one keeps its cost.
        assertEquals("N/A", modelCostText(modelCostRecord(model("gemma-x", vision), "gemini"), "cost_usd_llm", "N/A"))
        val priced = modelCostRecord(model("priced", """{"purposes":["llm"],"cost_usd_llm":0.5}"""), "openai")
        assertEquals("$0.5", modelCostText(priced, "cost_usd_llm", "N/A"))
        // Without a provider the record is read as it is.
        assertEquals("N/A", modelCostText(modelCostRecord(model("free-model", vision), null), "cost_usd_llm", "N/A"))
    }

    @Test
    fun theCatalogsOwnModelsReadAsTheAuthorAsked() {
        val catalog = ModelCatalog(app.inku.mobile.data.catalogRequest("catalog").getJSONObject("catalog"))
        fun cost(provider: String, id: String) = modelCostText(modelCostRecord(catalog.resolve(provider, id), provider), "cost_usd_llm", "N/A")
        assertEquals("$0", cost("nvidia", "mistralai/mistral-nemotron"))
        assertEquals("$0.01", cost("openai", "gpt-6-luna"))
        assertEquals("N/A", cost("gemini", "gemma-4-31b-it"))
    }

    @Test
    fun theGivenZeroDoesNotReachTheRecord() {
        val source = model("free-model", """{"purposes":["llm"]}""")
        modelCostRecord(source, "nvidia")
        assertFalse(source.record.has("cost_usd_llm"))
    }
}
