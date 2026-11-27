package app.inku.mobile.ui.settings

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import java.io.ByteArrayInputStream
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.zip.ZipInputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

data class UserPluginRecord(
    val id: String,
    val name: String,
    val version: String,
    val enabled: Boolean,
    val words: List<String>,
    val sourceFileName: String,
    val importedAt: Long,
)

data class PluginInspectionResult(
    val record: UserPluginRecord?,
    val error: String?,
)

data class ProviderExtendedMeta(
    val rateLimitRpm: Int? = null,
    val serviceNote: String = "",
    val defaultMaxOutputTokens: Int? = null,
)

data class DrawingLimitSpec(
    val key: String,
    val labelJa: String,
    val labelEn: String,
    val valueText: String,
    val noteJa: String,
    val noteEn: String,
)

internal fun drawingLimitDefinitions(maxSvgMiB: Int): List<DrawingLimitSpec> = listOf(
    DrawingLimitSpec(
        key = "svg_output_mib",
        labelJa = "SVG 出力サイズ上限",
        labelEn = "SVG output size limit",
        valueText = "$maxSvgMiB MiB",
        noteJa = "1 作品のレンダリング結果 SVG が超えられない上限サイズ。",
        noteEn = "Maximum rendered SVG size allowed for a single work.",
    ),
    DrawingLimitSpec(
        key = "batch_items",
        labelJa = "バッチ同時処理上限",
        labelEn = "Batch run capacity",
        valueText = "100 works",
        noteJa = "1 回のバッチで順次実行できる記述数・画像数の目安。",
        noteEn = "Recommended maximum number of descriptions or images per batch.",
    ),
    DrawingLimitSpec(
        key = "contact_sheet",
        labelJa = "コンタクトシート最大件数",
        labelEn = "Contact sheet max works",
        valueText = "24 works",
        noteJa = "一覧画像（PNG）へ 1 度に並べられる最大作品数。",
        noteEn = "Maximum works rendered into a single contact sheet PNG.",
    ),
    DrawingLimitSpec(
        key = "lineage_nodes",
        labelJa = "系譜グラフ表示上限",
        labelEn = "Lineage graph node cap",
        valueText = "200 nodes",
        noteJa = "系譜画面で 1 度に展開する祖先・子孫ノードの上限。",
        noteEn = "Maximum ancestor and descendant nodes loaded per lineage graph.",
    ),
)

internal fun parseUserPluginsJson(raw: String?): List<UserPluginRecord> {
    if (raw.isNullOrBlank()) return emptyList()
    return runCatching {
        val arr = JSONArray(raw)
        (0 until arr.length()).mapNotNull { i ->
            val obj = arr.optJSONObject(i) ?: return@mapNotNull null
            val id = obj.optString("id").trim()
            if (id.isEmpty()) return@mapNotNull null
            val wordsArr = obj.optJSONArray("words") ?: JSONArray()
            val words = (0 until wordsArr.length()).mapNotNull { w ->
                wordsArr.optString(w).trim().takeIf { it.isNotEmpty() }
            }
            UserPluginRecord(
                id = id,
                name = obj.optString("name", id).ifBlank { id },
                version = obj.optString("version", "1.0.0").ifBlank { "1.0.0" },
                enabled = obj.optBoolean("enabled", true),
                words = words,
                sourceFileName = obj.optString("sourceFileName", ""),
                importedAt = obj.optLong("importedAt", 0L),
            )
        }
    }.getOrDefault(emptyList())
}

internal fun serializeUserPluginsJson(plugins: List<UserPluginRecord>): String {
    val arr = JSONArray()
    plugins.forEach { p ->
        val obj = JSONObject()
            .put("id", p.id)
            .put("name", p.name)
            .put("version", p.version)
            .put("enabled", p.enabled)
            .put("words", JSONArray(p.words))
            .put("sourceFileName", p.sourceFileName)
            .put("importedAt", p.importedAt)
        arr.put(obj)
    }
    return arr.toString()
}

/**
 * Inspects a user-supplied plugin payload (`.json` or `.zip` containing `plugin.json`
 * or a top-level `.json` manifest). Extracts id, name, version, and vocabulary words.
 */
internal fun inspectUserPluginBytes(
    bytes: ByteArray,
    fileName: String,
    now: Long = System.currentTimeMillis(),
): PluginInspectionResult {
    if (bytes.isEmpty()) {
        return PluginInspectionResult(null, "Empty file.")
    }
    val jsonText: String = if (fileName.lowercase(Locale.US).endsWith(".zip") ||
        (bytes.size >= 2 && bytes[0] == 0x50.toByte() && bytes[1] == 0x4B.toByte())
    ) {
        var found: String? = null
        runCatching {
            ZipInputStream(ByteArrayInputStream(bytes)).use { zis ->
                while (true) {
                    val entry = zis.nextEntry ?: break
                    val lower = entry.name.lowercase(Locale.US)
                    if (!entry.isDirectory && lower.endsWith(".json")) {
                        val content = zis.readBytes().toString(Charsets.UTF_8)
                        if (lower.endsWith("plugin.json") || found == null) {
                            found = content
                            if (lower.endsWith("plugin.json")) break
                        }
                    }
                }
            }
        }.onFailure {
            return PluginInspectionResult(null, "Invalid zip archive: ${it.message}")
        }
        found ?: return PluginInspectionResult(null, "No plugin JSON manifest found inside zip.")
    } else {
        bytes.toString(Charsets.UTF_8)
    }

    val obj = runCatching { JSONObject(jsonText) }.getOrElse {
        return PluginInspectionResult(null, "Invalid JSON: ${it.message}")
    }
    val id = obj.optString("id").trim().ifEmpty {
        obj.optString("plugin_id").trim()
    }.ifEmpty {
        fileName.substringBeforeLast('.').trim()
    }
    if (id.isEmpty()) {
        return PluginInspectionResult(null, "Plugin manifest is missing an 'id' field.")
    }
    val name = obj.optString("name", id).trim().ifEmpty { id }
    val version = obj.optString("version", "1.0.0").trim().ifEmpty { "1.0.0" }
    val words = linkedSetOf<String>()
    fun collectArray(arr: JSONArray?) {
        if (arr == null) return
        for (i in 0 until arr.length()) {
            val item = arr.opt(i)
            when (item) {
                is String -> item.trim().takeIf { it.isNotEmpty() }?.let { words.add(it) }
                is JSONObject -> {
                    item.optString("word").trim().takeIf { it.isNotEmpty() }?.let { words.add(it) }
                    item.optString("name").trim().takeIf { it.isNotEmpty() }?.let { words.add(it) }
                }
            }
        }
    }
    collectArray(obj.optJSONArray("words"))
    collectArray(obj.optJSONArray("vocabulary"))
    collectArray(obj.optJSONArray("macros"))
    obj.optJSONObject("categories")?.let { cats ->
        cats.keys().forEach { key -> collectArray(cats.optJSONArray(key)) }
    }

    return PluginInspectionResult(
        record = UserPluginRecord(
            id = id,
            name = name,
            version = version,
            enabled = true,
            words = words.toList(),
            sourceFileName = fileName,
            importedAt = now,
        ),
        error = null,
    )
}

internal fun isValidSqliteHeader(bytes: ByteArray): Boolean {
    val magic = "SQLite format 3\u0000".toByteArray(Charsets.US_ASCII)
    if (bytes.size < magic.size) return false
    for (i in magic.indices) {
        if (bytes[i] != magic[i]) return false
    }
    return true
}

internal fun parseProviderMetaMap(raw: String?): Map<String, ProviderExtendedMeta> {
    if (raw.isNullOrBlank()) return emptyMap()
    return runCatching {
        val root = JSONObject(raw)
        buildMap {
            root.keys().forEach { providerId ->
                val obj = root.optJSONObject(providerId) ?: return@forEach
                val rpm = obj.optInt("rateLimitRpm", -1).takeIf { it > 0 }
                val tokens = obj.optInt("defaultMaxOutputTokens", -1).takeIf { it > 0 }
                val note = obj.optString("serviceNote", "")
                put(providerId, ProviderExtendedMeta(rpm, note, tokens))
            }
        }
    }.getOrDefault(emptyMap())
}

internal fun serializeProviderMetaMap(map: Map<String, ProviderExtendedMeta>): String {
    val root = JSONObject()
    map.forEach { (providerId, meta) ->
        val obj = JSONObject()
        if (meta.rateLimitRpm != null && meta.rateLimitRpm > 0) obj.put("rateLimitRpm", meta.rateLimitRpm)
        if (meta.serviceNote.isNotBlank()) obj.put("serviceNote", meta.serviceNote)
        if (meta.defaultMaxOutputTokens != null && meta.defaultMaxOutputTokens > 0) {
            obj.put("defaultMaxOutputTokens", meta.defaultMaxOutputTokens)
        }
        root.put(providerId, obj)
    }
    return root.toString()
}

/**
 * Extracts candidate words from saved works' descriptions that are not present
 * in the built-in Saijiki or active user plugin vocabularies.
 */
internal fun extractUnreadWords(
    history: List<HistoryListItem>,
    userPlugins: List<UserPluginRecord>,
    limit: Int = 60,
): List<Pair<String, Int>> {
    val known = buildSet {
        SaijikiGenerated.CATEGORIES.forEach { cat ->
            cat.wordsJa.forEach { add(it.lowercase(Locale.US)) }
            cat.wordsEn.forEach { add(it.lowercase(Locale.US)) }
        }
        userPlugins.filter { it.enabled }.forEach { p ->
            p.words.forEach { add(it.lowercase(Locale.US)) }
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
internal fun PluginsAndSaijikiPanel(
    state: InkuUiState,
    viewModel: InkuViewModel,
    header: @Composable () -> Unit,
    modifier: Modifier = Modifier,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val history by viewModel.historyItems.collectAsState()
    var activeTab by remember { mutableStateOf(0) } // 0 = Plugins, 1 = Saijiki, 2 = Unread words
    var saijikiQuery by remember { mutableStateOf("") }
    var importMessage by remember { mutableStateOf<String?>(null) }

    val pluginPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) {
            scope.launch {
                val result = withContext(Dispatchers.IO) {
                    val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: ByteArray(0)
                    val fileName = uri.lastPathSegment?.substringAfterLast('/') ?: "plugin.json"
                    inspectUserPluginBytes(bytes, fileName)
                }
                if (result.record != null) {
                    viewModel.upsertUserPlugin(result.record)
                    importMessage = if (isEn) {
                        "Imported plugin '${result.record.name}' (${result.record.words.size} words)."
                    } else {
                        "プラグイン「${result.record.name}」を追加しました（語彙 ${result.record.words.size} 件）。"
                    }
                } else {
                    importMessage = result.error ?: if (isEn) "Failed to inspect plugin." else "プラグインの検査に失敗しました。"
                }
            }
        }
    }

    val unreadWords = remember(history, state.userPlugins) {
        extractUnreadWords(history, state.userPlugins)
    }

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
                0 to (if (isEn) "Plugins (${state.userPlugins.size})" else "プラグイン (${state.userPlugins.size})"),
                1 to (if (isEn) "Saijiki" else "歳時記"),
                2 to (if (isEn) "Unread (${unreadWords.size})" else "未読語 (${unreadWords.size})"),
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
                            if (isEn) "User plugins (JSON / ZIP)" else "ユーザープラグイン（JSON / ZIP）",
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.Medium,
                        )
                        Text(
                            if (isEn) "Import a .json or .zip plugin manifest to inspect its vocabulary and manage it on this device." else ".json または .zip のプラグインを読み込み、語彙を検査・管理します。",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        TextButton(onClick = { pluginPicker.launch(arrayOf("application/json", "application/zip", "*/*")) }) {
                            Text(if (isEn) "+ Import plugin (JSON / ZIP)" else "+ プラグインを追加（JSON / ZIP）")
                        }
                        importMessage?.let { msg ->
                            Text(msg, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
                        }
                        if (state.userPlugins.isEmpty()) {
                            Text(
                                if (isEn) "No user plugins installed." else "追加されたユーザープラグインはありません。",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        } else {
                            state.userPlugins.forEach { plugin ->
                                HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                                ) {
                                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                                        Text("${plugin.name} (${plugin.version})", style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                                        Text(
                                            "ID: ${plugin.id} · ${if (isEn) "${plugin.words.size} words" else "語彙 ${plugin.words.size} 件"}",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                        if (plugin.words.isNotEmpty()) {
                                            Text(
                                                plugin.words.take(8).joinToString(" / "),
                                                style = MaterialTheme.typography.labelSmall,
                                                maxLines = 2,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                    }
                                    Switch(
                                        checked = plugin.enabled,
                                        onCheckedChange = { viewModel.setUserPluginEnabled(plugin.id, it) },
                                    )
                                    TextButton(onClick = { viewModel.removeUserPlugin(plugin.id) }) {
                                        Text(if (isEn) "Remove" else "削除", color = MaterialTheme.colorScheme.error)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            1 -> {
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
                                Text(
                                    if (isEn) "${cat.nameEn} (${matched.size})" else "${cat.nameJa}（${matched.size}）",
                                    style = MaterialTheme.typography.titleSmall,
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
                                    importMessage = if (isEn) "Copied ledger to clipboard." else "未読語台帳をコピーしました。"
                                }) {
                                    Text(if (isEn) "Copy" else "コピー")
                                }
                            }
                        }
                        Text(
                            if (isEn) "Terms appearing in your saved works that are not yet registered in Saijiki or active plugins." else "保存済み作品の記述に現れ、歳時記・有効プラグインに未登録の語を一覧します。",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        importMessage?.let { msg ->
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

@Composable
internal fun DataManagementPanel(
    state: InkuUiState,
    viewModel: InkuViewModel,
    header: @Composable () -> Unit,
    modifier: Modifier = Modifier,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var statusMessage by remember { mutableStateOf<String?>(null) }
    var pendingRestoreBytes by remember { mutableStateOf<ByteArray?>(null) }
    val fmt = remember { SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US) }

    val backupSaver = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri: Uri? ->
        if (uri != null) {
            scope.launch {
                statusMessage = withContext(Dispatchers.IO) {
                    runCatching {
                        val dbFile = context.getDatabasePath("inku.sqlite")
                        require(dbFile.exists()) { "Database file not found" }
                        requireNotNull(context.contentResolver.openOutputStream(uri, "w")).use { out ->
                            dbFile.inputStream().use { input -> input.copyTo(out) }
                        }
                        viewModel.recordBackupTimestamp(System.currentTimeMillis())
                        if (isEn) "Database backup saved." else "データベースのバックアップを保存しました。"
                    }.getOrElse { err ->
                        if (isEn) "Backup failed: ${err.message}" else "バックアップに失敗しました: ${err.message}"
                    }
                }
            }
        }
    }

    val restorePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) {
            scope.launch {
                val bytes = withContext(Dispatchers.IO) {
                    context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                }
                if (bytes == null || !isValidSqliteHeader(bytes)) {
                    statusMessage = if (isEn) "Selected file is not a valid SQLite backup." else "選択したファイルは有効な SQLite バックアップではありません。"
                } else {
                    pendingRestoreBytes = bytes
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
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(if (isEn) "Automatic backup reminder" else "自動バックアップ", style = MaterialTheme.typography.bodyMedium)
                        Text(
                            if (isEn) "Keep a rolling local copy in app storage." else "端末内ストレージに定期的な複製を保持します。",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Switch(
                        checked = state.autoBackupEnabled,
                        onCheckedChange = viewModel::setAutoBackupEnabled,
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                    TextButton(onClick = {
                        val stamp = SimpleDateFormat("yyyyMMdd", Locale.US).format(Date())
                        backupSaver.launch("inku-backup-$stamp.sqlite")
                    }) {
                        Text(if (isEn) "Save backup…" else "バックアップを保存…")
                    }
                    TextButton(onClick = { restorePicker.launch(arrayOf("*/*")) }) {
                        Text(if (isEn) "Restore from file…" else "ファイルから復元…", color = MaterialTheme.colorScheme.error)
                    }
                }
                statusMessage?.let { msg ->
                    Text(msg, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
                }
            }
        }
    }

    pendingRestoreBytes?.let { bytes ->
        AlertDialog(
            onDismissRequest = { pendingRestoreBytes = null },
            title = { Text(if (isEn) "Restore database?" else "データベースを復元しますか？") },
            text = {
                Text(
                    if (isEn) "This overwrites current local works and settings. Restart the app after restoring."
                    else "現在の端末内データ（作品・設定）を上書きします。復元後はアプリを再起動してください。",
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    pendingRestoreBytes = null
                    scope.launch {
                        statusMessage = withContext(Dispatchers.IO) {
                            runCatching {
                                val dbFile = context.getDatabasePath("inku.sqlite")
                                dbFile.parentFile?.mkdirs()
                                File(dbFile.path + "-wal").delete()
                                File(dbFile.path + "-shm").delete()
                                dbFile.writeBytes(bytes)
                                if (isEn) "Database restored. Please restart inku." else "復元が完了しました。アプリを再起動してください。"
                            }.getOrElse { err ->
                                if (isEn) "Restore failed: ${err.message}" else "復元に失敗しました: ${err.message}"
                            }
                        }
                    }
                }) {
                    Text(if (isEn) "Restore" else "復元する", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { pendingRestoreBytes = null }) {
                    Text(LocalStrings.current.cancel)
                }
            },
        )
    }
}

@Composable
internal fun DrawingLimitDetailsCard(maxSvgMiB: Int) {
    val isEn = LocalUiLanguage.current.isEnglish
    val specs = remember(maxSvgMiB) { drawingLimitDefinitions(maxSvgMiB) }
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
                if (isEn) "Drawing processing limit details" else "描画処理の制限値詳細",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.Medium,
            )
            specs.forEachIndexed { idx, spec ->
                if (idx > 0) HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            if (isEn) spec.labelEn else spec.labelJa,
                            style = MaterialTheme.typography.bodyMedium,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            spec.valueText,
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                    Text(
                        if (isEn) spec.noteEn else spec.noteJa,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

@Composable
internal fun ProviderMetaDialog(
    providerDisplayName: String,
    initial: ProviderExtendedMeta,
    onSave: (ProviderExtendedMeta) -> Unit,
    onDismiss: () -> Unit,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    var rpmText by remember(initial) { mutableStateOf(initial.rateLimitRpm?.toString().orEmpty()) }
    var maxTokensText by remember(initial) { mutableStateOf(initial.defaultMaxOutputTokens?.toString().orEmpty()) }
    var noteText by remember(initial) { mutableStateOf(initial.serviceNote) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Text(
                if (isEn) "$providerDisplayName — Service options"
                else "$providerDisplayName — レート制限・メモ・出力上限",
            )
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                OutlinedTextField(
                    value = rpmText,
                    onValueChange = { rpmText = it.filter { ch -> ch.isDigit() } },
                    label = { Text(if (isEn) "Rate limit (requests / min)" else "レート制限（回 / 分）") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = maxTokensText,
                    onValueChange = { maxTokensText = it.filter { ch -> ch.isDigit() } },
                    label = { Text(if (isEn) "Default max output tokens" else "出力上限の既定値（tokens）") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = noteText,
                    onValueChange = { noteText = it },
                    label = { Text(if (isEn) "Service note" else "サービスメモ") },
                    minLines = 2,
                    maxLines = 4,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            TextButton(onClick = {
                onSave(
                    ProviderExtendedMeta(
                        rateLimitRpm = rpmText.toIntOrNull()?.takeIf { it > 0 },
                        serviceNote = noteText.trim(),
                        defaultMaxOutputTokens = maxTokensText.toIntOrNull()?.takeIf { it > 0 },
                    ),
                )
                onDismiss()
            }) {
                Text(strings.save)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(strings.cancel) }
        },
    )
}
