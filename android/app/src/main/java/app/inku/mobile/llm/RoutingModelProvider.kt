package app.inku.mobile.llm

import app.inku.mobile.ui.i18n.InkuFailure
import app.inku.mobile.ui.i18n.inkuError
import app.inku.mobile.data.AndroidSecretBox
import app.inku.mobile.data.ProviderSettingsCodec
import app.inku.mobile.data.SignInServices
import app.inku.mobile.data.catalogRequest
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.data.model.CompatibilityConstants
import app.inku.mobile.data.ModelCatalogObservation
import org.json.JSONArray
import org.json.JSONObject

class RoutingModelProvider(
    private val database: InkuDatabase,
    private val localProvider: LocalLiteRtLmProvider,
    private val chatGptPlan: (() -> ChatGptPlanManager)? = null,
    private val admission: ProviderAdmission = ProviderAdmission(ProviderRateState(database)),
    private val observeAccess: suspend (ProviderSettingEntity, String, Boolean) -> Unit = { _, _, _ -> },
) : ModelProvider {
    override val providerId: String = "routing"

    private suspend fun routingContext(pinned: ChatGptSessionRef? = null, useActiveWhenUnpinned: Boolean = true): Pair<ModelRouting, List<ProviderSettingEntity>> {
        val providers = database.providerSettingDao().listAll()
        val settings = database.settingsDao()
        val available = providers.associate { row -> row.providerId to
            (settings.get("provider_model_candidates:${row.providerId}")?.valueJson?.takeUnless { it == "null" }
                ?.let(ProviderSettingsCodec::parseModelIds) ?: ProviderSettingsCodec.parseModelIds(row.publishedModelsJson)) }
        val observations = providers.associate { row -> row.providerId to
            ModelCatalogObservation.read(settings.get("model_catalog_observations:${row.providerId}")?.valueJson) } +
            ("chatgpt" to ModelCatalogObservation.read(settings.get("model_catalog_observations:chatgpt")?.valueJson))
        val rawPurposes = runCatching { JSONObject(settings.get("model_purposes")?.valueJson ?: "{}") }.getOrDefault(JSONObject())
        val purposes = rawPurposes.keys().asSequence().associateWith { providerId ->
            val entries = rawPurposes.optJSONObject(providerId) ?: JSONObject()
            entries.keys().asSequence().associateWith { id ->
                val values = entries.optJSONArray(id) ?: JSONArray()
                (0 until values.length()).map { values.getString(it) }
            }
        }
        val selection = settings.get("model_selection")?.valueJson?.let(::JSONObject) ?: JSONObject()
        val plan = chatGptPlan?.invoke()?.state?.value ?: ChatGptPlanView()
        return ModelRouting(providers, available, observations, purposes, plan, pinned ?: plan.activeSession.takeIf { useActiveWhenUnpinned }, selection) to providers
    }

    internal suspend fun inspectionTarget(providerId: String, modelId: String, kind: String): JSONObject {
        val (routing, providers) = routingContext()
        val target = routing.target("$providerId:$modelId", "model_inspection", "stage1", inspectionKind = kind)
        requireAvailable(target, modelId, providers)
        return target
    }

    internal suspend fun requireCameraTarget(modelId: String) {
        val (routing, providers) = routingContext()
        val target = routing.target(modelId, "camera", "vision")
        requireAvailable(target, modelId, providers)
    }

    internal suspend fun requireObservationTarget(modelId: String) {
        val (routing, providers) = routingContext()
        val target = routing.target(modelId, "camera_observation", "vision")
        requireAvailable(target, modelId, providers)
    }

    internal fun requireAvailable(target: JSONObject, modelId: String, providers: List<ProviderSettingEntity>) {
        val providerId = target.getString("provider")
        if (!target.getBoolean("available")) {
            val reason = target.optString("reason")
            if (reason == "api_key_missing") {
                val label = providers.firstOrNull { it.providerId == providerId }?.displayName ?: providerId
                throw InkuFailure(CREDENTIALS_UNAVAILABLE) { it.errorProviderApiKeyMissing(label) }
            }
            if (providerId == "chatgpt") throw ChatGptException(reason)
            if (reason == "model_not_offered") inkuError { it.errorModelNotAvailable(modelId) }
            if (reason == "provider_url_invalid") inkuError { it.errorBaseUrlInvalid }
            if (reason == "provider_configuration_invalid") inkuError { it.errorProviderBaseUrlMissing(providerId) }
            inkuError { it.errorProviderNotFoundForModel(modelId) }
        }
    }

    override suspend fun generate(request: ModelRequest): ModelResponse {
        val (routing, providers) = routingContext(request.chatGptSession, useActiveWhenUnpinned = false)
        val operation = request.routingOperation ?: if (request.demoInstruction) "demo" else "pipeline"
        val stage = when {
            operation in setOf("camera", "camera_observation", "vision_advice", "okugaki") -> "vision"
            request.routingEffect == "complete_visible_ddl_holes" -> "stage2"
            else -> "stage1"
        }
        val target = routing.target(request.modelId, operation, stage,
            request.routingEffect ?: request.pipelineAction, request.inspectionKind)
        requireAvailable(target, request.modelId, providers)
        val providerId = target.getString("provider")
        val model = target.getString("model")
        val qualified = request.copy(modelId = "$providerId:$model")
        if (providerId == "chatgpt") {
            return (chatGptPlan?.invoke() ?: throw ChatGptException("chatgpt_not_connected")).generate(qualified)
        }
        val provider = providers.firstOrNull { it.providerId == providerId }
            ?: inkuError { it.errorProviderNotFoundForModel(request.modelId) }
        if (provider.providerId == "local-litert-lm") {
            return localProvider.generate(qualified)
        }
        val connection = target.getJSONObject("connection")
        val resolvedProvider = provider.copy(baseUrl = connection.getString("base_url"),
            kind = connection.optString("api_profile").takeIf { it.isNotBlank() && it != "null" } ?: provider.kind)
        val remote = remoteProvider(resolvedProvider, connection.getBoolean("requires_api_key"))
        try {
            val started = System.currentTimeMillis()
            val result = run {
                val limits = connection.getJSONObject("rate_limits")
                val remaining = request.timeoutMs?.let { (it - (System.currentTimeMillis() - started)).coerceAtLeast(0) }
                if (remaining == 0L) throw ProviderRateLimitWaitException()
                admission.admit(provider.providerId, resolvedProvider.kind, limits, remaining, {
                    val left = request.timeoutMs?.let { it - (System.currentTimeMillis() - started) }
                    if (left != null && left <= 0) throw ProviderRateLimitWaitException()
                    ProviderWireTransport.estimate(resolvedProvider, qualified.copy(timeoutMs = left), limits)
                }) {
                    val left = request.timeoutMs?.let { it - (System.currentTimeMillis() - started) }
                    if (left != null && left <= 0) throw java.net.SocketTimeoutException("provider attempt deadline expired")
                    remote.generate(qualified.copy(timeoutMs = left))
                }
            }
            observeAccess(provider, request.modelId, true)
            return result
        } catch (error: ModelProviderHttpException) {
            if (error.statusCode == 402 || error.statusCode == 403) observeAccess(provider, request.modelId, false)
            throw error
        }
    }

    suspend fun fetchModels(providerId: String): List<String> {
        val rows = fetchModelRows(providerId)
        return (0 until rows.length()).map { rows.getJSONObject(it).getString("id") }
    }

    suspend fun fetchModelRows(providerId: String): JSONArray {
        val provider = database.providerSettingDao().get(providerId) ?: inkuError { it.errorServiceNotFound(providerId) }
        if (provider.kind !in setOf("openai-compatible", "openai_compatible", "anthropic", "gemini")) {
            inkuError { it.errorProviderModelsUnsupported(provider.displayName) }
        }
        val baseUrl = provider.baseUrl?.trim()?.ifBlank { null } ?: inkuError { it.errorProviderBaseUrlMissing(provider.displayName) }
        val apiKey = provider.encryptedApiKey?.let(AndroidSecretBox::decryptOrPlain)
        if (requiresApiKey(provider.providerId) && apiKey.isNullOrBlank()) {
            throw InkuFailure(CREDENTIALS_UNAVAILABLE) { it.errorProviderApiKeyMissing(provider.displayName) }
        }
        return ProviderModelListFetcher.fetchRows(provider.kind, baseUrl, apiKey)
    }

    internal companion object {
        internal fun remoteProvider(provider: ProviderSettingEntity, needsKey: Boolean = requiresApiKey(provider.providerId)): ModelProvider {
            val baseUrl = provider.baseUrl?.trim()?.ifBlank { null } ?: inkuError { it.errorProviderBaseUrlMissing(provider.displayName) }
            val apiKey = provider.encryptedApiKey?.let(AndroidSecretBox::decryptOrPlain)
            if (needsKey && apiKey.isNullOrBlank()) {
                // The server's `failure_detail`, so a screen can name the cause.
                throw InkuFailure(CREDENTIALS_UNAVAILABLE) { it.errorProviderApiKeyMissing(provider.displayName) }
            }
            // One transport per connection kind, as the server's `_request` has.
            return when (provider.kind) {
                "gemini" -> GeminiModelProvider(provider.providerId, baseUrl, apiKey)
                "anthropic" -> AnthropicModelProvider(provider.providerId, baseUrl, apiKey)
                else -> OpenAiCompatibleProvider(provider.providerId, baseUrl, apiKey)
            }
        }


    }
}
