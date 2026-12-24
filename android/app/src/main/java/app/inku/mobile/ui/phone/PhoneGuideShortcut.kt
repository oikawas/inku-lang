package app.inku.mobile.ui.phone

import app.inku.mobile.data.catalogRequest
import app.inku.mobile.data.strings
import app.inku.mobile.llm.ChatGptModel
import app.inku.mobile.llm.ChatGptSessionRef
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.chatGptPublication
import app.inku.mobile.ui.i18n.stringsFor
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject

private const val CHATGPT = "chatgpt"
/** The model a fresh sign-in draws with (Swift `PhoneChatGPTDefault`). */
private const val PREFERRED = "gpt-6.1-terra"
private const val WAIT_MILLIS = 60_000L

/** 「このモデルで描く」 of the guide (Swift `PhoneDrawGuide.Shortcut`). */
internal sealed interface PhoneGuideShortcut {
    val name: String
    /** It can draw as it is. */
    data class Ready(val id: String, override val name: String) : PhoneGuideShortcut
    /** Signed in, and the model is not published for this purpose yet. */
    data class Publishes(val rawId: String, override val name: String) : PhoneGuideShortcut
    /** Signed in without a list of models: it is fetched first. */
    data object Fetches : PhoneGuideShortcut { override val name = "ChatGPT" }
}

/**
 * The chosen model itself when publishing is all it lacks; or else a model
 * that can draw now; or else one the sign-in can publish.
 */
internal fun phoneGuideShortcut(state: InkuUiState, guide: PhoneDrawGuide): PhoneGuideShortcut? {
    if (guide.ready) return null
    val plan = state.chatGptPlan
    val signedIn = plan.canUsePlan && plan.activeSession != null
    val models = plan.models.orEmpty()
    fun publishes(model: ChatGptModel) = PhoneGuideShortcut.Publishes(model.id, "ChatGPT / ${model.label.ifBlank { model.id }}")
        .takeIf { phonePublication(state, model.id, guide.purpose) != null }
    if (signedIn && guide.facts.chatGpt && guide.problem?.kind == PhoneDrawGuide.Kind.Model) {
        models.firstOrNull { "$CHATGPT:${it.id}" == guide.facts.modelId }?.let(::publishes)?.let { return it }
    }
    guide.shortcut?.let { return PhoneGuideShortcut.Ready(it.id, it.name) }
    if (!signedIn) return null
    if (models.isEmpty()) return PhoneGuideShortcut.Fetches
    return phonePublishable(state, guide.purpose)?.let(::publishes)
}

/** The preferred model, or else the first one the sign-in can publish for [purpose]. */
internal fun phonePublishable(state: InkuUiState, purpose: DrawDefaultPurpose): ChatGptModel? {
    val models = state.chatGptPlan.models.orEmpty()
    val rows = chatGptPublication(state).getJSONArray("models").let { all -> (0 until all.length()).map(all::getJSONObject) }
        .associateBy { it.getString("id") }
    val needed = phoneNeededPurposes(purpose)
    return (listOfNotNull(models.firstOrNull { it.id == PREFERRED }) +
        models.filter { rows[it.id]?.optJSONArray("purposes").strings().containsAll(needed) })
        .firstOrNull { phonePublication(state, it.id, purpose) != null }
}

/** The camera also writes the instructions with the model that reads the photo. */
private fun phoneNeededPurposes(purpose: DrawDefaultPurpose) = if (purpose.isImageBased) listOf("llm", "vision") else listOf("llm")

internal data class PhonePublication(val session: ChatGptSessionRef, val models: List<String>, val purposes: Map<String, List<String>>)

/**
 * What to save so that [rawId] is published for [purpose] beside the models
 * already published: the core's draft of the publishing picker, edited here.
 * Null when it cannot be published.
 */
internal fun phonePublication(state: InkuUiState, rawId: String, purpose: DrawDefaultPurpose): PhonePublication? {
    val session = state.chatGptPlan.activeSession ?: return null
    val publication = chatGptPublication(state)
    fun answer(draft: Any?, edit: JSONObject?) = catalogRequest("sign_in_publication_draft", JSONObject().put("service", CHATGPT)
        .put("publication", publication).put("draft", draft ?: JSONObject.NULL).put("edit", edit ?: JSONObject.NULL))
    fun row(answer: JSONObject) = answer.optJSONArray("rows")?.let { rows -> (0 until rows.length()).map(rows::getJSONObject) }
        ?.firstOrNull { it.getString("id") == rawId }
    var now = answer(null, null)
    val had = row(now)?.optJSONArray("purposes").strings()
    phoneNeededPurposes(purpose).filter { it !in had }.forEach {
        now = answer(now.opt("draft"), JSONObject().put("kind", "toggle_purpose").put("id", rawId).put("purpose", it))
    }
    now = answer(now.opt("draft"), JSONObject().put("kind", "toggle_model").put("id", rawId).put("selected", true))
    if (row(now)?.optBoolean("selected") != true) return null
    val save = now.getJSONObject("save")
    val purposes = save.getJSONObject("model_purposes")
    return PhonePublication(session, save.getJSONArray("published_models").strings(),
        purposes.keys().asSequence().associateWith { (purposes.get(it) as JSONArray).strings() })
}

/** The doors of the view model that 「このモデルで描く」 uses. Each only starts its work; the state tells how it ended. */
internal class PhoneGuideDoors(
    val fetch: () -> Unit,
    val publish: (PhonePublication) -> Unit,
    /** Makes the model the drawing default. */
    val choose: (String) -> Unit,
    val clearMessage: () -> Unit,
)

/** Null once the drawing default is the shortcut's model; or else why it is not. */
internal suspend fun usePhoneGuideShortcut(
    ui: StateFlow<InkuUiState>,
    purpose: DrawDefaultPurpose,
    shortcut: PhoneGuideShortcut,
    doors: PhoneGuideDoors,
    failed: String,
): String? {
    val rawId = when (shortcut) {
        is PhoneGuideShortcut.Ready -> {
            doors.choose(shortcut.id)
            return null
        }
        is PhoneGuideShortcut.Publishes -> shortcut.rawId
        PhoneGuideShortcut.Fetches -> {
            val before = ui.value.providerModelFetchStates[CHATGPT]
            doors.fetch()
            val fetched = withTimeoutOrNull(WAIT_MILLIS) {
                ui.first { state -> state.providerModelFetchStates[CHATGPT].let { it != null && it !== before && !it.loading } }
            } ?: return failed
            fetched.providerModelFetchStates[CHATGPT]?.takeIf { it.failed }?.let { return it.message }
            // The answer and the list it brought are two flows of the state.
            val listed = withTimeoutOrNull(WAIT_MILLIS) { ui.first { !it.chatGptPlan.models.isNullOrEmpty() } } ?: return failed
            phonePublishable(listed, purpose)?.id ?: return failed
        }
    }
    val id = "$CHATGPT:$rawId"
    fun usable(state: InkuUiState) = rawId in state.chatGptPlan.publishedModels &&
        phoneUsableModels(state, purpose).any { group -> group.models.any { it.id == id } }
    if (!usable(ui.value)) {
        val publication = phonePublication(ui.value, rawId, purpose) ?: return failed
        doors.clearMessage()
        withTimeoutOrNull(WAIT_MILLIS) { ui.first { it.message == null } } ?: return failed
        doors.publish(publication)
        val saved = stringsFor(ui.value.uiLanguage).modelSettingsSaved
        val ended = withTimeoutOrNull(WAIT_MILLIS) { ui.first { usable(it) || (it.message != null && it.message != saved) } } ?: return failed
        if (!usable(ended)) return ended.message ?: failed
    }
    doors.choose(id)
    return null
}
