package app.inku.mobile.ui.settings

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import app.inku.mobile.DatabaseRestoreRestartRequired
import app.inku.mobile.InkuApplication
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.SaijikiCategoryHeading
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Where a file picked for a restore is copied before it is checked. */
private const val RESTORE_CANDIDATE = "restore-candidate.sqlite"

/** Where a backup is built before it is written to the chosen document. */
private const val BACKUP_STAGING = "backup-staging.sqlite"

internal fun isValidSqliteHeader(bytes: ByteArray): Boolean {
    val magic = "SQLite format 3\u0000".toByteArray(Charsets.US_ASCII)
    if (bytes.size < magic.size) return false
    for (i in magic.indices) {
        if (bytes[i] != magic[i]) return false
    }
    return true
}

/**
 * Words in the saved works' descriptions that the built-in Saijiki does not list.
 *
 * Only the built-in Saijiki is the reference. User plugins were taken off the
 * screen on 2026-11-27 because nothing handed them to the drawing.
 */
internal fun extractUnreadWords(
    history: List<HistoryListItem>,
    limit: Int = 60,
): List<Pair<String, Int>> {
    val known = buildSet {
        SaijikiGenerated.CATEGORIES.forEach { cat ->
            cat.wordsJa.forEach { add(it.lowercase(Locale.US)) }
            cat.wordsEn.forEach { add(it.lowercase(Locale.US)) }
        }
    }
    val counts = linkedMapOf<String, Int>()
    val splitter = Regex("[\\s、。,.!?;:「」『』()（）/\\-・]+")
    history.forEach { item ->
        item.originalInput.split(splitter).forEach { rawToken ->
            val token = rawToken.trim()
            if (token.length >= 2 && token.lowercase(Locale.US) !in known) {
                counts[token] = (counts[token] ?: 0) + 1
            }
        }
    }
    return counts.entries
        .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
        .take(limit)
        .map { it.key to it.value }
}

@Composable
internal fun SaijikiAndUnreadPanel(
    viewModel: InkuViewModel,
    header: @Composable () -> Unit,
    modifier: Modifier = Modifier,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val context = LocalContext.current
    val history by viewModel.historyItems.collectAsState()
    var activeTab by remember { mutableStateOf(0) } // 0 = Saijiki, 1 = Unread words
    var saijikiQuery by remember { mutableStateOf("") }
    var copyMessage by remember { mutableStateOf<String?>(null) }

    val unreadWords = remember(history) { extractUnreadWords(history) }

    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        header()
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        ) {
            listOf(
                0 to (if (isEn) "Saijiki v5" else "歳時記 v5"),
                1 to (if (isEn) "Unread (${unreadWords.size})" else "未読語 (${unreadWords.size})"),
            ).forEach { (idx, label) ->
                Surface(
                    onClick = { activeTab = idx },
                    shape = RoundedCornerShape(Dimens.radiusCard),
                    color = if (activeTab == idx) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surface,
                    border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
                ) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.labelSmall,
                        modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
                    )
                }
            }
        }

        when (activeTab) {
            0 -> {
                OutlinedTextField(
                    value = saijikiQuery,
                    onValueChange = { saijikiQuery = it },
                    label = { Text(if (isEn) "Filter vocabulary" else "語彙を検索") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                val q = saijikiQuery.trim().lowercase(Locale.US)
                SaijikiGenerated.CATEGORIES.forEach { cat ->
                    val words = if (isEn) cat.wordsEn else cat.wordsJa
                    val descs = if (isEn) cat.descriptionsEn else cat.descriptionsJa
                    val matched = words.indices.filter { idx ->
                        q.isEmpty() || words[idx].lowercase(Locale.US).contains(q) ||
                            (descs.getOrNull(idx)?.lowercase(Locale.US)?.contains(q) == true)
                    }
                    if (matched.isNotEmpty()) {
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(Dimens.radiusCard),
                            color = MaterialTheme.colorScheme.surface,
                            border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
                        ) {
                            Column(
                                modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
                                verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                            ) {
                                SaijikiCategoryHeading(
                                    cat.key,
                                    if (isEn) "${cat.nameEn} (${matched.size})" else "${cat.nameJa}（${matched.size}）",
                                    style = MaterialTheme.typography.titleSmall,
                                    color = Color.Unspecified,
                                    fontWeight = FontWeight.Medium,
                                )
                                matched.take(12).forEach { idx ->
                                    val desc = descs.getOrNull(idx).orEmpty()
                                    Text(
                                        text = if (desc.isNotBlank()) "${words[idx]} — $desc" else words[idx],
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                }
            }
            else -> {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(Dimens.radiusCard),
                    color = MaterialTheme.colorScheme.surface,
                    border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
                ) {
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
                        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    ) {
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                if (isEn) "Unread words ledger" else "未読語台帳",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.Medium,
                                modifier = Modifier.weight(1f),
                            )
                            if (unreadWords.isNotEmpty()) {
                                TextButton(onClick = {
                                    val text = unreadWords.joinToString("\n") { (w, c) -> "$w ($c)" }
                                    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                                    cm?.setPrimaryClip(ClipData.newPlainText("unread_words", text))
                                    copyMessage = if (isEn) "Copied ledger to clipboard." else "未読語台帳をコピーしました。"
                                }) {
                                    Text(if (isEn) "Copy" else "コピー")
                                }
                            }
                        }
                        Text(
                            if (isEn) "Terms appearing in your saved works that the Saijiki does not list." else "保存済み作品の記述に現れ、歳時記に無い語を一覧します。",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        copyMessage?.let { msg ->
                            Text(msg, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
                        }
                        if (unreadWords.isEmpty()) {
                            Text(
                                if (isEn) "No unread words detected." else "未読語は見つかりませんでした。",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        } else {
                            unreadWords.forEach { (word, count) ->
                                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                                    Text(word, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
                                    Text("×$count", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/**
 * Backup to and restore from a file the reader picks.
 *
 * The backup is `VACUUM INTO` through the open connection, so the WAL is in the
 * copy. A restore checks the file's header and version, closes the database,
 * replaces its files and restarts the app; it is refused while a drawing runs,
 * because the run writes to the database it would replace.
 */
@Composable
internal fun DataManagementPanel(
    state: InkuUiState,
    viewModel: InkuViewModel,
    header: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    /** Something other than a run holds the works now, so they are not to be replaced. */
    worksInUse: Boolean = false,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val context = LocalContext.current
    val app = context.applicationContext as InkuApplication
    val scope = rememberCoroutineScope()
    var statusMessage by remember { mutableStateOf<String?>(null) }
    var pendingRestore by remember { mutableStateOf<File?>(null) }
    var busy by remember { mutableStateOf(false) }
    val fmt = remember { SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US) }

    val backupSaver = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri: Uri? ->
        if (uri != null) {
            busy = true
            scope.launch {
                statusMessage = withContext(Dispatchers.IO) {
                    val staging = app.cacheDir.resolve(BACKUP_STAGING)
                    runCatching {
                        app.backupDatabaseTo(staging)
                        requireNotNull(context.contentResolver.openOutputStream(uri, "w")).use { out ->
                            staging.inputStream().use { input -> input.copyTo(out) }
                        }
                        viewModel.recordBackupTimestamp(System.currentTimeMillis())
                        if (isEn) "Database backup saved." else "データベースのバックアップを保存しました。"
                    }.getOrElse { err ->
                        if (isEn) "Backup failed: ${err.message}" else "バックアップに失敗しました: ${err.message}"
                    }.also { staging.delete() }
                }
                busy = false
            }
        }
    }

    val restorePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) {
            scope.launch {
                val candidate = withContext(Dispatchers.IO) {
                    val file = app.cacheDir.resolve(RESTORE_CANDIDATE)
                    runCatching {
                        requireNotNull(context.contentResolver.openInputStream(uri)).use { input ->
                            file.outputStream().use { out -> input.copyTo(out) }
                        }
                        val head = ByteArray(16)
                        val read = file.inputStream().use { it.read(head) }
                        file.takeIf { read == head.size && isValidSqliteHeader(head) }
                    }.getOrNull() ?: run { file.delete(); null }
                }
                if (candidate == null) {
                    statusMessage = if (isEn) "Selected file is not a valid SQLite backup." else "選択したファイルは有効な SQLite バックアップではありません。"
                } else {
                    pendingRestore = candidate
                }
            }
        }
    }

    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        header()
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Text(
                    if (isEn) "Database backup & restore" else "データベースのバックアップと復元",
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Medium,
                )
                val lastText = state.lastBackupAt?.let { fmt.format(Date(it)) } ?: (if (isEn) "Never" else "未実行")
                Text(
                    if (isEn) "Last backup: $lastText" else "最終バックアップ：$lastText",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                    TextButton(enabled = !busy, onClick = {
                        val stamp = SimpleDateFormat("yyyyMMdd", Locale.US).format(Date())
                        backupSaver.launch("inku-backup-$stamp.sqlite")
                    }) {
                        Text(if (isEn) "Save backup…" else "バックアップを保存…")
                    }
                    TextButton(enabled = !busy && !state.isRunning && !worksInUse, onClick = { restorePicker.launch(arrayOf("*/*")) }) {
                        Text(if (isEn) "Restore from file…" else "ファイルから復元…", color = MaterialTheme.colorScheme.error)
                    }
                }
                if (state.isRunning) {
                    Text(
                        if (isEn) "Restore is unavailable while drawing." else "描いている間は復元できません。",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                statusMessage?.let { msg ->
                    Text(msg, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
                }
            }
        }
    }

    pendingRestore?.let { candidate ->
        AlertDialog(
            onDismissRequest = { if (!busy) { candidate.delete(); pendingRestore = null } },
            title = { Text(if (isEn) "Restore database?" else "データベースを復元しますか？") },
            text = {
                Text(
                    if (isEn) "This replaces the works and settings on this device. The current database is kept as one copy in the app's storage, and inku restarts."
                    else "この端末の作品と設定を置き換えます。今のデータベースはアプリの中に 1 つだけ写しを残し、inku を起動し直します。",
                )
            },
            confirmButton = {
                TextButton(enabled = !busy && !state.isRunning && !worksInUse, onClick = {
                    busy = true
                    scope.launch {
                        // Once Room closes, the process must restart even if this panel is disposed.
                        withContext(NonCancellable) {
                            val failure = withContext(Dispatchers.IO) {
                                runCatching { app.restoreDatabaseFrom(candidate) }.exceptionOrNull()
                                    .also { candidate.delete() }
                            }
                            if (failure == null) {
                                restartApp(app)
                            } else {
                                val message = if (isEn) "Restore failed: ${failure.message}" else "復元に失敗しました: ${failure.message}"
                                if (failure is DatabaseRestoreRestartRequired) {
                                    Toast.makeText(app, message, Toast.LENGTH_LONG).show()
                                    restartApp(app)
                                } else {
                                    pendingRestore = null
                                    busy = false
                                    statusMessage = message
                                }
                            }
                        }
                    }
                }) {
                    Text(if (isEn) "Restore" else "復元する", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(enabled = !busy, onClick = { candidate.delete(); pendingRestore = null }) {
                    Text(LocalStrings.current.cancel)
                }
            },
        )
    }
}

/** Starts the launcher activity in a new task and ends this process, whose database is closed. */
private fun restartApp(context: Context) {
    val launch = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return
    val component = launch.component ?: return
    context.startActivity(Intent.makeRestartActivityTask(component))
    Runtime.getRuntime().exit(0)
}
