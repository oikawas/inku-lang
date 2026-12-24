package app.inku.mobile

import android.app.Application
import android.database.DatabaseErrorHandler
import android.database.sqlite.SQLiteDatabase
import android.util.Log
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.db.RoomV10ResetCoordinator
import app.inku.mobile.data.db.SaijikiMigration
import app.inku.mobile.data.db.PluginNamesV2Migration
import app.inku.mobile.data.db.SavedWorkContextMigration
import app.inku.mobile.data.db.SavedContextCompactMigration
import app.inku.mobile.data.db.RenderWildBackfill
import app.inku.mobile.data.db.DrawRouteBackfill
import app.inku.mobile.data.db.replaceClosedDatabaseForRestore
import app.inku.mobile.data.db.withStagedDatabaseForRestore
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.pipeline.NativePipelineBridge
import java.io.File
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

private const val MIGRATION_LOG_TAG = "InkuMigration"

/** The report of the Saijiki v5 migration, kept in the app's files for the count. */
internal const val MIGRATION_REPORT = "saijiki-v5-migration.json"

/** The database as it was just before the last restore from a file. */
internal const val PRE_RESTORE_COPY = "inku-before-restore.sqlite"

/** The restore failed after closing Room. Existing screens still hold the old connection. */
internal class DatabaseRestoreRestartRequired(cause: Exception) : IOException(cause.message, cause)

class InkuApplication : Application() {
    val applicationScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    internal val activityForeground = kotlinx.coroutines.flow.MutableStateFlow(false)
    internal val pendingWorkPackUri = kotlinx.coroutines.flow.MutableStateFlow<android.net.Uri?>(null)
    /** The work a notification named ([MainActivity.EXTRA_WORK_ID]), until a screen opens it. */
    internal val pendingWorkId = kotlinx.coroutines.flow.MutableStateFlow<String?>(null)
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
                    val routeReport = runCatching { DrawRouteBackfill().runOnce(database.openHelper.writableDatabase) }
                        .onFailure { Log.e(MIGRATION_LOG_TAG, "Draw route backfill failed; nothing was written", it) }
                        .getOrNull()
                    if (routeReport != null) {
                        Log.i(MIGRATION_LOG_TAG, "Draw route backfill: $routeReport")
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
     * Writes a consistent single-file copy of the open database to [target].
     *
     * `VACUUM INTO` reads through the open connection, so the pages still in
     * the WAL are in the copy. Copying `inku.sqlite` itself would leave them
     * out (2026-11-27, the first version of the backup did that).
     */
    fun backupDatabaseTo(target: java.io.File) {
        target.delete()
        database.openHelper.writableDatabase.execSQL("VACUUM INTO ?", arrayOf<Any>(target.absolutePath))
    }

    /**
     * Replaces the database with [source] and leaves the process ready to restart.
     *
     * Stage and check the candidate before closing Room. The current database
     * is copied to [PRE_RESTORE_COPY] before an atomic replacement is attempted.
     *
     * After this returns the database is closed; the caller restarts the app.
     */
    fun restoreDatabaseFrom(source: File) {
        val destination = getDatabasePath(InkuDatabase.DB_NAME)
        withStagedDatabaseForRestore(source, destination) { candidate ->
            // A private, read-write copy can be inspected even with a WAL-mode header.
            val version = SQLiteDatabase.openDatabase(
                candidate.absolutePath,
                null,
                SQLiteDatabase.OPEN_READWRITE or SQLiteDatabase.NO_LOCALIZED_COLLATORS,
                DatabaseErrorHandler { /* Keep a failed inspection non-destructive. */ },
            ).use { it.version }
            require(RoomV10ResetCoordinator.isNonDestructiveVersion(version)) {
                "unsupported database version $version"
            }
            synchronized(databaseLock) {
                val open = checkNotNull(databaseInstance) { "Database is not open for restore" }
                backupDatabaseTo(noBackupFilesDir.resolve(PRE_RESTORE_COPY))
                try {
                    databaseInstance = null
                    open.close()
                    replaceClosedDatabaseForRestore(candidate, destination)
                } catch (failure: Exception) {
                    throw DatabaseRestoreRestartRequired(failure)
                }
            }
        }
    }

    /**
     * Moves the saved records to Saijiki v5 once, before any screen reads a work.
     * A failure writes nothing and is logged; the app opens, an unmoved work is
     * refused with `saijiki_migration_required`, and the next start tries again.
     */
    private fun migrateSavedRecords(db: androidx.sqlite.db.SupportSQLiteDatabase) {
        val report = runCatching {
            SaijikiMigration(NativePipelineBridge::migrateSaijikiV1, NativePipelineBridge::migrateSaijikiV2, discardExecutions = true, migrateV3 = NativePipelineBridge::migrateSaijikiV3).runOnce(db)
        }.getOrElse { error ->
            Log.e(MIGRATION_LOG_TAG, "Saijiki v5 migration failed; nothing was written", error)
            return
        }
        if (report != null) {
            if (report.getJSONArray("refused_records").length() != 0) return
            runCatching { filesDir.resolve(MIGRATION_REPORT).writeText(report.toString(1)) }
            Log.i(MIGRATION_LOG_TAG, "Saijiki v5 migration written: ${report.optLong("total_ms")} ms, " +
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
        val compactReport = runCatching { SavedContextCompactMigration().runOnce(db) }.getOrElse { error ->
            Log.e(MIGRATION_LOG_TAG, "Saved context compact migration failed; nothing was written", error)
            return
        }
        if (compactReport != null) {
            runCatching { filesDir.resolve("saved-work-context-v2-migration.json").writeText(compactReport.toString(1)) }
            Log.i(MIGRATION_LOG_TAG, "Saved context compact migration: ${compactReport.optInt("updated")} updated, " +
                "${compactReport.optInt("orphan_links")} orphan links, ${compactReport.optInt("other_schemas")} other schemas, ${compactReport.optInt("refused")} refused")
        }
    }

    override fun onTerminate() {
        databaseInstance?.close()
        applicationScope.cancel()
        super.onTerminate()
    }
}
