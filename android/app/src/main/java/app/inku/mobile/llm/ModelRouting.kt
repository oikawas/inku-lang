package app.inku.mobile.llm

import app.inku.mobile.data.ModelCatalogObservation
import app.inku.mobile.data.ProviderSettingsCodec
import app.inku.mobile.data.catalogRequest
import app.inku.mobile.data.db.ProviderSettingEntity
import org.json.JSONArray
import org.json.JSONObject

internal object ModelRoutingDefaults {
    private val value by lazy { catalogRequest("initial_model_selection", JSONObject().put("host", "android")) }
    val stage1: String get() = value.getString("stage1_model")
    val stage2: String get() = value.getString("stage2_model")
}

/** Preserve a saved bare plan-only reference when the plan is removed as a bare owner. */
internal fun migratePlanOnlySelection(selection: JSONObject, rows: List<ProviderSettingEntity>, published: List<String>): JSONObject {
    val migrated = JSONObject(selection.toString())
    val ordinary = rows.filter { it.providerId != "chatgpt" && it.isEnabled }
    val known = JSONObject()
    val builtins = catalogRequest("providers", JSONObject().put("host", "android")).getJSONArray("providers")
    for (i in 0 until builtins.length()) known.put(builtins.getJSONObject(i).getString("id"), JSONObject())
    rows.forEach { known.put(it.providerId, JSONObject()) }
    for (stage in listOf("stage1", "stage2")) {
        val key = "${stage}_model"
        val model = migrated.optString(key)
        if (model.isEmpty() || model !in published) continue
        val split = catalogRequest("split_ref", JSONObject().put("providers", known).put("ref", model))
        if (!split.isNull("provider")) continue
        if (ordinary.any { row -> ProviderSettingsCodec.parseModelIds(row.publishedModelsJson)
                .any { it.removePrefix("${row.providerId}:") == model } }) continue
        migrated.put(key, "chatgpt:$model").put("${stage}_provider", "chatgpt")
    }
    return migrated
}

/** Non-secret facts are rebuilt for each decision; no send target is cached. */
internal class ModelRouting(
    rows: List<ProviderSettingEntity>,
    available: Map<String, List<String>> = emptyMap(),
    observations: Map<String, ModelCatalogObservation> = emptyMap(),
    purposes: Map<String, Map<String, List<String>>> = emptyMap(),
    plan: ChatGptPlanView = ChatGptPlanView(),
    pinned: ChatGptSessionRef? = plan.activeSession,
    private val userSettings: JSONObject = JSONObject(),
) {
    private val providers = JSONObject()
    private val keys = JSONObject()
    private val signIn: JSONObject

    init {
        rows.filter { it.providerId != "chatgpt" }.forEach { row ->
            val observation = observations[row.providerId] ?: ModelCatalogObservation()
            val core = ProviderSettingsCodec.toRoutingCore(row,
                available[row.providerId] ?: ProviderSettingsCodec.parseModelIds(row.publishedModelsJson),
                observation.records, observation.access, observation.seen)
            val models = core.getJSONArray("models")
            for (i in 0 until models.length()) {
                val model = models.getJSONObject(i)
                purposes[row.providerId]?.get(model.getString("id"))?.let {
                    model.put("purposes", JSONArray(it)).put("allowed_unsupported_purposes", JSONArray(it))
                }
            }
            providers.put(row.providerId, core)
            keys.put(row.providerId, !row.encryptedApiKey.isNullOrBlank())
        }
        val planPurposes = JSONObject()
        purposes["chatgpt"].orEmpty().forEach { (id, value) -> planPurposes.put(id, JSONArray(value)) }
        val profile = JSONObject().put("published_models", JSONArray(plan.publishedModels))
        plan.activeSession?.let { profile.put("id", it.profileId).put("generation", it.generation) }
        val models = JSONArray().apply { plan.models.orEmpty().forEach { put(JSONObject().put("id", it.id).put("label", it.label)) } }
        val publication = ChatGptCore.publication(profile,
            ChatGptModelPolicy.of(planPurposes, observations["chatgpt"]?.records.orEmpty()), models)
        signIn = JSONObject().put("connected", plan.canUsePlan).put("eligible", plan.canUsePlan)
            .put("owner", if (pinned != null) "android" else JSONObject.NULL)
            .put("active_owner", if (plan.activeSession != null) "android" else JSONObject.NULL)
            .put("profile_id", pinned?.profileId ?: JSONObject.NULL)
            .put("generation", pinned?.generation ?: JSONObject.NULL)
            .put("active_profile_id", plan.activeSession?.profileId ?: JSONObject.NULL)
            .put("active_generation", plan.activeSession?.generation ?: JSONObject.NULL)
            .put("models", publication.getJSONArray("models"))
    }

    private fun request(operation: String, stage: String, effect: String?, inspectionKind: String?): JSONObject =
        JSONObject().put("host", "android").put("operation", operation).put("stage", stage)
            .put("effect", effect ?: JSONObject.NULL).put("inspection_kind", inspectionKind ?: JSONObject.NULL)
            .put("providers", providers).put("keys", keys).put("sign_in", signIn)
            .put("user_settings", userSettings).put("language", "ja")

    fun target(ref: String, operation: String, stage: String, effect: String? = null, inspectionKind: String? = null): JSONObject =
        catalogRequest("send_target", request(operation, stage, effect, inspectionKind).put("ref", ref))

    fun choices(operation: String, stage: String, effect: String? = null): JSONObject =
        catalogRequest("model_choices", request(operation, stage, effect, null))
}
