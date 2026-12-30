package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.ModelOptionChoice
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.coreDrawDefaultModel
import app.inku.mobile.ui.drawDefaultModelGroups
import app.inku.mobile.ui.i18n.stringsFor
import app.inku.mobile.ui.modelLabelFor
import app.inku.mobile.ui.providerGroupLabel
import app.inku.mobile.ui.providerOfModelId
import app.inku.mobile.ui.routingForState
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import org.json.JSONObject

data class PhoneModel(
    /** The qualified reference a drawing default keeps. */
    val id: String,
    val name: String,
    /** False for an on-device model that is not downloaded yet. */
    val ready: Boolean,
)

data class PhoneModelGroup(val providerId: String, val label: String, val models: List<PhoneModel>)

/**
 * The models [purpose] can choose, by service. A service whose key or sign-in
 * is missing shows none; an on-device model stays before it is downloaded.
 */
internal fun phoneUsableModels(state: InkuUiState, purpose: DrawDefaultPurpose): List<PhoneModelGroup> {
    val downloaded = downloadedModels(state)
    return usableModelGroups(state, purpose).map { (provider, options) ->
        PhoneModelGroup(provider.providerId, providerGroupLabel(provider, state.uiLanguage),
            options.map { PhoneModel(it.qualifiedId, it.label, ready = !provider.isDefaultLocal || it.qualifiedId in downloaded) })
    }
}

/** The rows of the window that chooses a model: the same models, wherever it is opened from. */
internal fun usableModelGroups(state: InkuUiState, purpose: DrawDefaultPurpose): List<Pair<ProviderSettingEntity, List<ModelOptionChoice>>> =
    drawDefaultModelGroups(state, if (purpose.isImageBased) "vision" else "llm", stringsFor(state.uiLanguage))
        .map { (provider, options) ->
            provider to options.filter { provider.isDefaultLocal || routingTarget(state, it.qualifiedId, purpose).reason == null }
        }.filter { it.second.isNotEmpty() }

/**
 * 「描く準備」 (Swift `PhoneDrawGuide`): the model a purpose draws with, each
 * thing it needs as done or not, and the nearest model that can draw now.
 */
data class PhoneDrawGuide(
    val purpose: DrawDefaultPurpose,
    val facts: Facts,
    val steps: List<Step>,
    /** Only while the chosen model cannot draw; never the chosen model itself. */
    val shortcut: PhoneModel?,
) {
    enum class Kind(
        /** The settings page that settles it. */
        val pane: SettingsPane,
    ) {
        /** A model is chosen for this purpose. */
        Chosen(SettingsPane.DrawDefaults),
        /** The model's service is registered and on. */
        Connection(SettingsPane.Models),
        /** The service's API key is kept. */
        Key(SettingsPane.Models),
        /** ChatGPT is signed in. */
        SignIn(SettingsPane.ChatGpt),
        /** The service offers the model for this purpose. */
        Model(SettingsPane.Models),
        /** The on-device model is downloaded. */
        Download(SettingsPane.Models),
    }

    data class Step(val kind: Kind, val done: Boolean)

    data class Facts(
        val modelId: String = "",
        val modelName: String = "",
        val providerName: String = "",
        val chatGpt: Boolean = false,
        val local: Boolean = false,
        /** The core's reason the model cannot be sent to; null when it can. */
        val reason: String? = null,
        /** The service needs a key and keeps none; the core may name another reason first. */
        val keyMissing: Boolean = false,
        val downloaded: Boolean = true,
    )

    val ready: Boolean get() = steps.all(Step::done)
    /** The first step not done: the one the drawing window names. */
    val problem: Step? get() = steps.firstOrNull { !it.done }

    companion object {
        fun of(purpose: DrawDefaultPurpose, facts: Facts, shortcut: PhoneModel?): PhoneDrawGuide {
            val problem = problemOf(facts)
            val needed = when {
                facts.modelId.isBlank() -> listOf(Kind.Chosen)
                facts.local -> listOf(Kind.Chosen, Kind.Model, Kind.Download)
                facts.chatGpt -> listOf(Kind.Chosen, Kind.SignIn, Kind.Model)
                problem == Kind.Connection -> listOf(Kind.Chosen, Kind.Connection)
                else -> listOf(Kind.Chosen, Kind.Connection, Kind.Key, Kind.Model)
            }
            val at = needed.indexOf(problem)
            val steps = needed.mapIndexed { index, kind -> Step(kind, done = at < 0 || index < at) }
            return PhoneDrawGuide(purpose, facts, steps, shortcut?.takeIf { problem != null && it.id != facts.modelId })
        }

        /** The core's reasons (`model_catalog::routing`) as the step that settles them. */
        private fun problemOf(facts: Facts): Kind? = when {
            facts.modelId.isBlank() -> Kind.Chosen
            facts.reason in CONNECTION_REASONS -> Kind.Connection
            facts.keyMissing || facts.reason == "api_key_missing" -> Kind.Key
            facts.reason in SIGN_IN_REASONS -> Kind.SignIn
            facts.reason != null -> Kind.Model
            !facts.downloaded -> Kind.Download
            else -> null
        }

        private val CONNECTION_REASONS = setOf("provider_not_found", "provider_disabled", "provider_configuration_invalid",
            "provider_url_invalid", "provider_selection_required")
        private val SIGN_IN_REASONS = setOf("chatgpt_not_connected", "chatgpt_session_changed")
    }
}

internal fun phoneDrawGuide(state: InkuUiState, purpose: DrawDefaultPurpose): PhoneDrawGuide {
    // Keep the saved choice visible when no usable default resolves.
    val saved = state.drawDefaults.forPurpose(purpose).modelId
    val resolved = if (purpose.isImageBased) app.inku.mobile.ui.resolvedDrawDefaultModel(state, purpose) else null
    val modelId = resolved ?: saved.ifBlank { coreDrawDefaultModel(state, purpose).orEmpty() }
    if (modelId.isBlank()) return PhoneDrawGuide.of(purpose, PhoneDrawGuide.Facts(), firstReadyModel(state, purpose, ""))
    val providerId = providerOfModelId(modelId, state)
    val provider = state.providerSettings.firstOrNull { it.providerId == providerId }
    val local = provider?.isDefaultLocal == true
    val chatGpt = providerId == "chatgpt"
    val target = routingTarget(state, modelId, purpose)
    val facts = PhoneDrawGuide.Facts(
        modelId = modelId,
        modelName = modelLabelFor(state, modelId),
        providerName = provider?.let { providerGroupLabel(it, state.uiLanguage) } ?: providerId,
        chatGpt = chatGpt,
        local = local,
        reason = if (!chatGpt && !local && provider?.isEnabled != true) "provider_not_found" else target.reason,
        keyMissing = provider != null && target.optJSONObject("connection")?.optBoolean("requires_api_key") == true && provider.encryptedApiKey.isNullOrBlank(),
        downloaded = !local || modelId in downloadedModels(state),
    )
    return PhoneDrawGuide.of(purpose, facts, firstReadyModel(state, purpose, modelId))
}

private fun firstReadyModel(state: InkuUiState, purpose: DrawDefaultPurpose, except: String): PhoneModel? =
    phoneUsableModels(state, purpose).flatMap { it.models }.filter { it.ready && it.id != except }.let { ready ->
        val drawing = state.drawDefaults.describe.modelId.ifBlank { coreDrawDefaultModel(state, DrawDefaultPurpose.Describe).orEmpty() }
        ready.firstOrNull { purpose.isImageBased && it.id == drawing } ?: ready.firstOrNull()
    }

private fun downloadedModels(state: InkuUiState): Set<String> =
    state.modelAssets.filter { it.downloadState == "ready" }.mapTo(HashSet()) { it.modelId }

/** The core's answer for [modelId] at [purpose]'s first stage. */
private fun routingTarget(state: InkuUiState, modelId: String, purpose: DrawDefaultPurpose): JSONObject {
    val routing = routingForState(state)
    return if (purpose.isImageBased) routing.target(modelId, "camera", "vision")
        else routing.target(modelId, "pipeline", "stage1", "generate_sketch")
}

/** Why the core would not send; null when it would. */
private val JSONObject.reason: String? get() = if (isNull("reason")) null else getString("reason")
