package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase
import app.inku.mobile.data.DdlSource
import app.inku.mobile.data.lineage.LineagePlanner
import app.inku.mobile.pipeline.InstructionLanguages
import java.security.MessageDigest
import java.util.Base64
import java.util.IdentityHashMap
import org.json.JSONArray
import org.json.JSONObject

/**
 * The one-time move of saved Saijiki v1–v4 records to v5.
 *
 * Saijiki names its edition on every visible document; a saved
 * document without the field was written with v1, and the core refuses it, and
 * a saved Macro definition that only a migration makes valid, with
 * `saijiki_migration_required` (SPEC §3.3). The core owns the migration itself
 * (`migrate_saijiki_v1` / `migrate_saijiki_v2` / `migrate_saijiki_v3`): given one saved unit -- a document and the
 * definitions its locks name, or definitions alone -- it returns the unit in
 * the current edition.
 *
 * This follows the Server's `persistence/saijiki_v3_migration.py`
 * on the same tables, run once at startup before anything reads a work:
 *
 * - the committed document of each variation (`variation_authority`): its
 *   source, its document with the edition and the moved locks, and its digest;
 *   the acknowledgment of its current revision follows the new digest;
 * - the definitions and locks frozen with each performance
 *   (`pipeline_history_links.fork_context_bytes`), with the digests that bind
 *   them to the work's instructions;
 * - the single instructions of each saved work (`history_items.normalized_ddl`);
 *   its description, transfer origin, Score and SVG are never touched;
 * - the execution snapshots (`pipeline_candidate_executions`) are discarded
 *   when [discardExecutions] says so, not migrated.
 *
 * A refused record leaves the entire batch pending. R and K are successful
 * classifications. Everything is written in one transaction,
 * with the setting [DONE_SETTING], so a failure writes nothing and the next
 * start tries again, and a second run after success does nothing.
 */
internal class SaijikiMigration(
    private val migrate: (ByteArray) -> ByteArray,
    private val migrateV2: (ByteArray) -> ByteArray = app.inku.mobile.pipeline.NativePipelineBridge::migrateSaijikiV2,
    private val discardExecutions: Boolean,
    private val migrateV3: (ByteArray) -> ByteArray = app.inku.mobile.pipeline.NativePipelineBridge::migrateSaijikiV3,
    private val migrateV4: (ByteArray) -> ByteArray = app.inku.mobile.pipeline.NativePipelineBridge::migrateSaijikiV4,
    private val now: () -> Long = System::currentTimeMillis,
    private val elapsedMillis: () -> Long = { System.nanoTime() / 1_000_000 },
) {
    // Only unique definitions are retained. Document replies contain whole catalogs
    // and must die with their unit rather than accumulate for the whole database.
    private val definitionsByDigest = linkedMapOf<String, Any>()
    private val definitionDigests = IdentityHashMap<Any, String>()
    private val definitionAnswers = HashMap<Pair<String, String?>, JSONObject>()
    private var coreCalls = 0
    private var coreMillis = 0L
    private var coreMaxMillis = 0L
    private var definitionsEdition: String? = null

    /** Writes the migration once; null when it was already written. */
    fun runOnce(db: SupportSQLiteDatabase): JSONObject? {
        if (alreadyWritten(db)) return null
        coreCalls = 0
        coreMillis = 0
        coreMaxMillis = 0
        val started = elapsedMillis()
        db.beginTransaction()
        try {
            if (alreadyWritten(db)) return null
            val v4 = db.query("SELECT 1 FROM app_settings WHERE key='saijiki_v4_saved_records'").use { it.moveToFirst() }
            val savedContexts = db.query("SELECT 1 FROM app_settings WHERE key=?",
                arrayOf(SavedWorkContextMigration.DONE_SETTING)).use { it.moveToFirst() }
            if (v4 && savedContexts) {
                val report = SaijikiV5Migration(db, migrateV4).run()
                if (discardExecutions) db.execSQL("DELETE FROM $DISCARDED_TABLE")
                report.put("total_ms", elapsedMillis() - started)
                db.execSQL("INSERT INTO app_settings(key,value_json,updated_at) VALUES (?,?,?)",
                    arrayOf<Any>(DONE_SETTING, report.toString(), now()))
                db.setTransactionSuccessful()
                return report
            }
            val plan = plan(db)
            if (plan.report.getJSONArray("refused_records").length() != 0) return plan.report
            for ((sql, args) in plan.statements) db.execSQL(sql, args)
            if (discardExecutions) db.execSQL("DELETE FROM $DISCARDED_TABLE")
            val report = plan.report
                .put("discarded_executions", if (discardExecutions) plan.executions else 0)
                .put("statements", plan.statements.size)
                .put("core_calls", coreCalls)
                .put("core_ms", coreMillis)
                .put("core_max_ms", coreMaxMillis)
                .put("unique_definitions", definitionsByDigest.size)
                .put("definition_core_calls", definitionAnswers.size)
                .put("total_ms", elapsedMillis() - started)
            val summary = JSONObject()
                .put("refused_records", report.getJSONArray("refused_records").length())
                .put("statements", plan.statements.size)
            db.execSQL(
                "INSERT INTO app_settings(key, value_json, updated_at) VALUES (?, ?, ?)",
                arrayOf<Any>(DONE_SETTING, LineagePlanner.canonicalJson(summary), now()),
            )
            db.setTransactionSuccessful()
            return report
        } finally {
            try { db.endTransaction() } finally {
                definitionsByDigest.clear()
                definitionDigests.clear()
                definitionAnswers.clear()
            }
        }
    }

    private class Plan(
        val statements: List<Pair<String, Array<Any?>>>,
        val executions: Int,
        val report: JSONObject,
    )

    private class Link(
        val ownerId: String,
        val historyId: String,
        val contextBytes: ByteArray,
        val language: String?,
        val definitions: List<Any>,
        val catalogLocks: JSONArray,
    )

    private fun plan(db: SupportSQLiteDatabase): Plan {
        val statements = mutableListOf<Pair<String, Array<Any?>>>()
        val counts = linkedMapOf<String, LinkedHashMap<String, Int>>()
        fun count(kind: String, name: String) {
            val tally = counts.getOrPut(kind) { linkedMapOf() }
            tally[name] = (tally[name] ?: 0) + 1
        }
        val edits = linkedMapOf<String, Int>()
        val refused = JSONArray()
        val sweeps = JSONArray()
        val tools = JSONArray()
        val thinness = JSONArray()
        val approximatedRefs = JSONArray()
        val approximated = JSONArray()
        val historyEdition = db.query("SELECT key FROM app_settings WHERE key IN ('saijiki_v2_saved_records', 'saijiki_v3_saved_records', 'saijiki_v4_saved_records')").use {
            val editions = mutableSetOf<String>()
            while (it.moveToNext()) editions.add(it.getString(0))
            when {
                "saijiki_v4_saved_records" in editions -> "inku.saijiki.v4"
                "saijiki_v3_saved_records" in editions -> "inku.saijiki.v3"
                "saijiki_v2_saved_records" in editions -> "inku.saijiki.v2"
                else -> null
            }
        }
        definitionsEdition = historyEdition

        // The frozen catalogs of the performances, and the definitions each variation saved.
        val links = linkedMapOf<String, Link>()
        val localByLock = linkedMapOf<List<String>, MutableMap<String, Any>>()
        val builtinByLock = linkedMapOf<List<String>, MutableMap<String, Any>>()
        fun addBound(owner: String, variation: String, definitions: List<Any>, locks: JSONArray) {
            for (lock in documentLocks(locks).objects()) {
                val key = listOf(lock.optString("qualified_name"), lock.optString("version"), lock.optString("digest"))
                for (definition in definitions.filterIsInstance<JSONObject>()) {
                    val name = "${definition.optString("namespace")}.${definition.optString("id").ifEmpty { definition.optString("heading") }}"
                    if (name != key[0] || definition.optString("version") != key[1]) continue
                    val encoded = definitionDigest(definition)
                    localByLock.getOrPut(listOf(owner, variation) + key) { linkedMapOf() }[encoded] = definition
                    if (name.startsWith("Nature.")) builtinByLock.getOrPut(key) { linkedMapOf() }[encoded] = definition
                }
            }
        }
        db.query(
            "SELECT owner_id, history_id, variation_id, fork_context_bytes, fork_context_digest" +
                " FROM pipeline_history_links",
        ).use { cursor ->
            while (cursor.moveToNext()) {
                val ownerId = cursor.getString(0)
                val historyId = cursor.getString(1)
                val bytes = cursor.getBlob(3)
                count("history_links", "rows")
                val context = runCatching { JSONObject(bytes.toString(Charsets.UTF_8)) }.getOrNull()
                if (sha256(bytes) != cursor.getString(4) || context == null) {
                    count("history_links", "unreadable")
                    refused.put(refusal("history_links", "$ownerId/$historyId", JSONObject().put("code", "unreadable_context")))
                    continue
                }
                val definitions = definitionsOf(context.optJSONObject("config")).map(::internDefinition)
                val locks = context.optJSONObject("macro_catalog")?.optJSONArray("definition_locks") ?: JSONArray()
                links[historyId] = Link(ownerId, historyId, bytes,
                    context.optJSONObject("config")?.optString("language"), definitions, locks)
                addBound(ownerId, cursor.getString(2), definitions, locks)
            }
        }
        var executions = 0
        db.query("SELECT owner_id, variation_id, state_bytes FROM $DISCARDED_TABLE").use { cursor ->
            while (cursor.moveToNext()) {
                executions += 1
                val snapshot = runCatching {
                    val wrapper = JSONObject(cursor.getBlob(2).toString(Charsets.UTF_8))
                    wrapper.optJSONObject("snapshot") ?: JSONObject(Base64.getDecoder().decode(wrapper.getString("snapshot_base64")).toString(Charsets.UTF_8))
                }.getOrNull() ?: continue
                val definitions = definitionsOf(snapshot.optJSONObject("config")).map(::internDefinition)
                addBound(cursor.getString(0), cursor.getString(1), definitions,
                    snapshot.optJSONObject("document")?.optJSONArray("macro_locks") ?: JSONArray())
            }
        }
        counts.getOrPut("executions") { linkedMapOf() }["rows"] = executions

        // Every distinct definition once; a document's unit carries the ones its locks name.
        for (definition in definitionsByDigest.values) {
            val answer = definitionAnswer(definition)
            if (answer.has("error")) {
                count("definitions", "refused:${answer.optJSONObject("error")?.optString("code")}")
                refused.put(refusal("definitions", LineagePlanner.canonicalJson(definition), answer.getJSONObject("error"))
                    .put("source", definition).put("locks", 0))
            } else {
                count("definitions", if (answer.optBoolean("changed")) "changed" else "unchanged")
                if ((answer.optJSONArray("unadjusted_thinness")?.length() ?: 0) > 0) thinness.put(answer)
                if ((answer.optJSONArray("approximated_refs")?.length() ?: 0) > 0) approximatedRefs.put(answer)
            }
        }

        fun locked(definitions: List<Any>, locks: JSONArray): List<Any> {
            val names = locks.objects().map { Triple(it.optString("qualified_name"), it.optString("version"), it.optString("digest").removePrefix("sha256:")) }.toSet()
            return definitions.filter { definition ->
                val answer = definitionAnswer(definition)
                Triple(answer.optString("qualified_name"), answer.optString("version"), answer.optString("old_digest").removePrefix("sha256:")) in names
            }
        }

        // The migrated document, or null after listing the refusal.
        fun documentAnswer(kind: String, recordId: String, unit: String, source: String, locks: Int): JSONObject? {
            val answer = ask(unit)
            val migrated = if (answer.has("error")) answer else answer.optJSONObject("document")
            if (migrated == null || migrated.has("error") || migrated.optJSONObject("document") == null) {
                count(kind, "refused")
                refused.put(
                    refusal(kind, recordId, migrated?.optJSONObject("error") ?: JSONObject().put("code", "unknown"))
                        .put("source", source)
                        .put("locks", locks),
                )
                return null
            }
            val documentEdits = migrated.optJSONArray("edits") ?: JSONArray()
            val approximatedWords = migrated.optJSONArray("approximated_words") ?: JSONArray()
            if (approximatedWords.length() > 0) {
                approximated.put(JSONObject().put("kind", kind).put("id", recordId).put("approximated_words", approximatedWords))
            }
            val unassociatedTools = migrated.optJSONArray("unassociated_tools") ?: JSONArray()
            if (unassociatedTools.length() > 0) {
                count(kind, "with_unassociated_tools")
                tools.put(JSONObject().put("kind", kind).put("id", recordId).put("unassociated_tools", unassociatedTools))
            }
            for (edit in documentEdits.objects()) {
                val key = "${edit.opt("original")} -> ${edit.opt("replacement")}"
                edits[key] = (edits[key] ?: 0) + 1
            }
            val unassociated = migrated.optJSONArray("unassociated_sweeps") ?: JSONArray()
            if (unassociated.length() > 0) {
                count(kind, "with_unassociated_sweeps")
                sweeps.put(JSONObject().put("kind", kind).put("id", recordId).put("unassociated_sweeps", unassociated))
            }
            count(kind, if (documentEdits.length() > 0) "changed" else "unchanged")
            return migrated
        }

        // Each variation's committed document.
        db.query(
            "SELECT owner_id, variation_id, revision, document_json, ddl_digest FROM variation_authority WHERE NOT ($EMPTIED_DRAFT)",
        ).use { cursor ->
            while (cursor.moveToNext()) {
                val ownerId = cursor.getString(0)
                val variationId = cursor.getString(1)
                val revision = cursor.getString(2)
                val ddlDigest = cursor.getString(4)
                count("variation_documents", "rows")
                val document = runCatching { JSONObject(cursor.getString(3)) }.getOrNull()
                if (document == null) {
                    count("variation_documents", "unreadable")
                    refused.put(refusal("variation_documents", "$ownerId/$variationId", JSONObject().put("code", "unreadable_document")))
                    continue
                }
                if (document.optString("saijiki") == SaijikiV5.EDITION) {
                    count("variation_documents", "current")
                    continue
                }
                val edition = if (document.has("saijiki")) document.optString("saijiki") else null
                if (edition != null && edition != "inku.saijiki.v2" && edition != "inku.saijiki.v3" && edition != "inku.saijiki.v4") {
                    count("variation_documents", "refused")
                    refused.put(refusal("variation_documents", "$ownerId/$variationId", JSONObject().put("code", "other_edition"))
                        .put("source", document.optString("source")).put("locks", document.optJSONArray("macro_locks")?.length() ?: 0))
                    continue
                }
                count("variation_documents", when (edition) { null -> "v1"; "inku.saijiki.v2" -> "v2"; "inku.saijiki.v3" -> "v3"; else -> "v4" })
                val locks = documentLocks(document.optJSONArray("macro_locks"))
                val definitions = distinct(locks.objects().mapNotNull { lock ->
                    val key = listOf(lock.optString("qualified_name"), lock.optString("version"), lock.optString("digest"))
                    val local = localByLock[listOf(ownerId, variationId) + key].orEmpty()
                    val candidates = if (local.isNotEmpty()) local else builtinByLock[key].orEmpty()
                    candidates.values.singleOrNull()
                })
                val source = document.optString("source")
                val unit = db.query("""SELECT h.composition_seed,h.canvas_aspect FROM pipeline_history_links l
                    JOIN history_items h ON h.id=l.history_id WHERE l.owner_id=? AND l.variation_id=? AND l.ddl_digest=? LIMIT 1""",
                    arrayOf(ownerId, variationId, ddlDigest)).use {
                    val found = it.moveToFirst()
                    documentUnit(source, document.optString("language"), locks, definitions, edition,
                        if (found) it.getString(0) else null, if (found) it.getString(1) else null)
                }
                val migrated = documentAnswer(
                    "variation_documents", "$ownerId/$variationId", unit, source,
                    document.optJSONArray("macro_locks")?.length() ?: 0,
                ) ?: continue
                val newDocument = migrated.getJSONObject("document")
                val newSource = newDocument.getString("source")
                val newDigest = sha256(newSource.toByteArray(Charsets.UTF_8))
                statements += "UPDATE variation_authority SET source = ?, document_json = ?, ddl_digest = ?" +
                    " WHERE owner_id = ? AND variation_id = ?" to
                    arrayOf<Any?>(newSource, LineagePlanner.canonicalJson(newDocument), newDigest, ownerId, variationId)
                count("variation_documents", "written")
                if (newDigest != ddlDigest) {
                    statements += "UPDATE variation_authority_actions SET ddl_digest = ?" +
                        " WHERE owner_id = ? AND variation_id = ? AND revision = ? AND ddl_digest = ?" to
                        arrayOf<Any?>(newDigest, ownerId, variationId, revision, ddlDigest)
                }
            }
        }

        // Each work's instructions, one unit with its performance's link.
        val present = mutableSetOf<String>()
        db.query(
            """SELECT h.id,h.normalized_ddl,h.instruction_lang_resolved,h.composition_seed,h.canvas_aspect,p.render_metadata_json
                FROM history_items h JOIN history_payloads p ON p.id=h.id""",
        ).use { cursor ->
            while (cursor.moveToNext()) {
                val historyId = cursor.getString(0)
                val ddl = if (cursor.isNull(1)) null else cursor.getString(1)
                present += historyId
                count("history", "rows")
                // Replace each consumed input context with its planned output bytes;
                // do not retain all parsed catalogs alongside all SQL parameters.
                val link = links.remove(historyId)
                val language = cursor.getString(2)?.takeIf { it == "ja" || it == "en" }
                    ?: link?.language?.takeIf { it == "ja" || it == "en" }
                    ?: InstructionLanguages.ofDdl(ddl.orEmpty(), null, null, "ja")
                if (link != null) count("history", "linked")
                val locks = link?.let { documentLocks(it.catalogLocks) } ?: JSONArray()
                val definitions = link?.let { locked(it.definitions, locks) }.orEmpty()
                val migratedTexts = linkedMapOf<String, String>()
                var recovered = emptyList<JSONObject>()
                var refusedWork = false
                if (DdlSource.hasBody(ddl)) {
                    val source = checkNotNull(ddl)
                    count("history", "ddl_present")
                    val answer = documentAnswer(
                        "history", "$historyId:ddl", documentUnit(source, language, locks, definitions, historyEdition, cursor.getString(3), cursor.getString(4)),
                        source, link?.catalogLocks?.length() ?: 0,
                    )
                    if (answer == null) {
                        refusedWork = true
                    } else {
                        recovered = answer.optJSONArray("recovered_definitions")?.objects().orEmpty()
                        val metadata = JSONObject(cursor.getString(5))
                        count("classes", SaijikiV5.record(metadata, answer))
                        statements += "UPDATE history_payloads SET render_metadata_json=? WHERE id=?" to
                            arrayOf<Any?>(metadata.toString(), historyId)
                        val migratedSource = answer.getJSONObject("document").getString("source")
                        if (migratedSource != source) migratedTexts["ddl"] = migratedSource
                    }
                }
                val newDdl = migratedTexts["ddl"] ?: ddl

                val linkDefinitions = mutableListOf<Any>()
                if (link != null && !refusedWork) {
                    for (definition in link.definitions) {
                        val answer = definitionAnswer(definition)
                        if (answer.has("error")) {
                            refusedWork = true
                            count("history_links", "refused")
                            refused.put(refusal("history_links", "${link.ownerId}/$historyId", answer.getJSONObject("error")))
                            break
                        }
                        linkDefinitions += answer.get("definition")
                    }
                    for (entry in recovered) {
                        val definition = entry.get("definition")
                        val existing = link.definitions.indexOfFirst {
                            val saved = definitionAnswer(it)
                            saved.optString("qualified_name") == entry.optString("qualified_name") &&
                                saved.optString("version") == entry.optString("version")
                        }
                        if (existing >= 0) {
                            // The saved lock selected the recovered content, not the mismatched supplied copy.
                            linkDefinitions[existing] = definition
                        } else if (linkDefinitions.none { LineagePlanner.canonicalJson(it) == LineagePlanner.canonicalJson(definition) }) {
                            linkDefinitions += definition
                        }
                    }
                }
                if (refusedWork) {
                    // A work is one unit with its link: the link's digest binds it to the instructions.
                    count("history", "rows_left")
                    continue
                }
                if (migratedTexts.isNotEmpty()) {
                    statements += "UPDATE history_items SET normalized_ddl = ? WHERE id = ?" to
                        arrayOf<Any?>(newDdl, historyId)
                    count("history", "rows_written")
                }
                if (link != null) {
                    linkStatement(link, linkDefinitions, newDdl, recovered)?.let {
                        statements += it
                        count("history_links", "written")
                    }
                }
            }
        }

        // A link whose work is gone still moves its definitions and locks.
        for ((historyId, link) in links) {
            if (historyId in present) continue
            count("history_links", "without_history")
            val linkAnswers = link.definitions.map(::definitionAnswer)
            val failed = linkAnswers.firstOrNull { it.has("error") }
            if (failed != null) {
                count("history_links", "refused")
                refused.put(refusal("history_links", "${link.ownerId}/$historyId", failed.getJSONObject("error")))
                continue
            }
            linkStatement(link, linkAnswers.map { it.get("definition") }, null)?.let {
                statements += it
                count("history_links", "written")
            }
        }

        val report = JSONObject()
        for ((kind, tally) in counts) report.put(kind, JSONObject(tally as Map<*, *>))
        return Plan(
            statements = statements,
            executions = executions,
            report = report
                .put("edits", JSONObject(edits as Map<*, *>))
                .put("approximated_word_records", approximated)
                .put("refused_records", refused)
                .put("unassociated_sweep_records", sweeps)
                .put("unassociated_tool_records", tools)
                .put("unadjusted_thinness_records", thinness)
                .put("approximated_ref_records", approximatedRefs),
        )
    }

    /** Rewrite one frozen fork context: its definitions, its locks, and the work's digest. */
    private fun linkStatement(link: Link, definitions: List<Any>, ddl: String?, recovered: List<JSONObject> = emptyList()): Pair<String, Array<Any?>>? {
        val moved = (link.definitions.map(::definitionAnswer) + recovered).associate { answer ->
            Triple(answer.optString("qualified_name"), answer.optString("version"), answer.optString("old_digest").removePrefix("sha256:")) to answer.optString("digest")
        }
        val locks = JSONArray()
        for (lock in link.catalogLocks.objects()) {
            val digest = moved[Triple(lock.optString("qualified_name"), lock.optString("version"), lock.optString("digest").removePrefix("sha256:"))]
            // The catalog keeps bare hex; sha256: is the document's form.
            locks.put(
                if (digest.isNullOrEmpty()) lock else JSONObject(lock.toString()).put("digest", digest.removePrefix("sha256:")),
            )
        }
        // Changed in place: a copy through its text would respell numbers (1.0 as 1)
        // and rewrite a context that did not change. Each link is rewritten once.
        val context = JSONObject(link.contextBytes.toString(Charsets.UTF_8))
        val original = LineagePlanner.canonicalJson(context)
        val config = context.optJSONObject("config") ?: JSONObject()
        if (definitions.isNotEmpty() || config.has("definitions")) {
            config.put("definitions", JSONArray(definitions))
        }
        if (definitions.size > link.definitions.size) {
            val summaries = config.optJSONArray("macro_summaries") ?: JSONArray()
            while (summaries.length() < definitions.size) {
                val definition = definitions[summaries.length()] as? JSONObject
                summaries.put(definition?.optString("heading")?.takeIf { it.isNotEmpty() }
                    ?: definition?.optString("id").orEmpty())
            }
            config.put("macro_summaries", summaries)
        }
        context.put("config", config)
        context.put("macro_catalog", (context.optJSONObject("macro_catalog") ?: JSONObject()).put("definition_locks", locks))
        if (ddl != null) context.put("ddl_digest", sha256(ddl.toByteArray(Charsets.UTF_8)))
        val encoded = LineagePlanner.canonicalJson(context)
        if (encoded == original) return null
        val bytes = encoded.toByteArray(Charsets.UTF_8)
        return "UPDATE pipeline_history_links SET ddl_digest = ?, fork_context_bytes = ?, fork_context_digest = ?" +
            " WHERE owner_id = ? AND history_id = ?" to
            arrayOf<Any?>(context.getString("ddl_digest"), bytes, sha256(bytes), link.ownerId, link.historyId)
    }

    /** A document answer is consumed immediately, never cached with its catalog. */
    private fun ask(unit: String): JSONObject {
        val started = elapsedMillis()
        val document = JSONObject(unit).optJSONObject("document")
        val edition = if (document == null) definitionsEdition else document.optString("saijiki").ifEmpty { null }
        val call = when (edition) {
            "inku.saijiki.v4" -> migrateV4
            "inku.saijiki.v3" -> migrateV3
            "inku.saijiki.v2" -> migrateV2
            else -> migrate
        }
        val output = call(unit.toByteArray(Charsets.UTF_8))
        coreCalls += 1
        val duration = elapsedMillis() - started
        coreMillis += duration
        coreMaxMillis = maxOf(coreMaxMillis, duration)
        return runCatching { JSONObject(output.toString(Charsets.UTF_8)) }
            .getOrElse { JSONObject().put("error", JSONObject().put("code", "unreadable_answer")) }
            .let { answer ->
                // An input the core could not read at all comes back as a bare code.
                val error = answer.opt("error")
                if (error is String) answer.put("error", JSONObject().put("code", error)) else answer
            }
    }

    private fun definitionAnswer(definition: Any): JSONObject {
        return definitionAnswers.getOrPut(definitionDigest(definition) to definitionsEdition) {
            val answer = ask(LineagePlanner.canonicalJson(JSONObject().put("definitions", JSONArray().put(definition))))
            answer.optJSONArray("definitions")?.optJSONObject(0)
                ?: JSONObject().put("error", answer.optJSONObject("error") ?: JSONObject().put("code", "unknown"))
        }
    }

    private fun definitionDigest(definition: Any): String = definitionDigests.getOrPut(definition) {
        sha256(LineagePlanner.canonicalJson(definition).toByteArray(Charsets.UTF_8))
    }

    private fun internDefinition(definition: Any): Any {
        val digest = sha256(LineagePlanner.canonicalJson(definition).toByteArray(Charsets.UTF_8))
        return definitionsByDigest.getOrPut(digest) {
            definitionDigests[definition] = digest
            definition
        }
    }

    private fun distinct(definitions: List<Any>): List<Any> =
        definitions.associateBy(::definitionDigest).values.toList()

    private fun documentUnit(source: String, language: String, locks: JSONArray, definitions: List<Any>,
        edition: String?, seed: String?, canvas: String?): String {
        val doc = JSONObject().put("source", source).put("language", language).put("macro_locks", locks).put("saijiki", edition)
        return SaijikiV5.input(doc, LineagePlanner.canonicalJson(JSONArray(distinct(definitions))), seed, canvas).decodeToString()
    }

    companion object {
        /** The table whose rows the migration discards instead of moving. */
        const val DISCARDED_TABLE = "pipeline_candidate_executions"

        /** The app setting that records the migration was written; the Server's name. */
        const val DONE_SETTING = "saijiki_v5_saved_records"

        private val LOCK_FIELDS = listOf("qualified_name", "version", "digest", "aliases")

        fun alreadyWritten(db: SupportSQLiteDatabase): Boolean =
            db.query("SELECT 1 FROM app_settings WHERE key = ?", arrayOf<Any>(DONE_SETTING)).use { it.moveToFirst() }

        /**
         * The locks as a document holds them. A macro catalog freezes each lock's
         * digest as bare hex; a document's lock carries it as `sha256:<hex>`, and
         * the core reads only that form.
         */
        fun documentLocks(locks: JSONArray?): JSONArray {
            val moved = JSONArray()
            for (index in 0 until (locks?.length() ?: 0)) {
                val lock = locks!!.get(index)
                if (lock !is JSONObject) {
                    moved.put(lock)
                    continue
                }
                val entry = JSONObject()
                for (key in LOCK_FIELDS) if (lock.has(key)) entry.put(key, lock.get(key))
                val digest = entry.opt("digest")
                if (digest is String && !digest.startsWith("sha256:")) entry.put("digest", "sha256:$digest")
                moved.put(entry)
            }
            return moved
        }

        private fun definitionsOf(config: JSONObject?): List<Any> {
            val definitions = config?.optJSONArray("definitions") ?: return emptyList()
            return (0 until definitions.length()).map { definitions.get(it) }
        }

        private fun refusal(kind: String, id: String, error: JSONObject): JSONObject =
            JSONObject().put("kind", kind).put("id", id).put("error", error)

        private fun JSONArray.objects(): List<JSONObject> = (0 until length()).mapNotNull { optJSONObject(it) }

        private fun sha256(bytes: ByteArray): String =
            MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
    }
}
