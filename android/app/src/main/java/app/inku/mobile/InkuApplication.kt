package app.inku.mobile

import android.app.Application
import android.util.Log
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.db.RoomV10ResetCoordinator
import app.inku.mobile.data.db.SaijikiMigration
import app.inku.mobile.data.db.PluginNamesV2Migration
import app.inku.mobile.data.db.SavedWorkContextMigration
import app.inku.mobile.data.db.RenderWildBackfill
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.pipeline.NativePipelineBridge
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

private const val MIGRATION_LOG_TAG = "InkuMigration"

/** The report of the Saijiki v4 migration, kept in the app's files for the count. */
internal const val MIGRATION_REPORT = "saijiki-v4-migration.json"

class InkuApplication : Application() {
    val applicationScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    internal val activityForeground = kotlinx.coroutines.flow.MutableStateFlow(false)
    internal val pendingWorkPackUri = kotlinx.coroutines.flow.MutableStateFlow<android.net.Uri?>(null)
    val chatGptPlan by lazy {
        app.inku.mobile.llm.ChatGptPlanManager(app.inku.mobile.llm.AndroidChatGptCredentialStore(this), applicationScope,
            foreground = activityForeground,
            modelPolicy = {
                kotlinx.coroutines.runBlocking(Dispatchers.IO) {
                    val settings = database.settingsDao()
                    val purposes = runCatching { org.json.JSONObject(settings.get("model_purposes")?.valueJson ?: "{}")
                        .optJSONObject("chatgpt") ?: org.json.JSONObject() }.getOrDefault(org.json.JSONObject())
                    val records = app.inku.mobile.data.ModelCatalogObservation.read(settings.get("model_catalog_observations:chatgpt")?.valueJson).records
                    app.inku.mobile.llm.ChatGptModelPolicy.of(purposes, records)
                }
            }).also { manager ->
                // One registration per device: once at start-up, the others and any unfinished one go.
                applicationScope.launch {
                    try { manager.tidy() }
                    catch (cancelled: kotlinx.coroutines.CancellationException) { throw cancelled }
                    catch (error: Exception) { android.util.Log.w("InkuProvider", "chatgpt_tidy_failed ${error.javaClass.simpleName}") }
                }
            }
    }
    private val databaseLock = Any()

    @Volatile
    private var databaseInstance: InkuDatabase? = null

    /** Whether the database is open; cheap, for the activity to skip the startup gate. */
    val databaseOpen: Boolean
        get() = databaseInstance != null

    /** Throws if startup was refused; [MainActivity] shows the refusal before any screen reads this. */
    val database: InkuDatabase
        get() {
            val result = prepareDatabase()
            check(result is RoomV10ResetCoordinator.Result.Ready) {
                "Database startup refused: ${(result as RoomV10ResetCoordinator.Result.Refused).reason}"
            }
            return checkNotNull(databaseInstance)
        }

    override fun onCreate() {
        super.onCreate()
        CanvasAspects.installRegistry(NativePipelineBridge.canvasRegistry())
    }

    /** Opens the database once per process. A refusal is not kept, so a retry checks again. */
    fun prepareDatabase(): RoomV10ResetCoordinator.Result = synchronized(databaseLock) {
        databaseInstance?.let {
            return@synchronized RoomV10ResetCoordinator.Result.Ready(resetPerformed = false)
        }

        when (val result = RoomV10ResetCoordinator.prepare(this)) {
            is RoomV10ResetCoordinator.Result.Ready -> {
                var database: InkuDatabase? = null
                try {
                    database = InkuDatabase.openPrepared(this)
                    migrateSavedRecords(database.openHelper.writableDatabase)
                    val wildReport = runCatching { RenderWildBackfill().runOnce(database.openHelper.writableDatabase) }
                        .onFailure { Log.e(MIGRATION_LOG_TAG, "Render wild backfill failed; nothing was written", it) }
                        .getOrNull()
                    if (wildReport != null) {
                        runCatching { filesDir.resolve("render-wild-column-backfill-v1.json").writeText(wildReport.toString(1)) }
                        Log.i(MIGRATION_LOG_TAG, "Render wild backfill: ${wildReport.getInt("updated")} updated")
                    }
                    databaseInstance = database
                    result
                } catch (_: RuntimeException) {
                    database?.close()
                    RoomV10ResetCoordinator.Result.Refused(
                        RoomV10ResetCoordinator.RefusalReason.DatabaseOpenFailed,
                    )
                }
            }
            is RoomV10ResetCoordinator.Result.Refused -> result
        }
    }

    /**
     * Moves the saved records to Saijiki v4 once, before any screen reads a work.
     * A failure writes nothing and is logged; the app opens, an unmoved work is
     * refused with `saijiki_migration_required`, and the next start tries again.
     */
    private fun migrateSavedRecords(db: androidx.sqlite.db.SupportSQLiteDatabase) {
        val report = runCatching {
            SaijikiMigration(NativePipelineBridge::migrateSaijikiV1, NativePipelineBridge::migrateSaijikiV2, discardExecutions = true, migrateV3 = NativePipelineBridge::migrateSaijikiV3).runOnce(db)
        }.getOrElse { error ->
            Log.e(MIGRATION_LOG_TAG, "Saijiki v4 migration failed; nothing was written", error)
            return
        }
        if (report != null) {
            runCatching { filesDir.resolve(MIGRATION_REPORT).writeText(report.toString(1)) }
            Log.i(MIGRATION_LOG_TAG, "Saijiki v4 migration written: ${report.optLong("total_ms")} ms, " +
                "${report.optInt("statements")} statements, ${report.optJSONArray("refused_records")?.length() ?: 0} refused records")
        }
        val pluginReport = runCatching { PluginNamesV2Migration(NativePipelineBridge::migratePluginNames).runOnce(db) }
            .getOrElse { error ->
                Log.e(MIGRATION_LOG_TAG, "Plugin names v2 migration failed; nothing was written", error)
                return
            }
        if (pluginReport != null) {
            runCatching { filesDir.resolve("plugin-names-v2-migration.json").writeText(pluginReport.toString(1)) }
            Log.i(MIGRATION_LOG_TAG, "Plugin names v2 migration: ${pluginReport.optInt("history_changed")} histories, " +
                "${pluginReport.optInt("variation_changed")} variations, ${pluginReport.optJSONArray("refused_records")?.length() ?: 0} refused or partial")
        }
        val savedReport = runCatching { SavedWorkContextMigration().runOnce(db) }.getOrElse { error ->
            Log.e(MIGRATION_LOG_TAG, "Saved work context migration failed; nothing was written", error)
            return
        }
        if (savedReport != null) {
            runCatching { filesDir.resolve("saved-work-context-v1-migration.json").writeText(savedReport.toString(1)) }
            Log.i(MIGRATION_LOG_TAG, "Saved work context migration: ${savedReport.optInt("updated")} updated, " +
                "${savedReport.optInt("orphan_links")} orphan links, ${savedReport.optJSONArray("refused_records")?.length() ?: 0} refused")
        }
    }

    override fun onTerminate() {
        databaseInstance?.close()
        applicationScope.cancel()
        super.onTerminate()
    }
}
