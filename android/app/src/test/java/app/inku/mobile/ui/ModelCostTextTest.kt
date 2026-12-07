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
    fun anAbsentCostIsNotAvailableAndZeroIsTheNumberZero() {
        val record = JSONObject("""{"cost_usd_llm":0.0123,"cost_usd_vision":0}""")
        assertEquals("USD 0.012300", modelCostText(record, "cost_usd_llm", "N/A"))
        assertEquals("USD 0.000000", modelCostText(record, "cost_usd_vision", "N/A"))
        assertEquals("N/A", modelCostText(JSONObject(), "cost_usd_llm", "N/A"))
        assertEquals("N/A", modelCostText(JSONObject("""{"cost_usd_llm":null}"""), "cost_usd_llm", "N/A"))
    }

    @Test
    fun theCoreGivesAFreeProvidersModelZeroAndLeavesOthersAbsent() {
        val vision = """{"purposes":["llm","vision"]}"""
        val free = modelCostRecord(model("free-model", vision), "nvidia")
        assertEquals("USD 0.000000", modelCostText(free, "cost_usd_llm", "N/A"))
        assertEquals("USD 0.000000", modelCostText(free, "cost_usd_vision", "N/A"))
        // A model without Vision gets no Vision cost; the row reads N/A, as Web's empty field.
        val llmOnly = modelCostRecord(model("free-llm", """{"purposes":["llm"]}"""), "ollama")
        assertEquals("USD 0.000000", modelCostText(llmOnly, "cost_usd_llm", "N/A"))
        assertEquals("N/A", modelCostText(llmOnly, "cost_usd_vision", "N/A"))
        // A paid provider's unpriced model stays N/A; a priced one keeps its cost.
        assertEquals("N/A", modelCostText(modelCostRecord(model("gemma-x", vision), "gemini"), "cost_usd_llm", "N/A"))
        val priced = modelCostRecord(model("priced", """{"purposes":["llm"],"cost_usd_llm":0.5}"""), "openai")
        assertEquals("USD 0.500000", modelCostText(priced, "cost_usd_llm", "N/A"))
        // Without a provider the record is read as it is.
        assertEquals("N/A", modelCostText(modelCostRecord(model("free-model", vision), null), "cost_usd_llm", "N/A"))
    }

    @Test
    fun theGivenZeroDoesNotReachTheRecord() {
        val source = model("free-model", """{"purposes":["llm"]}""")
        modelCostRecord(source, "nvidia")
        assertFalse(source.record.has("cost_usd_llm"))
    }
}
