package app.inku.mobile.data

import java.io.File
import app.inku.mobile.ui.modelRecommendationLevel
import app.inku.mobile.ui.purposeUnsupported
import app.inku.mobile.ui.isModelUnselectable
import app.inku.mobile.ui.sortModels
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ModelCatalogTest {
    private val source = JSONObject(File(System.getProperty("inku.modelCatalogSource")).readText())
    private val catalog = ModelCatalog(source)

    @Test fun sharedCasesHaveTheSameLabelsFoldAndPublishability() {
        val cases = JSONObject(File(System.getProperty("inku.modelCatalogCases")).readText()).getJSONArray("cases")
        assertEquals(12, cases.length())
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val actual = catalog.classify(case.getJSONObject("model"))
            val name = case.getString("name")
            assertEquals(name, case.getJSONArray("labels").strings(), actual.labels.map { it.id })
            assertEquals(name, if (case.isNull("fold")) null else case.getString("fold"), actual.fold)
            assertEquals(name, case.getBoolean("publishable"), actual.publishable)
        }
    }

    @Test fun sharedSelectionCasesUseTheCoreSelection() {
        val cases = JSONObject(File(System.getProperty("inku.modelCatalogCases")).readText()).getJSONArray("selection_cases")
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val model = catalog.classify(case.getJSONObject("model"))
            val purpose = case.getString("purpose")
            assertEquals(case.getString("name"), case.getBoolean("unselectable"), isModelUnselectable(model))
            assertEquals(case.getString("name"), case.getBoolean("unsupported"), purposeUnsupported(model, purpose))
            assertEquals(case.getString("name"), case.getDouble("level"), modelRecommendationLevel(model, purpose, case.getString("stage")), 0.0)
        }
    }

    @Test fun sharedTierCasesAreTheCoreTiers() {
        val cases = JSONObject(File(System.getProperty("inku.modelCatalogCases")).readText()).getJSONArray("tier_cases")
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val model = catalog.classify(JSONObject().put("id", "tier").put("label", "tier").put("recommendation_llm", case.getDouble("level")))
            val tier = case.getInt("tier")
            assertEquals("level ${case.get("level")}", if (tier == 0) "N/A" else "★".repeat(tier) + "☆".repeat(3 - tier),
                app.inku.mobile.ui.modelRecommendationStars(model, "llm"))
        }
    }

    @Test fun sharedSortCasesUseTheCoreSortKeys() {
        val cases = JSONObject(File(System.getProperty("inku.modelCatalogCases")).readText()).getJSONArray("sort_cases")
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val input = case.getJSONArray("models")
            val models = (0 until input.length()).map { catalog.classify(input.getJSONObject(it)) }
            assertEquals(case.getString("name"), case.getJSONArray("order").strings(),
                sortModels(models, "none", { it }, { it.name }).map { it.id })
        }
    }

    @Test fun canonicalDefaultsAndChatGptMeasurementsSurviveLocalObservations() {
        val before = source.toString()
        val providers = source.getJSONObject("providers")
        providers.keys().forEach { id -> assertEquals(providers.getJSONObject(id).getJSONArray("defaults").strings(), catalog.defaults(id)) }
        val chat = catalog.resolve("chatgpt", "chatgpt:gpt-6.1-sol")
        assertSame("unchanged observations use the cached core answer", chat, catalog.resolve("chatgpt", chat.id))
        // The catalog of 2026-12-05 lists this row by name only: it is unmeasured and carries no figures.
        assertEquals(listOf("unmeasured"), chat.labels.map { it.id })
        assertFalse(chat.record.has("speed_llm_seconds"))
        val retired = catalog.resolve("chatgpt", chat.id, offered = emptySet())
        assertNotSame("changed observations have their own answer", chat, retired)
        assertSame("repeated observations reuse their answer", retired, catalog.resolve("chatgpt", chat.id, offered = emptySet()))
        assertEquals("eol", retired.fold)
        assertFalse(retired.publishable)
        assertTrue(catalog.resolve("chatgpt", chat.id, offered = setOf(chat.id)).publishable)
        val id = "kimi-k2.7-code"
        // Paid plan only is a badge from the account probe: it does not fold the model or block it.
        assertNull(catalog.resolve("ollama-cloud", id).fold)
        assertTrue(catalog.resolve("ollama-cloud", id, accessible = true).publishable)
        val paid = catalog.resolve("ollama-cloud", id, accessible = false)
        assertNull(paid.fold)
        assertTrue(paid.labels.any { it.id == "subscription" })
        assertTrue(paid.publishable)
        val measured = catalog.resolve("openai", "gpt-6.2-sol")
        assertEquals(listOf("measured"), measured.labels.map { it.id })
        assertEquals(79.0, measured.record.getDouble("speed_llm_seconds"), 0.0)
        assertEquals(4, measured.record.getInt("recommendation_llm"))
        assertEquals("★★☆", app.inku.mobile.ui.modelDrawingStars(measured))
        assertEquals("N/A", app.inku.mobile.ui.modelDrawingStars(catalog.resolve("openai", "gpt-4o")))
        val staticEol = "mistralai/mistral-nemotron"
        assertNull(catalog.resolve("nvidia", staticEol).fold)
        assertEquals("eol", catalog.resolve("nvidia", staticEol, offered = emptySet()).fold)
        assertEquals(before, source.toString())
    }
}
