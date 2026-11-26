package app.inku.mobile.data.workpack

import app.inku.mobile.pipeline.NativePipelineBridge
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.File
import java.io.RandomAccessFile
import app.inku.mobile.data.db.InkuDatabase
import org.json.JSONArray
import org.json.JSONObject

internal class WorkPack(
    val counts: JSONObject,
    val entries: JSONArray,
    private val stagedFile: File,
    private val rows: Map<Pair<String, String>, Pair<Long, Int>>,
) : AutoCloseable {
    fun row(kind: String, key: String): JSONObject {
        val (offset, length) = rows.getValue(kind to key)
        val bytes = ByteArray(length)
        RandomAccessFile(stagedFile, "r").use { file -> file.seek(offset); file.readFully(bytes) }
        return JSONObject(bytes.decodeToString())
    }

    fun refinementCount(plan: JSONObject): Int {
        val accepted = plan.getJSONArray("refinements").strings().toSet()
        return (0 until entries.length()).count { index ->
            val entry = entries.getJSONObject(index)
            entry.getString("kind") == "refinement" && entry.getString("key") in accepted &&
                !entry.getJSONObject("identity").isNull("saijiki")
        }
    }

    override fun close() { stagedFile.delete() }

    fun plan(existingWorks: JSONArray, nodeRoots: JSONObject, parents: JSONObject): JSONObject {
        val request = JSONObject().put("action", "plan").put("counts", counts).put("records", entries)
            .put("existing", JSONObject().put("works", existingWorks).put("node_roots", nodeRoots).put("parents", parents))
        val answer = JSONObject(NativePipelineBridge.workpackPlan(request.toString().encodeToByteArray()).decodeToString())
        require(answer.getString("outcome") == "ok") { "Invalid work pack: ${answer.optString("code")}" }
        return answer
    }
}

internal object WorkPackReader {
    private const val MAX_PACK = 256L * 1024 * 1024
    private const val MAX_LINE = 64 * 1024 * 1024

    fun read(input: InputStream, cacheDir: File): WorkPack {
        val entries = JSONArray()
        val rows = mutableMapOf<Pair<String, String>, Pair<Long, Int>>()
        val stagedFile = File.createTempFile("inku-workpack-", ".tmp", cacheDir)
        try {
        RandomAccessFile(stagedFile, "rw").use { staged ->
        var counts: JSONObject? = null
        var total = 0L
        var lineNumber = 0L
        val line = ByteArrayOutputStream()
        fun accept() {
            lineNumber++
            val bytes = line.toByteArray()
            val checked = JSONObject(NativePipelineBridge.workpackReadLine(bytes, lineNumber).decodeToString())
            when (checked.getString("outcome")) {
                "header" -> counts = checked.getJSONObject("counts")
                "record" -> {
                    val kind = checked.getString("kind")
                    val key = checked.getString("key")
                    entries.put(JSONObject().put("kind", kind).put("key", key).put("identity", checked.getJSONObject("identity")))
                    rows[kind to key] = staged.filePointer to bytes.size
                    staged.write(bytes)
                }
                "unknown_kind" -> Unit
                else -> throw IllegalArgumentException("Invalid work pack line $lineNumber: ${checked.optString("code")}")
            }
            line.reset()
        }
        val buffer = ByteArray(8192)
        while (true) {
            val read = input.read(buffer)
            if (read < 0) break
            total += read
            require(total <= MAX_PACK) { "Work pack exceeds 256 MiB" }
            for (index in 0 until read) {
                if (buffer[index] == '\n'.code.toByte()) {
                    accept()
                } else {
                    require(line.size() < MAX_LINE) { "Work pack line exceeds 64 MiB" }
                    line.write(buffer[index].toInt())
                }
            }
        }
        if (line.size() > 0) accept()
        val pack = WorkPack(requireNotNull(counts) { "Work pack is missing its header" }, entries, stagedFile, rows)
        pack.plan(JSONArray(), JSONObject(), JSONObject())
        return pack
        }
        } catch (error: Throwable) {
            stagedFile.delete()
            throw error
        }
    }
}

internal object WorkPackEncoder {
    fun encode(request: JSONObject): ByteArray? {
        val answer = JSONObject(NativePipelineBridge.workpackEncodeLine(request.toString().encodeToByteArray()).decodeToString())
        if (answer.has("line")) return answer.getString("line").encodeToByteArray()
        if (answer.optString("outcome") == "omit") return null
        throw IllegalArgumentException("Invalid work pack record: ${answer.optString("code")}")
    }
}

internal suspend fun WorkPack.planFor(database: InkuDatabase): JSONObject {
    val workIds = linkedSetOf<String>()
    val nodeIds = linkedSetOf<String>()
    val childIds = linkedSetOf<String>()
    for (index in 0 until entries.length()) {
        val entry = entries.getJSONObject(index)
        val identity = entry.getJSONObject("identity")
        fun id(name: String): String? = identity.optString(name).takeIf { it.isNotBlank() && it != "null" }
        when (entry.getString("kind")) {
            "history" -> {
                workIds.add(entry.getString("key"))
                id("node_id")?.let(nodeIds::add)
            }
            "lineage_node" -> nodeIds.add(entry.getString("key"))
            "lineage_edge" -> {
                id("parent")?.let(nodeIds::add)
                id("child")?.let { nodeIds.add(it); childIds.add(it) }
            }
        }
    }
    val existingWorks = JSONArray()
    workIds.chunked(500).forEach { ids -> database.historyDao().existingIds(ids).forEach(existingWorks::put) }
    val roots = JSONObject()
    nodeIds.chunked(500).forEach { ids ->
        database.lineageDao().getNodesByIds(ids).forEach { roots.put(it.id, it.rootNodeId ?: it.id) }
    }
    val parents = JSONObject()
    childIds.chunked(500).forEach { ids ->
        database.lineageDao().getEdgesByChildIds(ids).forEach { parents.put(it.childNodeId, it.parentNodeId) }
    }
    return plan(existingWorks, roots, parents)
}
