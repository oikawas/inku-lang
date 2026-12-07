package app.inku.mobile.ui.settings

import android.content.ContentResolver
import android.net.Uri
import android.provider.OpenableColumns
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.PluginPackageCheck
import app.inku.mobile.data.PluginPackageException
import app.inku.mobile.data.PluginPackageInfo
import app.inku.mobile.pipeline.BUNDLED_PLUGIN_PACKAGE
import app.inku.mobile.pipeline.ImportedPluginDefinition
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What the last plugin operation did, for the page's status line (Swift `PluginSettingsModel.status`). */
sealed interface PluginSettingsStatus {
    /** "{id} を追加しました。" */
    data class Installed(val id: String) : PluginSettingsStatus
    /** "{id} を削除しました。" */
    data class Deleted(val id: String) : PluginSettingsStatus
    /** "次に作る作品で有効にしました。" / "次に作る作品で無効にしました。" */
    data class Switched(val id: String, val enabled: Boolean) : PluginSettingsStatus
}

/**
 * The plugin page's state (Swift `PluginSettingsModel`).
 *
 * [check] is the report on the chosen file, shown until it is added or put
 * away; [fileName] is that file's name. [errorCode] is a
 * [PluginPackageException] code or another failure's message.
 */
data class PluginSettingsUiState(
    val packages: List<PluginPackageInfo> = emptyList(),
    val busy: Boolean = false,
    val loaded: Boolean = false,
    val errorCode: String? = null,
    val status: PluginSettingsStatus? = null,
    val check: PluginPackageCheck? = null,
    val fileName: String = "",
)

/**
 * The plugin page's operations: list, check a chosen file, add, delete and
 * switch. Each refuses while another runs ([PluginSettingsUiState.busy]) or
 * while a real drawing runs ([drawingBusy], Swift `model.isBusy`). After a
 * change, [onPackagesChanged] tells the screen state; the bundled package's
 * switch is passed along so its old flag stays in step.
 */
class PluginSettingsController(
    private val scope: CoroutineScope,
    private val repository: InkuRepository,
    private val contentResolver: ContentResolver,
    private val drawingBusy: () -> Boolean,
    private val language: () -> String,
    private val importedPlugins: () -> List<ImportedPluginDefinition>,
    private val onPackagesChanged: (bundledEnabled: Boolean?) -> Unit,
) {
    private val mutable = MutableStateFlow(PluginSettingsUiState())
    val state: StateFlow<PluginSettingsUiState> = mutable.asStateFlow()

    /** The chosen file's bytes, kept so the add checks exactly what was shown. */
    private var pendingData: ByteArray? = null
    private var pendingArchive = false

    /** Reads the rows again: the bundled package, then each installed one. */
    fun load() {
        if (mutable.value.busy) return
        mutable.value = mutable.value.copy(busy = true)
        scope.launch {
            try {
                loadRows()
            } finally {
                mutable.value = mutable.value.copy(busy = false)
            }
        }
    }

    private suspend fun loadRows() {
        try {
            val rows = repository.pluginPackageInfos()
            mutable.value = mutable.value.copy(packages = rows, loaded = true, errorCode = null)
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            mutable.value = mutable.value.copy(errorCode = code(error))
        }
    }

    /**
     * Checks the file at [uri]: a `.zip` goes to core as an archive, anything
     * else as a package document. Nothing is written until [install].
     */
    fun choose(uri: Uri) {
        if (mutable.value.busy || drawingBusy()) return
        pendingData = null
        mutable.value = mutable.value.copy(busy = true, check = null, errorCode = null, status = null)
        scope.launch {
            try {
                val (name, data) = withContext(Dispatchers.IO) { read(uri) }
                val archive = name.lowercase().endsWith(".zip") ||
                    contentResolver.getType(uri) in setOf("application/zip", "application/x-zip-compressed")
                val result = if (data == null) tooLarge(archive) else repository.checkPluginPackage(data, archive)
                pendingData = data; pendingArchive = archive
                mutable.value = mutable.value.copy(check = result, fileName = name)
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                mutable.value = mutable.value.copy(errorCode = code(error))
            } finally {
                mutable.value = mutable.value.copy(busy = false)
            }
        }
    }

    /** Adds the checked package, replacing the installed one of the same id. */
    fun install() {
        val data = pendingData
        val check = mutable.value.check
        if (mutable.value.busy || drawingBusy() || data == null || check == null || !check.ok) return
        mutable.value = mutable.value.copy(busy = true)
        scope.launch {
            var failed = false
            try {
                val result = repository.installPluginPackage(data, pendingArchive, check.exists, language(), importedPlugins()) { !drawingBusy() }
                if (result.ok) {
                    pendingData = null
                    mutable.value = mutable.value.copy(check = null, status = PluginSettingsStatus.Installed(result.id ?: ""), errorCode = null)
                    onPackagesChanged(null)
                } else {
                    mutable.value = mutable.value.copy(check = result, errorCode = null)
                }
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                failed = true
                mutable.value = mutable.value.copy(errorCode = code(error))
            } finally {
                if (!failed) loadRows()
                mutable.value = mutable.value.copy(busy = false)
            }
        }
    }

    /** Deletes an installed package and its switch. Saved works keep drawing with their saved definitions. */
    fun delete(id: String) {
        if (mutable.value.busy || drawingBusy() || mutable.value.packages.none { it.id == id && it.installed }) return
        mutable.value = mutable.value.copy(busy = true)
        scope.launch {
            var failed = false
            try {
                repository.deletePluginPackage(id, language(), importedPlugins())
                mutable.value = mutable.value.copy(status = PluginSettingsStatus.Deleted(id), errorCode = null)
                onPackagesChanged(null)
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                failed = true
                mutable.value = mutable.value.copy(errorCode = code(error))
            } finally {
                if (!failed) loadRows()
                mutable.value = mutable.value.copy(busy = false)
            }
        }
    }

    /** Puts the checked file away without adding it. */
    fun clearCheck() {
        pendingData = null
        mutable.value = mutable.value.copy(check = null, fileName = "")
    }

    /** Switches a package for the works made from now on. */
    fun setEnabled(id: String, enabled: Boolean) {
        if (mutable.value.busy || drawingBusy() || mutable.value.packages.none { it.id == id }) return
        mutable.value = mutable.value.copy(busy = true)
        scope.launch {
            try {
                if (id == BUNDLED_PLUGIN_PACKAGE) repository.setBundledPluginPackageEnabled(enabled)
                else repository.setPluginPackageEnabled(id, enabled)
                mutable.value = mutable.value.copy(
                    packages = mutable.value.packages.map { if (it.id == id) it.copy(enabled = enabled) else it },
                    status = PluginSettingsStatus.Switched(id, enabled), errorCode = null,
                )
                onPackagesChanged(if (id == BUNDLED_PLUGIN_PACKAGE) enabled else null)
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                mutable.value = mutable.value.copy(errorCode = code(error))
            } finally {
                mutable.value = mutable.value.copy(busy = false)
            }
        }
    }

    /** The file's display name and its bytes; null bytes when it is larger than core would read. */
    private fun read(uri: Uri): Pair<String, ByteArray?> {
        val name = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        } ?: uri.lastPathSegment.orEmpty()
        val data = contentResolver.openInputStream(uri)?.use { input ->
            val out = java.io.ByteArrayOutputStream()
            val buffer = ByteArray(64 * 1024)
            var total = 0L
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                total += count
                if (total > MAX_FILE_BYTES) return name to null
                out.write(buffer, 0, count)
            }
            out.toByteArray()
        } ?: throw PluginPackageException("plugin_package_unreadable")
        return name to data
    }

    /** Core's own refusal for a file too large to read whole (plugin_package.rs MAX_ARCHIVE, MAX_PACKAGE). */
    private fun tooLarge(archive: Boolean): PluginPackageCheck = PluginPackageCheck(
        org.json.JSONObject().put("ok", false).put("words", org.json.JSONArray()).put("problems", org.json.JSONArray().put(
            org.json.JSONObject().put("path", "").put("code", if (archive) "archive_too_large" else "package_too_large")
                .put("detail", if (archive) MAX_FILE_BYTES.toString() else MAX_DOCUMENT_BYTES.toString()))),
        "", org.json.JSONObject())

    private fun code(error: Exception): String = when (error) {
        is PluginPackageException -> error.code
        else -> error.message ?: error::class.java.simpleName
    }

    private companion object {
        /** core plugin_package.rs MAX_ARCHIVE: no file larger than this is read. */
        const val MAX_FILE_BYTES = 16L * 1024 * 1024
        /** core plugin_package.rs MAX_PACKAGE. */
        const val MAX_DOCUMENT_BYTES = 1_000_000L
    }
}
