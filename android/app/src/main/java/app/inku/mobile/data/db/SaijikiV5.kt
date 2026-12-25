package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase
import app.inku.mobile.pipeline.InstructionLanguages
import app.inku.mobile.pipeline.NativePipelineBridge
import java.security.MessageDigest
import org.json.JSONArray
import org.json.JSONObject

/** The core returns UTF-8 spans in the new source, not Kotlin character indices. */
internal object SaijikiV5 {
    const val EDITION = "inku.saijiki.v5"
    const val PLACEMENT = "migration_placement"
    const val DETAIL = "saijiki_migration"

    fun record(metadata: JSONObject, answer: JSONObject): String {
        val doc = answer.getJSONObject("document")
        check(doc.getString("saijiki") == EDITION)
        val detail = answer.getJSONObject("migration")
        val kind = detail.getString("class")
        check(kind in setOf("N", "U", "R", "K", "-"))
        val targets = detail.getJSONArray("targets")
        val words = JSONArray()
        val bytes = doc.getString("source").encodeToByteArray()
        val ja = doc.getString("language") == "ja"
        for (index in 0 until targets.length()) {
            val span = targets.getJSONObject(index)
            val phrase = bytes.decodeToString(span.getInt("start_byte"), span.getInt("end_byte"), true)
            val opening = if (ja) "「" else "\""
            val closing = if (ja) "」" else "\" ("
            check(phrase.startsWith(opening) && phrase.indexOf(closing, 1) > 1)
            words.put(phrase.substring(1, phrase.indexOf(closing, 1)))
        }
        metadata.put(DETAIL, detail)
        if (words.length() > 0 || detail.optBoolean("legacy_redraw")) {
            val marker = JSONObject().put("words", words).put("consumed", false)
            if (detail.optBoolean("legacy_redraw")) marker.put("legacy_redraw", true)
            metadata.put(PLACEMENT, marker)
        }
        return kind
    }

    // Send u64 as a JSON integer, including values beyond Long.MAX_VALUE on Android.
    fun input(doc: JSONObject, definitions: String, seed: String?, canvas: String?): ByteArray {
        val number = seed?.takeIf { it.isNotBlank() }?.let { it.toULongOrNull() ?: it.toLong().toULong() } ?: 0uL
        return """{"document":$doc,"definitions":$definitions,"composition_seed":$number,"canvas_aspect_id":${JSONObject.quote(canvas?.ifBlank { null } ?: "square")}}""".encodeToByteArray()
    }
}

/** Runs inside the marker transaction. Keep compact body references intact, as v4 locks do not change. */
internal class SaijikiV5Migration(
    private val db: SupportSQLiteDatabase,
    private val migrate: (ByteArray) -> ByteArray = NativePipelineBridge::migrateSaijikiV4,
) {
    private val bodies = mutableMapOf<String, String>()
    private fun digest(bytes: ByteArray) = MessageDigest.getInstance("SHA-256").digest(bytes)
        .joinToString("") { "%02x".format(it) }

    private fun definitions(fork: JSONObject?, doc: JSONObject): String {
        if (doc.getJSONArray("macro_locks").length() == 0) return "[]"
        val entries = checkNotNull(fork).getJSONObject("config").getJSONArray("definitions")
        return (0 until entries.length()).joinToString(",", "[", "]") { index ->
            val entry = entries.getJSONObject(index)
            val key = entry.opt("body") as? String
            if (key == null) entry.toString() else bodies.getOrPut(key) {
                db.query("SELECT text FROM saved_context_bodies WHERE sha256=?", arrayOf(key)).use {
                    check(it.moveToFirst()) { "Missing saved definition" }
                    it.getString(0).also { text -> check(digest(text.encodeToByteArray()) == key) }
                }
            }
        }
    }

    fun run(): JSONObject {
        val tally = JSONObject()
        var calls = 0
        val ids = buildList {
            db.query("SELECT id FROM history_items ORDER BY rowid").use { while (it.moveToNext()) add(it.getString(0)) }
        }
        for (id in ids) {
            db.query("""SELECT h.normalized_ddl,h.instruction_lang_resolved,h.composition_seed,h.canvas_aspect,
                p.render_metadata_json,l.owner_id,l.variation_id,l.revision,l.ddl_digest,l.fork_context_bytes,l.fork_context_digest
                FROM history_items h LEFT JOIN history_payloads p ON p.id=h.id
                LEFT JOIN pipeline_history_links l ON l.history_id=h.id WHERE h.id=?""", arrayOf(id)).use { row ->
                check(row.moveToFirst())
                val source = row.getString(0).orEmpty()
                val metadata = JSONObject(row.getString(4))
                val fork = if (row.isNull(9)) null else {
                    val bytes = row.getBlob(9)
                    check(digest(bytes) == row.getString(10))
                    JSONObject(bytes.decodeToString()).also {
                        check(it.getString("ddl_digest") == row.getString(8) && digest(source.encodeToByteArray()) == row.getString(8))
                    }
                }
                val doc = fork?.getJSONObject("document") ?: JSONObject()
                    .put("source", source).put("macro_locks", JSONArray()).put("saijiki", "inku.saijiki.v4")
                    .put("language", row.getString(1)?.takeIf { it == "ja" || it == "en" } ?: InstructionLanguages.ofDdl(source, null, null, "ja"))
                check(doc.getString("source") == source)
                if (doc.getString("saijiki") == SaijikiV5.EDITION || metadata.has(SaijikiV5.DETAIL)) {
                    tally.put("current", tally.optInt("current") + 1)
                    return@use
                }
                check(doc.getString("saijiki") == "inku.saijiki.v4")
                val defs = definitions(fork, doc)
                fun convert(text: String): JSONObject {
                    val inputDoc = JSONObject(doc.toString()).put("source", text)
                    val input = SaijikiV5.input(inputDoc, defs, row.getString(2), row.getString(3))
                    val answer = JSONObject(migrate(input).decodeToString()).getJSONObject("document")
                    val moved = answer.getJSONObject("document")
                    check(moved.getString("saijiki") == SaijikiV5.EDITION)
                    check(app.inku.mobile.data.lineage.LineagePlanner.canonicalJson(moved.getJSONArray("macro_locks")) ==
                        app.inku.mobile.data.lineage.LineagePlanner.canonicalJson(doc.getJSONArray("macro_locks")))
                    calls++
                    return answer
                }
                val answer = convert(source)
                val moved = answer.getJSONObject("document")
                val text = moved.getString("source")
                val kind = SaijikiV5.record(metadata, answer)
                tally.put(kind, tally.optInt(kind) + 1)
                val image = metadata.optJSONObject("image_ddl")
                (image?.opt("before_review") as? String)?.takeIf { it.isNotBlank() }?.let {
                    image.put("before_review", convert(it).getJSONObject("document").getString("source"))
                }
                if (text != source) db.execSQL("UPDATE history_items SET normalized_ddl=? WHERE id=?", arrayOf(text, id))
                db.execSQL("UPDATE history_payloads SET render_metadata_json=? WHERE id=?", arrayOf(metadata.toString(), id))
                if (fork != null) {
                    val sha = digest(text.encodeToByteArray())
                    moveLaws(fork, source, text, sha) { convert(it).getJSONObject("document").getString("source") }
                    val bytes = fork.put("document", moved).put("ddl_digest", sha).toString().encodeToByteArray()
                    db.execSQL("UPDATE pipeline_history_links SET ddl_digest=?,fork_context_bytes=?,fork_context_digest=? WHERE owner_id=? AND history_id=?",
                        arrayOf(sha, bytes, digest(bytes), row.getString(5), id))
                    val match = " WHERE owner_id=? AND variation_id=? AND revision=? AND ddl_digest=?"
                    val args = arrayOf(row.getString(5), row.getString(6), row.getString(7), row.getString(8))
                    db.execSQL("UPDATE variation_authority SET source=?,document_json=?,ddl_digest=?" + match,
                        arrayOf(text, moved.toString(), sha, *args))
                    db.execSQL("UPDATE variation_authority_actions SET ddl_digest=?" + match, arrayOf(sha, *args))
                }
                check(!row.moveToNext())
            }
        }
        db.query("SELECT document_json FROM variation_authority WHERE NOT ($EMPTIED_DRAFT)").use {
            while (it.moveToNext()) check(JSONObject(it.getString(0)).getString("saijiki") == SaijikiV5.EDITION) {
                "Unmatched saved revision"
            }
        }
        return JSONObject().put("classes", tally).put("core_calls", calls).put("refused_records", JSONArray())
    }

    private fun moveLaws(fork: JSONObject, source: String, text: String, sha: String, convert: (String) -> String) {
        fork.optJSONObject("laws_layers")?.getJSONArray("layers")?.let { layers ->
            val before = source.lines()
            val after = text.lines()
            check(before.size == after.size)
            val lines = before.indices.groupBy({ before[it].trim() }, { after[it].trim() })
            for (i in 0 until layers.length()) {
                val sentences = layers.getJSONObject(i).getJSONArray("sentences")
                for (j in 0 until sentences.length()) {
                    lines[sentences.getString(j)]?.distinct()?.singleOrNull()?.let { sentences.put(j, it) }
                }
            }
        }
        fork.optJSONObject("laws_basis")?.let {
            if (it.optString("committed_digest") == fork.getString("ddl_digest")) it.put("committed_digest", sha)
            if (fork.optJSONObject("placement_record")?.optJSONObject("typed_laws") == null) {
                it.put("composed", convert(it.getString("composed")))
            }
        }
    }
}
