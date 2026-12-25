package app.inku.mobile.data.model

import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONObject

data class DerivationKindInfo(val kind: String)

/** Immutable process-local copy of the core's derivation table. */
object DerivationKindRegistry {
    private val kinds by lazy {
        val request = JSONObject().put("action", "derivation_kinds")
        val answer = JSONObject(NativePipelineBridge.compositionRules(request.toString().encodeToByteArray()).decodeToString())
        check(answer.getString("outcome") == "ok") { "derivation_kinds_failed" }
        val rows = answer.getJSONObject("result").getJSONArray("kinds")
        (0 until rows.length()).associate { i -> rows.getJSONObject(i).let { it.getString("kind") to it } }
    }
    val allKinds: List<String> get() = kinds.keys.sorted()
    val ALL_INFOS: List<DerivationKindInfo> get() = allKinds.map(::DerivationKindInfo)
    fun writable(kind: String?): Boolean = kind?.let { kinds[it]?.getBoolean("writable") } == true
    fun rereadsUnchanged(kind: String?): Boolean = kind?.let { kinds[it]?.getBoolean("rereads_unchanged") } == true
    fun copiesComposition(kind: String?): Boolean = kind?.let { kinds[it]?.getBoolean("copies_composition_record") } == true
    fun carriesLawsRecord(kind: String?): Boolean = kind?.let { kinds[it]?.getBoolean("carries_laws_record") } == true
}
