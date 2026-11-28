package app.inku.mobile.pipeline

import app.inku.mobile.data.db.productFile
import app.inku.mobile.data.model.DerivationKindRegistry
import app.inku.mobile.llm.SharedProviderWire
import app.inku.mobile.data.lineage.DescriptionLock
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class Step5CoreFixtureTest {
    private fun rows(name: String) = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/$name.json").readText()).getJSONArray("cases")
    private fun canonical(value: Any?) = CoreIdentityJson.canonical(JSONObject().put("v", value))
    private fun at(value: JSONObject, path: String): Any? {
        var current: Any? = value
        for (part in path.split('/').drop(1)) current = (current as JSONObject).get(part.replace("~1", "/").replace("~0", "~"))
        return current
    }

    @Test fun derivationsAndLocks() {
        for (name in listOf("derivation-kinds", "description-lock")) {
            val cases = rows(name)
            for (i in 0 until cases.length()) {
                val row = cases.getJSONObject(i)
                val answer = JSONObject(NativePipelineBridge.compositionRules(row.getJSONObject("request").toString().encodeToByteArray()).decodeToString())
                assertEquals(row.getString("id"), canonical(row.getJSONObject("result")), canonical(answer.getJSONObject("result")))
            }
        }
        val nine = setOf("chunk_move", "touch_change", "laws_change", "age_change", "hacho_change", "renga_reply", "external_seed_change", "render_engine_change", "variation")
        assertEquals(nine, DerivationKindRegistry.allKinds.filterNot(DerivationKindRegistry::writable).toSet())
        assertFalse(DerivationKindRegistry.copiesComposition("layout_change"))
    }

    @Test fun lockStorePassesSharedCasesThroughCore() = runBlocking {
        val cases = rows("description-lock")
        fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }
        fun JSONObject.text(name: String): String? = if (isNull(name)) null else optString(name).takeIf { it.isNotEmpty() }
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val request = row.getJSONObject("request")
            val starts = request.getJSONArray("starts").objects()
            val nodes = request.getJSONArray("nodes").objects()
            val facts = (starts + nodes).mapNotNull { value -> value.text("history_id")?.let { it to value } }.toMap()
            val store = object : DescriptionLock.Store {
                override suspend fun nodesOfHistories(historyIds: Collection<String>) = nodes.filter { it.text("history_id") in historyIds }.map { DescriptionLock.Node(it.getString("node_id"), it.text("history_id")) }
                override suspend fun nodesByIds(nodeIds: Collection<String>) = nodes.filter { it.getString("node_id") in nodeIds }.map { DescriptionLock.Node(it.getString("node_id"), it.text("history_id")) }
                override suspend fun edgesOfChildren(childNodeIds: Collection<String>) = nodes.filter { it.getString("node_id") in childNodeIds && it.text("parent_node_id") != null && it.text("derivation_kind") != null }.map { DescriptionLock.Edge(it.getString("parent_node_id"), it.getString("node_id"), it.getString("derivation_kind")) }
                override suspend fun ddlOfHistories(historyIds: Collection<String>) = historyIds.mapNotNull { id -> facts[id]?.let { DescriptionLock.HistoryDdl(id, it.text("ddl"), it.text("ddl_source_origin"), if (it.optBoolean("image_ddl")) "{\"image_ddl\":{}}" else null) } }
                override suspend fun historyLinks(historyIds: Collection<String>) = historyIds.filter { facts[it]?.text("variation_authority") != null }.map { DescriptionLock.HistoryLink("owner", it, it) }
                override suspend fun authorities(variationIds: Collection<String>) = variationIds.map { DescriptionLock.Authority("owner", it, facts.getValue(it).getString("variation_authority")) }
            }
            val expected = row.getJSONObject("result").getJSONObject("locked")
            val ids = starts.map { it.getString("history_id") }
            val actual = DescriptionLock.lockedHistoryIds(store, ids)
            assertEquals(row.getString("id"), ids.filter { expected.opt(it) == true }.toSet(), actual)
        }
    }

    @Test fun shippingDefaults() {
        val cases = rows("shipping-defaults")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val answer = JSONObject(NativePipelineBridge.savedWork(row.getJSONObject("request").toString().encodeToByteArray()).decodeToString())
            if (row.has("outcome")) { assertEquals(row.getString("id"), row.getString("outcome"), answer.getString("outcome")); continue }
            if (row.has("result")) {
                val expected = row.getJSONObject("result")
                expected.keys().forEach { key -> assertEquals(row.getString("id") + key, canonical(expected.get(key)), canonical(answer.get(key))) }
            }
            row.optJSONObject("at")?.let { checks -> checks.keys().forEach { path -> assertEquals(row.getString("id") + path, canonical(checks.get(path)), canonical(at(answer, path))) } }
        }
        assertEquals(400, ShippingDefaults.budget().getValue("primitive_marks"))
        assertEquals(1, app.inku.mobile.render.SvgOutputLimit.storedMiB("{\"value\":0}"))
        assertEquals(32, app.inku.mobile.render.SvgOutputLimit.storedMiB("{\"value\":34603008}"))
    }

    @Test fun effects() {
        val cases = rows("effect-table")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val request = row.getJSONObject("request")
            val answer = SharedProviderWire.call(request)
            if (row.has("outcome")) { assertEquals(row.getString("outcome"), answer.getString("outcome")); continue }
            val expected = row.getJSONObject("result")
            expected.keys().forEach { key -> assertEquals(row.getString("id") + key, canonical(expected.get(key)), canonical(answer.get(key))) }
        }
        assertTrue("title" in SharedProviderWire.promptStages())
    }
}
