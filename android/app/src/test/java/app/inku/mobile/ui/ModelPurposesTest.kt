package app.inku.mobile.ui

import app.inku.mobile.data.ModelCatalogLabel
import app.inku.mobile.data.ModelCatalog
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ModelPurposesTest {
    private val eol = ModelCatalogLabel("eol", "提供終了", "End of life", publishable = false)
    private val old = ModelCatalogLabel("legacy", "旧世代", "Older", publishable = true)

    private fun model(id: String, record: String, vararg labels: ModelCatalogLabel) =
        ModelCatalog.EMPTY.classify(JSONObject(record).put("id", id).put("labels", org.json.JSONArray(labels.map { it.id })))

    @Test fun publishingNeedsOnlyTheOrderedListOfModels() {
        val draft = JSONObject("""{"save":{"published_models":["other","first"]}}""")
        assertEquals(listOf("other", "first"), publishedModelIds(draft))
    }

    @Test
    fun onlyALabelThatKeepsItFromPublicationMakesItUnselectable() {
        assertTrue(isModelUnselectable(model("a", """{"purposes":["vision"]}""", eol)))
        assertFalse(isModelUnselectable(model("c", """{"purposes":["vision"]}""", old)))
    }

    @Test
    fun cardsAreOrderedSelectableFirstThenByTheSharedLevelThenByName() {
        val models = listOf(
            model("retired", """{"purposes":["vision"],"recommendation_vision":5}""", eol),
            model("modest", """{"purposes":["vision"],"recommendation_vision":2}"""),
            model("legacy", """{"purposes":["vision"],"recommendation_level":4}"""),
            model("best", """{"purposes":["vision"],"recommendation_vision":5,"recommendation_llm":1}"""),
            model("alpha", """{"purposes":["vision"],"recommendation_vision":2}"""),
        )
        assertEquals(listOf("legacy", "best", "alpha", "modest", "retired"),
            sortModels(models, { it }).map { it.id })
        assertEquals("★☆☆", modelRecommendationStars(models[3]))
    }

    @Test fun choicesNeedOnlyTheSharedSelectionKeys() {
        val row = model("a", """{"recommendation_llm":5}""")
        for (key in listOf("tiers", "levels", "sort_keys")) {
            val values = row.selection.getJSONObject(key)
            values.remove("none")
            values.remove("vision")
        }
        assertEquals("★★★", modelRecommendationStars(row))
        assertEquals(5.0, modelRecommendationLevel(row), 0.0)
        assertEquals(2, sortModels(listOf(row, row), { it }).size)
    }
}
