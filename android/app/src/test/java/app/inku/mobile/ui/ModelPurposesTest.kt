package app.inku.mobile.ui

import app.inku.mobile.data.CatalogModel
import app.inku.mobile.data.ModelCatalogLabel
import app.inku.mobile.data.ModelCatalog
import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A published model's purposes, selectability and order follow Web's `modelMeta`. */
class ModelPurposesTest {
    private val eol = ModelCatalogLabel("eol", "提供終了", "End of life", publishable = false)
    private val old = ModelCatalogLabel("legacy", "旧世代", "Older", publishable = true)

    private fun model(id: String, record: String, vararg labels: ModelCatalogLabel) =
        ModelCatalog.EMPTY.classify(JSONObject(record).put("id", id).put("labels", org.json.JSONArray(labels.map { it.id })))

    @Test
    fun aModelServesOnlyThePurposesItAnswered() {
        assertEquals(listOf("vision"), modelPurposes(model("a", """{"purposes":["vision"],"unsupported_purposes":["llm"]}""")))
        assertEquals(listOf("llm", "vision"), modelPurposes(model("b", """{"purposes":["llm","vision"]}""")))
        // Measured not to answer Vision: offered for it or not, it does not serve it.
        assertEquals(listOf("llm"), modelPurposes(model("c", """{"purposes":["llm","vision"],"unsupported_purposes":["vision"]}""")))
        // No purposes written reads as LLM, as on Web.
        assertEquals(listOf("llm"), modelPurposes(model("d", "{}")))
    }

    @Test
    fun onlyALabelThatKeepsItFromPublicationMakesItUnselectable() {
        assertTrue(isModelUnselectable(model("a", """{"purposes":["vision"]}""", eol)))
        // Answering neither purpose no longer does: it is not recommended (2026-10-26).
        assertFalse(isModelUnselectable(model("b", """{"purposes":[],"unsupported_purposes":["llm","vision"]}""")))
        assertFalse(isModelUnselectable(model("c", """{"purposes":["vision"]}""", old)))
        assertFalse(isModelUnselectable(model("d", """{"purposes":["vision"],"unsupported_purposes":["llm"]}""")))
    }

    @Test
    fun cardsAreOrderedSelectableFirstThenAnsweredThenByTheVisionLevelThenByName() {
        val models = listOf(
            model("retired", """{"purposes":["vision"],"recommendation_vision":5}""", eol),
            model("modest", """{"purposes":["vision"],"recommendation_vision":2}"""),
            model("legacy", """{"purposes":["vision"],"recommendation_level":4}"""),
            model("best", """{"purposes":["vision"],"recommendation_vision":5,"recommendation_llm":1}"""),
            model("alpha", """{"purposes":["vision"],"recommendation_vision":2}"""),
            // Chosen for Vision though it gave no Vision answer: after those that did.
            model("silent", """{"purposes":["llm"],"unsupported_purposes":["vision"],"recommendation_vision":5}"""),
        )
        assertEquals(listOf("best", "legacy", "alpha", "modest", "silent", "retired"),
            sortModels(models, "vision", { it }, { it.id }).map { it.id })
        assertEquals("★★★", modelRecommendationStars(models[3], "vision"))
        assertEquals("★☆☆", modelRecommendationStars(models[3], "llm"))
    }

    @Test
    fun theAuthorsTicksDecideThePurposesAndTheCatalogsLeaveOutOneTheModelDoesNotAnswer() {
        val both = model("a", """{"purposes":["llm","vision"]}""")
        assertEquals(listOf("llm", "vision"), modelPurposes(both))
        assertEquals(listOf("vision"), modelPurposes(both, listOf("vision")))
        assertEquals(emptyList<String>(), modelPurposes(both, emptyList()))
        // The catalog's never bring in a purpose measured not to answer; a tick does,
        // as Server's allowed_unsupported_purposes (2026-10-26).
        val mute = model("b", """{"purposes":["llm"],"unsupported_purposes":["vision"]}""")
        assertEquals(listOf("llm"), modelPurposes(mute))
        assertEquals(listOf("llm", "vision"), modelPurposes(mute, listOf("llm", "vision")))
        assertTrue(purposeUnsupported(mute, "vision"))
        val silent = model("s", """{"purposes":[],"unsupported_purposes":["llm","vision"]}""")
        assertEquals(emptyList<String>(), modelPurposes(silent))
        assertEquals(listOf("llm"), modelPurposes(silent, listOf("llm")))
        // A catalog row that names no purpose serves LLM, as Server normalises it.
        assertEquals(listOf("llm"), modelPurposes(model("c", """{"purposes":[]}""")))
    }

    @Test
    fun theTicksReadBackPerConnectionAndAnythingElseIsNoTick() {
        assertEquals(mapOf("openai" to mapOf("gpt-vision" to listOf("vision"), "gpt-text" to listOf("llm", "vision"))),
            parseModelPurposes("""{"openai":{"gpt-vision":["vision","other"],"gpt-text":["llm","vision"]}}"""))
        assertEquals(emptyMap<String, Map<String, List<String>>>(), parseModelPurposes("not json"))
        assertEquals(emptyMap<String, Map<String, List<String>>>(), parseModelPurposes(null))
    }

    @Test
    fun theSettingsPickerTicksPurposesAndTheListsFollowThem() {
        fun source(name: String): String {
            val relative = "app/src/main/java/app/inku/mobile/ui/$name"
            val candidates = listOf(File(relative), File(relative.removePrefix("app/")), File("android", relative))
            return (candidates.firstOrNull(File::isFile) ?: candidates.first()).readText()
        }
        val app = source("InkuApp.kt")
        val picker = app.substring(app.indexOf("private fun ProviderModelPickerDialog("), app.indexOf("private fun LocalModelManagementDialog("))
        assertTrue(picker.contains("purposes = purposes,"))
        assertTrue(picker.contains("selected = if (next.isNotEmpty()) selected + id else selected - id"))
        assertTrue(picker.contains("onSave(published, published.associateWith { purposes[it].orEmpty() })"))
        // Select-all never takes a model with no purpose (2026-10-26). Whether a ChatGPT plan's
        // red-framed purpose can be pressed is the core's `sign_in_publication_draft` (step 6).
        assertTrue(picker.contains("it.id in candidateIds && hasPurpose(it)"))
        // The drawing models that did not answer come after those that did.
        assertTrue(app.contains("}.sortedBy { it.notRecommended }"))
        assertEquals(1, Regex("saveModelPurposes\\(").findAll(app).count())
        assertTrue(app.contains("publishChatGptModels(session, models, purposes)"))
        // Since 2026-12-01 (4d9d534f8) the Vision list is the shared core's `model_choices` for the "vision" purpose,
        // read for the enabled remote services only (never the on-device ones).
        val vision = app.substring(app.indexOf("private fun visionModelChoicesFor("), app.indexOf("private fun servedPurposes("))
        assertTrue(vision.contains("routingChoices(state, \"vision_advice\", \"vision\")"))
        assertTrue(vision.contains("it.isEnabled && !it.isDefaultLocal"))
        // The drawing model chooser offers the models the shared core's `model_choices` gives for the drawing
        // stage (since 2026-12-01, 4d9d534f8), and marks those that do not serve LLM; the camera's own chooser went with the in-app camera.
        assertTrue(app.contains("routingChoices(state, \"pipeline\", \"stage1\", \"generate_sketch\")[providerId].orEmpty()"))
        assertTrue(app.contains("notRecommended = purposeUnsupported(catalogModelFor(state, providerId, id), \"llm\")"))
        assertTrue(app.contains("testTag(\"PublishedPurpose:\${provider.providerId}:\$purpose\")"))
    }
}
