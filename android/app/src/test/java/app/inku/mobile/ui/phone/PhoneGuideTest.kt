package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.llm.ChatGptModel
import app.inku.mobile.llm.ChatGptPlanView
import app.inku.mobile.llm.ChatGptSessionRef
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.ProviderModelFetchState
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneHomeStrings
import app.inku.mobile.ui.settings.DrawDefaultEntry
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.settings.DrawDefaultsState
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** 「描く準備」 and its 「このモデルで描く」 over the native core (with Swift `PhoneDrawGuideTests` and `PhoneDrawStateTests`). */
class PhoneGuideTest {
    private val terra = ChatGptModel("gpt-6.1-terra", "Terra")
    private val sol = ChatGptModel("gpt-6.1-sol", "Sol")
    private val strings = phoneHomeStrings(UiLanguage.Ja).guide

    private fun provider(id: String, key: String?, models: String = "[]") = ProviderSettingEntity(id, id, "openai", "https://api.openai.com/v1", key,
        models, isEnabled = true, isDefaultLocal = false, updatedAt = 0)

    private fun state(model: String, models: List<ChatGptModel>?, published: List<String> = emptyList(), signedIn: Boolean = true,
        openAiKey: String? = null) = InkuUiState(
        uiLanguage = UiLanguage.Ja,
        message = null,
        providerSettings = listOf(provider("openai", openAiKey, """["gpt-6.1-terra"]"""), provider("chatgpt", null)),
        drawDefaults = DrawDefaultsState(describe = DrawDefaultEntry(modelId = model), image = DrawDefaultEntry(modelId = model)),
        chatGptPlan = ChatGptPlanView(models = models, publishedModels = published,
            activeSession = ChatGptSessionRef("p", 1).takeIf { signedIn }, connection = JSONObject().put("guide", signedIn)))

    private fun shortcut(state: InkuUiState, purpose: DrawDefaultPurpose = DrawDefaultPurpose.Describe) =
        phoneGuideShortcut(state, phoneDrawGuide(state, purpose))

    @Test fun imageSelectionUsesPublishedModelsAndKeepsAnUnavailableSignInChoice() {
        val id = "openai:${terra.id}"
        val legacy = app.inku.mobile.data.ModelCatalogObservation.read(
            """{"records":{"${terra.id}":{"id":"${terra.id}","purposes":["llm"]}}}"""
        )
        assertTrue(!legacy.records.getValue(terra.id).has("purposes"))
        val ready = state(id, listOf(sol), listOf(sol.id), openAiKey = "kept").copy(
            modelCatalogObservations = mapOf("openai" to legacy)
        )
        fun selected(ui: InkuUiState) = app.inku.mobile.ui.resolvedDrawDefaultModel(ui, DrawDefaultPurpose.Image)
        fun ids(purpose: DrawDefaultPurpose) = phoneUsableModels(ready, purpose).flatMap { it.models }.map { it.id }
        assertEquals(ids(DrawDefaultPurpose.Describe), ids(DrawDefaultPurpose.Image))
        assertEquals(id, selected(ready))
        assertTrue(phoneDrawGuide(ready, DrawDefaultPurpose.Image).ready)
        val unavailable = state("chatgpt:${sol.id}", listOf(sol), openAiKey = "kept")
        assertNull(selected(unavailable))
        assertTrue(!phoneDrawGuide(unavailable, DrawDefaultPurpose.Image).ready)
        assertNull(selected(state("", null, signedIn = false)))
        assertEquals(selected(state("", null, openAiKey = "kept")), selected(state("gone:model", null, openAiKey = "kept")))
    }

    @Test
    fun theShortcutIsTheNearestWayToDraw() {
        // The key is missing: the signed-in service can publish the model instead.
        assertEquals("gpt-6.1-terra", (shortcut(state("openai:gpt-6.1-terra", listOf(sol, terra))) as PhoneGuideShortcut.Publishes).rawId)
        // The chosen model lacks only its publication, even beside one that can draw now.
        val chosen = state("chatgpt:gpt-6.1-sol", listOf(sol, terra), openAiKey = "kept")
        assertEquals(PhoneDrawGuide.Kind.Model, phoneDrawGuide(chosen, DrawDefaultPurpose.Describe).problem?.kind)
        assertEquals("gpt-6.1-sol", (shortcut(chosen) as PhoneGuideShortcut.Publishes).rawId)
        // A model that can draw now needs no publication.
        val published = state("openai:gpt-6.1-terra", listOf(sol, terra), listOf(sol.id))
        assertEquals("chatgpt:gpt-6.1-sol", (shortcut(published) as PhoneGuideShortcut.Ready).id)
        // No list came with the sign-in: it is fetched first.
        assertEquals(PhoneGuideShortcut.Fetches, shortcut(state("openai:gpt-6.1-terra", null)))
        assertNull(shortcut(state("openai:gpt-6.1-terra", listOf(terra), signedIn = false)))
        assertNull("ready", shortcut(state("openai:gpt-6.1-terra", listOf(terra), openAiKey = "kept")))
    }

    // Failure: the list loses the preferred model and nothing is offered.
    @Test
    fun withoutThePreferredModelTheFirstPublishableModelIsTaken() {
        val vision = ChatGptModel("vision-only", "V")
        fun pick(vararg models: ChatGptModel) = phonePublishable(state("openai:x", models.toList()))?.id
        assertEquals(terra.id, pick(sol, terra))
        assertEquals(vision.id, pick(vision, sol))
        assertEquals(vision.id, pick(vision))
        assertNull(pick())
    }

    @Test
    fun publishingKeepsWhatWasPublishedAndTheCameraAlsoWrites() {
        val before = state("openai:x", listOf(sol, terra), listOf(sol.id))
        val words = phonePublication(before, terra.id)!!
        assertEquals(setOf(sol.id, terra.id), words.models.toSet())
        assertEquals(ChatGptSessionRef("p", 1), words.session)
        assertNull(phonePublication(before, "gone"))
    }

    private class Host(first: InkuUiState, val refuses: String? = null, val list: List<ChatGptModel>? = null) {
        val ui = MutableStateFlow(first)
        val chosen = mutableListOf<String>()
        val doors = PhoneGuideDoors(
            fetch = {
                ui.update { state ->
                    if (list == null) state.copy(providerModelFetchStates = mapOf("chatgpt" to ProviderModelFetchState("no list", failed = true)))
                    else state.copy(providerModelFetchStates = mapOf("chatgpt" to ProviderModelFetchState("fetched")),
                        chatGptPlan = state.chatGptPlan.copy(models = list))
                }
            },
            publish = { saved ->
                ui.update { state ->
                    if (refuses != null) state.copy(message = refuses)
                    else state.copy(chatGptPlan = state.chatGptPlan.copy(publishedModels = saved.models))
                }
            },
            choose = { id ->
                chosen += id
                ui.update { it.copy(drawDefaults = it.drawDefaults.withPurpose(DrawDefaultPurpose.Describe, DrawDefaultEntry(modelId = id))) }
            },
            clearMessage = { ui.update { it.copy(message = null) } },
        )

        fun use(shortcut: PhoneGuideShortcut) = runBlocking {
            withTimeout(30_000) { usePhoneGuideShortcut(ui, DrawDefaultPurpose.Describe, shortcut, doors, "failed") }
        }
    }

    @Test
    fun theModelIsPublishedThenChosenAndThenCanDraw() {
        val host = Host(state("openai:gpt-6.1-terra", listOf(terra)).copy(message = "an old notice"))
        assertNull(host.use(shortcut(host.ui.value)!!))
        assertEquals(listOf("chatgpt:gpt-6.1-terra"), host.chosen)
        assertTrue(phoneDrawGuide(host.ui.value, DrawDefaultPurpose.Describe).ready)

        val without = Host(state("openai:gpt-6.1-terra", null), list = listOf(terra))
        assertNull(without.use(PhoneGuideShortcut.Fetches))
        assertEquals(listOf("chatgpt:gpt-6.1-terra"), without.chosen)
    }

    @Test
    fun aRefusedPublicationLeavesTheDefaultAlone() {
        val host = Host(state("openai:gpt-6.1-terra", listOf(terra)), refuses = "refused")
        assertEquals("refused", host.use(shortcut(host.ui.value)!!))
        assertTrue(host.chosen.isEmpty())
        val offline = Host(state("openai:gpt-6.1-terra", null))
        assertEquals("no list", offline.use(PhoneGuideShortcut.Fetches))
        assertTrue(offline.chosen.isEmpty())
    }

    @Test
    fun eachStepSaysWhatIsThereOrWhatIsMissing() {
        val facts = PhoneDrawGuide.Facts(modelId = "openai:x", modelName = "OpenAI / x", providerName = "OpenAI", reason = "x")
        for (purpose in listOf(DrawDefaultPurpose.Describe, DrawDefaultPurpose.Image)) for (chatGpt in listOf(true, false)) {
            val guide = PhoneDrawGuide.of(purpose, facts.copy(chatGpt = chatGpt), null)
            PhoneDrawGuide.Kind.entries.forEach {
                assertNotEquals(guide.sentence(PhoneDrawGuide.Step(it, true), strings), guide.sentence(PhoneDrawGuide.Step(it, false), strings))
            }
        }
        val missing = PhoneDrawGuide.of(DrawDefaultPurpose.Describe, facts.copy(reason = null, keyMissing = true), null)
        assertEquals("OpenAI / x の API キーがありません", missing.sentence(missing.problem!!, strings))
        assertEquals("platform.openai.com/api-keys", phoneKeyPage("openai:x"))
        assertNull(phoneKeyPage("my-service:x"))
    }
}
