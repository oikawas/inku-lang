package app.inku.mobile.ui

import android.app.Activity
import androidx.core.view.WindowCompat
import app.inku.mobile.ui.camera.CameraCaptureRequest
import app.inku.mobile.ui.mascot.MascotArt
import app.inku.mobile.ui.theme.*
import app.inku.mobile.ui.icons.IconBeside
import app.inku.mobile.ui.icons.InkuIcon
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.LinearEasing
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.graphics.drawscope.withTransform
import android.content.Context
import android.content.Intent
import android.content.ClipData
import android.graphics.BitmapFactory
import android.net.Uri
import app.inku.mobile.ui.phone.usableModelGroups
import app.inku.mobile.ui.settings.AboutInkuExtendedSections
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import android.provider.Settings
import android.util.LruCache
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.platform.testTag
import app.inku.mobile.BuildConfig
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.strings
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.messageFor
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.stringsFor
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneExamplesStrings
import app.inku.mobile.render.NativeRenderBridge
import app.inku.mobile.render.AndroidDisplayRenderer
import app.inku.mobile.render.displayWindowInput
import app.inku.mobile.render.displayedWindowFraction
import java.io.File
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** How long zoom and pan stay still before the presentation detail is drawn. */
private const val DETAIL_SETTLE_MS = 120L

internal const val DDL3D_VIEW_MODE_KEY = "ddl3d.viewMode"
private val SvgViewBoxRegex = Regex("""\bviewBox\s*=\s*["']\s*[-+]?[0-9.]+\s+[-+]?[0-9.]+\s+([-+]?[0-9.]+)\s+([-+]?[0-9.]+)\s*["']""")
private val SvgWidthRegex = Regex("""\bwidth\s*=\s*["']\s*([-+]?[0-9.]+)""")
private val SvgHeightRegex = Regex("""\bheight\s*=\s*["']\s*([-+]?[0-9.]+)""")

internal data class SaijikiGroup(val key: String, val bundle: String, val label: String, val en: String, val words: List<String>)
internal data class SaijikiGroupBundle(val key: String, val label: String, val groups: List<SaijikiGroup>)
internal data class DdlVocabularyToken(val word: String, val group: SaijikiGroup, val color: Color)
private data class ModelChoice(val id: String, val label: String, val providerName: String)
internal data class ModelOptionChoice(
    val rawId: String,
    val qualifiedId: String,
    val label: String,
    val notes: String? = null,
)

internal object HistoryThumbnailCache {
    private const val THUMBNAIL_PX = 384
    private const val MAX_CACHE_KB = 24 * 1024
    private val cache = object : LruCache<String, ImageBitmap>(MAX_CACHE_KB) {
        override fun sizeOf(key: String, value: ImageBitmap): Int {
            return ((value.width.toLong() * value.height.toLong() * 4L) / 1024L).coerceAtLeast(1L).toInt()
        }
    }

    suspend fun get(context: Context, renderHash: String, thumbnailPath: String?): ImageBitmap? {
        val key = "$renderHash:$THUMBNAIL_PX:$thumbnailPath"
        synchronized(cache) {
            cache.get(key)?.let { return it }
        }
        return withContext(Dispatchers.Default) {
            val rendered = thumbnailPath
                ?.takeIf { isAppThumbnailPath(context, it) }
                ?.let { path -> runCatching { BitmapFactory.decodeFile(path)?.asImageBitmap() }.getOrNull() }
            if (rendered != null) {
                synchronized(cache) {
                    cache.put(key, rendered)
                }
            }
            rendered
        }
    }

    private fun isAppThumbnailPath(context: Context, path: String): Boolean {
        return runCatching {
            val root = File(context.filesDir, "thumbnails").canonicalFile
            val target = File(path).canonicalFile
            target.path.startsWith(root.path + File.separator)
        }.getOrDefault(false)
    }
}

internal object ArtworkBitmapCache {
    private const val MAX_RENDER_PX = 2048
    val renderer = AndroidDisplayRenderer()

    fun frames(svg: String, size: IntSize, rotationDegrees: Int) = run {
        val scale = minOf(1f, MAX_RENDER_PX.toFloat() / maxOf(size.width, size.height).toFloat())
        val width = maxOf(1, (size.width * scale).toInt())
        val height = maxOf(1, (size.height * scale).toInt())
        renderer.whole(svg, width, height, rotationDegrees)
    }

}

/**
 * The vocabulary the dialog displays, in one language.
 *
 * Both category names are carried in either language because the web shows them
 * together and switches only the words (`SaijikiInline.svelte:60-61`); a client
 * that hid one of the names in English would be making its own choice.
 *
 * This used to be a hand-copied list. It fell a version behind the day after it
 * was written -- the server returned the silverpoint to the vocabulary on
 * 2026-07-27 (a2d1d100) and nothing here noticed -- so the words now come from
 * `SaijikiGenerated.kt`, which `server/scripts/gen_saijiki_kt.py` bakes from the
 * same table the server reads.
 */
internal fun saijikiGroups(lang: UiLanguage): List<SaijikiGroup> =
    SaijikiGenerated.CATEGORIES.map { category ->
        SaijikiGroup(
            key = category.key,
            bundle = category.bundle,
            label = category.nameJa,
            en = category.nameEn,
            words = if (lang.isEnglish) category.wordsEn else category.wordsJa,
        )
    }

/** Bundles follow the generated order; a selected category and its bundle lead. */
internal fun saijikiGroupBundles(groups: List<SaijikiGroup>, lang: UiLanguage, selectedKey: String? = null): List<SaijikiGroupBundle> {
    val selected = groups.firstOrNull { it.key == selectedKey }
    val byKey = groups.associateBy { it.key }
    val orderedGroups = SaijikiGenerated.CATEGORIES.mapNotNull { byKey[it.key] }
    return SaijikiGenerated.BUNDLES.map { bundle ->
        val members = orderedGroups.filter { it.bundle == bundle.key }
        SaijikiGroupBundle(bundle.key, if (lang.isEnglish) bundle.nameEn else bundle.nameJa,
            if (selected?.bundle == bundle.key) members.sortedByDescending { it.key == selectedKey } else members)
    }.let { bundles -> if (selected == null) bundles else bundles.sortedByDescending { it.key == selected.bundle } }
}

/**
 * Every surface of every word, in both languages, paired with its category.
 *
 * Recognising a word in the DDL is not the same question as which words to
 * offer: `highlight.ts:41-42` builds its matcher from the Japanese AND the
 * English lists whatever the interface language is, because a work's language
 * is chosen separately from the reader's. Matching only the displayed language
 * would stop highlighting a Japanese DDL as soon as the reader switched to
 * English.
 */
internal fun saijikiDetectionWords(lang: UiLanguage): List<Pair<String, SaijikiGroup>> {
    val display = saijikiGroups(lang).associateBy { it.key }
    return SaijikiGenerated.CATEGORIES.flatMap { category ->
        val group = display.getValue(category.key)
        (category.wordsJa + category.wordsEn).map { word -> word to group }
    }
}

private val saijikiGroupColors = mapOf(
    "katachi" to SaijikiGroupSand,
    "tezawari" to SaijikiGroupLeaf,
    "tsuranari" to SaijikiGroupClay,
    "omote" to SaijikiGroupIris,
    "sabaki" to SaijikiGroupMint,
    "kime" to SaijikiGroupLilac,
    "futosa" to SaijikiGroupFlax,
    "ji" to SaijikiGroupAmber,
    "iro" to SaijikiGroupSlate,
    "yuragi" to SaijikiGroupBlossom,
    "ugoki" to SaijikiGroupShell,
    "jun" to SaijikiGroupMist,
    "aida" to SaijikiGroupPeach,
    "kotei" to SaijikiGroupLagoon,
)

/**
 * The wording for a lineage edge's kind.
 *
 * A node no edge points at carries no kind, and the answer there is the origin
 * rather than an unknown -- the same split `derivationKindLabel(kind, isJapanese)`
 * makes on the web (`derivation.ts:49-51`).
 */
@Composable
internal fun derivationKindLabel(kind: String?): String = derivationKindLabel(kind, LocalStrings.current)

/** [derivationKindLabel] in a given language, for text built outside a composition (the colophon). */
internal fun derivationKindLabel(kind: String?, strings: InkuStrings): String =
    if (kind.isNullOrEmpty()) strings.derivationOrigin else strings.derivationLabel(kind)

/**
 * The glyph of each derivation kind, the lineage card's change badge (extra-v6,
 * 2026-12-09, author: "Swift と同じに全種"). It is Swift's table
 * (`LineageChange.icon(_:)`): the kinds a work-edit action writes take that
 * action's icon, and the eight extra-v6 drew a `change-*` of their own.
 * `touch_change` takes the brush `tool_change` has (the manifest's
 * `lineage_change_mapping`, which the author chose). A kind not here --
 * `age_change`, `hacho_change`, or one this client does not know -- is
 * `change-unknown`; see [derivationKindIcon].
 */
internal val DERIVATION_KIND_ICON: Map<String, String> = mapOf(
    "catalog_change" to "color-catalog",
    "color_arrangement_change" to "label-color-scheme",
    "ground_change" to "menu-ground",
    "tool_change" to "menu-tool",
    "touch_change" to "menu-tool",
    "placement_change" to "btn-change-layout",
    "layout_change" to "btn-change-layout",
    "ddl_edit" to "btn-ddl-editor",
    "description_edit" to "tab-describe",
    "composition_form_change" to "btn-change-comp",
    "sketch_grain_change" to "sketch",
    "model_comparison" to "drawing-model",
    "replay" to "btn-replay-ddl",
    "canvas_aspect_change" to "canvas",
    "laws_change" to "label-laws",
    "reinterpretation" to "change-reinterpretation",
    "language_comparison" to "change-language",
    "canvas_fit" to "change-canvas-fit",
    "chunk_move" to "change-chunk-move",
    "render_engine_change" to "change-render-engine",
    "external_seed_change" to "change-seed",
    "renga_reply" to "change-renga",
    "variation" to "change-variation",
)

/**
 * The change badge's glyph: the origin (no kind, the same split as
 * [derivationKindLabel]) is a flag, and a kind with no glyph of its own is the
 * circled question mark. The lineage card and the detail sheet both draw this.
 */
internal fun derivationKindIcon(kind: String?): String = if (kind.isNullOrEmpty()) "change-origin" else DERIVATION_KIND_ICON[kind] ?: "change-unknown"

/**
 * The wording, in the language the composition is being drawn in.
 *
 * A `@Composable` getter rather than a parameter threaded through the screens:
 * the same shape `MaterialTheme.colorScheme` has, and for the same reason --
 * every one of these functions would otherwise carry an argument it only passes
 * on. Readers recompose when the reader switches because `LocalStrings` is a
 * `compositionLocalOf`.
 */
private val S: InkuStrings
    @Composable @ReadOnlyComposable get() = LocalStrings.current

/** The pill colour follows the category key, independently of its position. */
internal fun saijikiGroupColor(key: String): Color = saijikiGroupColors.getValue(key)

/**
 * The icon beside each saijiki category's name (the author, 2026-12-10): the
 * icon design data 2026-12-10-saijiki-v2 `category_mapping`, as Web
 * `icons/saijikiCategoryIcons.ts` has it -- the core's 17 categories and the
 * server's `aida`. `tezawari` and `ji` reuse the refine menu's `menu-tool` and
 * `menu-ground`. A category not here keeps its heading without an icon; see
 * [saijikiCategoryIcon].
 */
internal val SAIJIKI_CATEGORY_ICON: Map<String, String> = mapOf(
    "katachi" to "saijiki-katachi",
    "tezawari" to "menu-tool",
    "tsuranari" to "saijiki-tsuranari",
    "omote" to "saijiki-omote",
    "sabaki" to "saijiki-sabaki",
    "kime" to "saijiki-kime",
    "ji" to "menu-ground",
    "iro" to "saijiki-iro",
    "yuragi" to "saijiki-yuragi",
    "ugoki" to "saijiki-ugoki",
    "jun" to "saijiki-jun",
    "futosa" to "saijiki-futosa",
    "kotei" to "saijiki-kotei",
    "aida" to "saijiki-aida",
)

internal fun saijikiCategoryIcon(key: String): String? = SAIJIKI_CATEGORY_ICON[key]

/**
 * A saijiki category's heading: its icon, if the table has one, on the left of the words.
 * The settings page's Saijiki tab keeps its own card heading's type through [style] and [fontWeight].
 */
@Composable
internal fun SaijikiCategoryHeading(
    key: String,
    text: String,
    style: TextStyle = MaterialTheme.typography.labelSmall,
    color: Color = MaterialTheme.colorScheme.onSurfaceVariant,
    fontWeight: FontWeight? = null,
) {
    val icon = saijikiCategoryIcon(key)
    if (icon == null) {
        Text(text, style = style, color = color, fontWeight = fontWeight)
    } else {
        IconBeside(icon) {
            Text(text, style = style, color = color, fontWeight = fontWeight)
        }
    }
}

@Composable
fun InkuApp(viewModel: InkuViewModel = androidx.lifecycle.viewmodel.compose.viewModel()) {
    val state by viewModel.state.collectAsState()
    val compositionRanges = remember {
        CompositionRangeTable.load { app.inku.mobile.pipeline.NativePipelineBridge.compositionRanges() }
    }
    val cameraCaptureLauncher = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { success ->
        viewModel.onCameraCaptureResult(success)
    }
    // The in-app camera is the normal capture; the system camera app is the
    // fallback when the permission is refused or CameraX cannot start.
    val appContext = LocalContext.current
    LaunchedEffect(viewModel, appContext) {
        viewModel.chatGptAuthorizationRequests.collect { url ->
            if (!openChatGptBrowser(appContext, url)) viewModel.chatGptBrowserUnavailable()
        }
    }
    val launchSystemCamera: (CameraCaptureRequest) -> Unit = { request ->
        try {
            cameraCaptureLauncher.launch(request.uri)
        } catch (_: Throwable) {
            viewModel.onCameraCaptureLaunchFailed()
        }
    }
    LaunchedEffect(viewModel) {
        viewModel.cameraCaptureRequests.collect { request ->
            launchSystemCamera(request)
        }
    }
    val darkTheme = resolveDarkTheme(state.uiTheme, isSystemInDarkTheme())
    val colorScheme = remember(darkTheme) { inkuColorScheme(darkTheme) }
    val extendedColors = remember(darkTheme) { inkuExtendedColors(darkTheme) }
    val phonePages by viewModel.phone.navigation.state.collectAsState()
    val phoneShowsPicture = phonePages.path.lastOrNull()?.onBlack == true
    val hostView = androidx.compose.ui.platform.LocalView.current
    if (!hostView.isInEditMode) {
        SideEffect {
            val window = (hostView.context as? Activity)?.window ?: return@SideEffect
            val lightBars = !darkTheme && !phoneShowsPicture
            val insetsController = WindowCompat.getInsetsController(window, hostView)
            insetsController.isAppearanceLightStatusBars = lightBars
            insetsController.isAppearanceLightNavigationBars = lightBars
        }
    }

    // Every reader of `LocalUiLanguage` sits under this, so the setting reaches
    // the wording and the saijiki through one provision rather than a parameter
    // threaded through the screens.
    CompositionLocalProvider(
        LocalUiLanguage provides state.uiLanguage,
        LocalStrings provides stringsFor(state.uiLanguage),
        LocalUiTextScale provides state.uiTextScale,
        LocalShowTooltips provides state.showTooltips,
        LocalInkuColors provides extendedColors,
        LocalCompositionRangeTable provides compositionRanges,
    ) {
        val typography = remember(state.uiTextScale) { inkuTypography(state.uiTextScale) }
        MaterialTheme(colorScheme = colorScheme, typography = typography) {
            app.inku.mobile.ui.phone.PhoneRoot(state, viewModel)
        }
    }
}

@Composable
internal fun rememberDdlVocabularyTokens(lang: UiLanguage): List<DdlVocabularyToken> {
    return remember(lang) {
        val colorForKey = SaijikiGenerated.CATEGORIES.associate { category ->
            category.key to saijikiGroupColor(category.key)
        }
        saijikiDetectionWords(lang).map { (word, group) ->
            DdlVocabularyToken(word = word, group = group, color = colorForKey.getValue(group.key))
        }.distinctBy { it.word }.sortedByDescending { it.word.length }
    }
}

internal fun previewForSaijikiWord(group: SaijikiGroup, word: String, uiLanguage: UiLanguage, ddlLanguage: String, generated: Map<String, PreviewEntry>): SaijikiPreview {
    val category = SaijikiGenerated.CATEGORIES.firstOrNull { it.key == group.key }
    val index = category?.wordsJa?.indexOf(word)?.takeIf { it >= 0 }
        ?: category?.wordsEn?.indexOf(word)?.takeIf { it >= 0 } ?: -1
    val canonical = category?.wordsJa?.getOrNull(index) ?: word
    return saijikiPreview(group.key, canonical, word, uiLanguage, ddlLanguage, generated)
}

@Composable
internal fun DdlVocabularyPill(token: DdlVocabularyToken, selected: Boolean = false, onClick: () -> Unit) {
    val background = if (selected) token.color else token.color.copy(alpha = 0.84f)
    val foreground = if (isLightColor(background)) PillInkOnLight else PillInkOnDark
    Text(
        token.word,
        modifier = Modifier
            .background(background, RoundedCornerShape(100))
            .clickable(onClick = onClick)
            .padding(horizontal = Dimens.spaceXs, vertical = Dimens.spaceXs),
        style = MaterialTheme.typography.labelSmall,
        color = foreground,
        maxLines = 1,
    )
}

internal fun isLightColor(color: Color): Boolean {
    val luminance = (0.2126f * color.red) + (0.7152f * color.green) + (0.0722f * color.blue)
    return luminance >= 0.58f
}

/**
 * The models one purpose ("llm" or "vision") can choose, grouped by service in
 * the core's `provider_groups` order. The on-device models read images too, so
 * they are in both. A service with nothing to choose is left out, as on the
 * iPhone (`BatchModelPickerView.groups`).
 */
internal fun drawDefaultModelGroups(
    state: InkuUiState,
    purpose: String,
    strings: InkuStrings,
): List<Pair<app.inku.mobile.data.db.ProviderSettingEntity, List<ModelOptionChoice>>> {
    val choices = if (purpose == "vision") routingChoices(state, "camera", "vision")
        else routingChoices(state, "pipeline", "stage1", "generate_sketch")
    return modelProviderGroupsFor(state).map { provider ->
        val options = choices[provider.providerId].orEmpty().mapNotNull { row ->
            val id = row.getString("id")
            val ref = row.getString("ref")
            if (provider.isDefaultLocal) {
                val asset = state.modelAssets.firstOrNull { it.modelId == ref } ?: return@mapNotNull null
                ModelOptionChoice(asset.modelId, asset.modelId, "${asset.displayName} ${asset.qualityTier}",
                    modelChoiceStatusLabel(asset.downloadState, strings))
            } else {
                ModelOptionChoice(id, ref, modelDisplayName(id, provider.providerId))
            }
        }
        provider to options
    }.filter { it.second.isNotEmpty() }
}

/**
 * The core's default model for a drawing defaults tab, as the iPhone reads it
 * (`DrawOptionsCore.normalized`): the release's model with the model the
 * person chose before laid over it. The studio's model is that earlier choice;
 * no vision model is kept apart on Android, so an image tab gets the release's.
 */
internal fun coreDrawDefaultModel(state: InkuUiState, purpose: app.inku.mobile.ui.settings.DrawDefaultPurpose): String? =
    runCatching {
        val legacy = JSONObject()
        state.selectedModelId.takeIf { it.isNotBlank() }?.let { selected ->
            val provider = providerOfModelId(selected, state)
            legacy.put("stage1_provider", provider).put("stage1_model", selected.removePrefix("$provider:"))
        }
        val providers = JSONObject()
        state.providerSettings.forEach { provider ->
            providers.put(provider.providerId, JSONObject().put("models", org.json.JSONArray(
                parsePublishedModelIds(provider.publishedModelsJson).map { JSONObject().put("id", it.removePrefix("${provider.providerId}:")) })))
        }
        if (!providers.has("chatgpt")) {
            providers.put("chatgpt", JSONObject().put("models", org.json.JSONArray(
                state.chatGptPlan.publishedModels.map { JSONObject().put("id", it) })))
        }
        val answer = app.inku.mobile.data.catalogRequest("normalize_user", JSONObject()
            .put("settings", legacy)
            .put("color_ids", org.json.JSONArray(ColorCatalogs.all.map { it.id }))
            .put("providers", providers))
        val models = answer.getJSONObject("settings").getJSONObject("draw_defaults")
            .getJSONObject(purpose.key).getJSONObject("models")
        models.optString(if (purpose.isImageBased) "vision" else "stage1").takeIf { it.isNotBlank() }
    }.getOrNull()

/** The qualified ids a drawing default may draw with for [purpose]: the model sheet's cards. */
private fun drawDefaultChoiceIds(state: InkuUiState, purpose: String): Set<String> =
    drawDefaultModelGroups(state, purpose, stringsFor(state.uiLanguage))
        .flatMap { it.second }.mapTo(linkedSetOf()) { it.qualifiedId }

internal fun resolvedDrawDefaultModel(
    state: InkuUiState,
    purpose: app.inku.mobile.ui.settings.DrawDefaultPurpose,
): String? {
    val saved = state.drawDefaults.forPurpose(purpose).modelId
    if (purpose.isImageBased) {
        val available = app.inku.mobile.ui.phone.phoneUsableModels(state, purpose)
            .flatMap { it.models }.filter { it.ready }.map { it.id }
        if (saved in available) return saved
        if (saved.startsWith("chatgpt:")) return null
        return coreDrawDefaultModel(state, purpose)?.takeIf { it in available }
    }
    val chosen = saved.ifBlank { coreDrawDefaultModel(state, purpose).orEmpty() }
    return chosen.takeIf { it.isNotBlank() && it in drawDefaultChoiceIds(state, "llm") }
}

/** The drawing defaults' model row: the resolved model's name, or "Not set". */
@Composable
internal fun drawDefaultModelName(state: InkuUiState, purpose: app.inku.mobile.ui.settings.DrawDefaultPurpose): String {
    val resolved = remember(state.drawDefaults, state.selectedModelId, state.providerSettings, state.modelAssets,
        state.modelCatalog, state.providerModelCandidates, state.modelCatalogObservations, state.chatGptPlan, purpose) { resolvedDrawDefaultModel(state, purpose) }
    return resolved?.let { modelLabelFor(state, it) } ?: S.modelUnset
}

/**
 * The drawing defaults' model choice, in the form of the iPhone's
 * `BatchModelPickerView` (author 2026-11-27: "iphone版に寄せて"): a title and
 * close, the one purpose tab, a hint, the models of every service that can be
 * sent to as cards, and the chosen model beside Cancel and Confirm. A card only moves the draft;
 * Confirm saves it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun DrawDefaultModelPickerSheet(
    state: InkuUiState,
    purpose: String,
    initialModelId: String,
    onConfirm: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val strings = S
    val groups = remember(state.providerSettings, state.modelAssets, state.modelCatalog,
        state.modelCatalogObservations, state.chatGptPlan, purpose) {
        usableModelGroups(state, if (purpose == "vision") DrawDefaultPurpose.Image else DrawDefaultPurpose.Describe)
    }
    var draft by remember(initialModelId) { mutableStateOf(initialModelId) }
    val choices = groups.flatMap { it.second }
    val draftChoice = choices.firstOrNull { it.qualifiedId == draft }
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = androidx.compose.material3.rememberModalBottomSheetState(skipPartiallyExpanded = true),
    ) {
        Column(modifier = Modifier.fillMaxWidth().testTag("DrawDefaultModelPicker:$purpose")) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(S.modelSelection, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f))
                TextButton(onClick = onDismiss, modifier = Modifier.semantics { contentDescription = strings.close }) {
                    InkuIcon("btn-close")
                }
            }
            HorizontalDivider()
            Box(modifier = Modifier.fillMaxWidth().padding(horizontal = Dimens.spaceXl, vertical = Dimens.spaceM)) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(Dimens.radiusCard),
                    color = LocalInkuColors.current.activeRowTint,
                ) {
                    Text(S.modelSelection, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold,
                        textAlign = TextAlign.Center, modifier = Modifier.padding(Dimens.spaceM))
                }
            }
            HorizontalDivider()
            val hint = if (purpose == "vision") S.modelPickerVisionHint else S.modelPickerSingleHint
            if (groups.isEmpty()) {
                Column(modifier = Modifier.padding(Dimens.spaceL), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                    Text(hint, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text(S.modelPickerNoModels, style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            } else {
                Column(
                    modifier = Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState())
                        .padding(Dimens.spaceL),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
                ) {
                    Text(hint, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    groups.forEach { (provider, options) ->
                        Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                            Text(providerGroupLabel(provider, state.uiLanguage), style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            options.forEach { option ->
                                DrawDefaultModelCard(state, provider.providerId, option, purpose,
                                    selected = option.qualifiedId == draft, onSelect = { draft = option.qualifiedId })
                            }
                        }
                    }
                }
            }
            HorizontalDivider()
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Text(S.modelPickerSelected(draftChoice?.label ?: if (draft.isBlank()) S.modelUnset else modelLabelFor(state, draft)),
                    style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.weight(1f))
                TextButton(onClick = onDismiss) { Text(S.cancel) }
                Button(onClick = { onConfirm(draft) }, enabled = draftChoice != null) { Text(S.modelPickerConfirm) }
            }
        }
    }
}

/** One model in [DrawDefaultModelPickerSheet], as the iPhone's `modelCard`. */
@Composable
private fun DrawDefaultModelCard(
    state: InkuUiState,
    providerId: String,
    option: ModelOptionChoice,
    purpose: String,
    selected: Boolean,
    onSelect: () -> Unit,
) {
    val local = providerId == "local-litert-lm"
    val catalog = if (local) null else catalogModelFor(state, providerId, option.rawId)
    val selectable = catalog == null || !isModelUnselectable(catalog)
    Surface(
        modifier = Modifier.fillMaxWidth().clickable(enabled = selectable, onClick = onSelect)
            .semantics { this.selected = selected }
            .testTag("DrawDefaultModelOption:${option.qualifiedId}"),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = if (selected) LocalInkuColors.current.activeRowTint else MaterialTheme.colorScheme.surface,
        border = BorderStroke(
            if (selected) Dimens.selectedFrame else Dimens.hairline,
            if (selected) MaterialTheme.colorScheme.primary else LocalInkuColors.current.cardHairline,
        ),
    ) {
        Column(
            modifier = Modifier.padding(Dimens.spaceM).alpha(if (selectable) 1f else 0.55f),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        ) {
            Row(verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                Text(option.label, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium,
                    modifier = Modifier.weight(1f))
                if (selected) Text("✓", color = MaterialTheme.colorScheme.primary)
            }
            if (catalog != null) {
                ModelCatalogDetails(catalog, S)
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    ModelRecommendationStars(catalog, purpose)
                }
            }
            option.notes?.let {
                Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
private fun SettingsHeader(selectedPane: SettingsPane, viewModel: InkuViewModel) {
    val title = settingsPaneTitle(selectedPane)
    val subtitle = settingsPaneSubtitle(selectedPane)
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = Dimens.spaceXs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        MiniPill("‹", onClick = { viewModel.setSettingsPane(SettingsPane.Home) })
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
            SettingsHeadingTitle(selectedPane, title)
            Text(subtitle, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
internal fun WatermarkSettingsCard(state: InkuUiState, viewModel: InkuViewModel) {
    SettingsCard(
        title = S.watermarkTitle,
        sub = S.watermarkSubtitle,
        status = if (state.watermarkSettings.enabled) S.watermarkStatusOn else S.watermarkStatusOff,
    ) {
        val wm = state.watermarkSettings
        SettingCheckRow(
            checked = wm.enabled,
            text = S.watermarkEnabled,
            onCheckedChange = { viewModel.setWatermarkSettings(wm.copy(enabled = it)) },
        )
        if (wm.enabled) {
            SettingCheckRow(
                checked = wm.includeRenderHash,
                text = S.watermarkIncludeRenderHash,
                onCheckedChange = { viewModel.setWatermarkSettings(wm.copy(includeRenderHash = it)) },
            )
            SettingCheckRow(
                checked = wm.includeWorkId,
                text = S.watermarkIncludeWorkId,
                onCheckedChange = { viewModel.setWatermarkSettings(wm.copy(includeWorkId = it)) },
            )
            SettingCheckRow(
                checked = wm.includeCreatedAt,
                text = S.watermarkIncludeCreatedAt,
                onCheckedChange = { viewModel.setWatermarkSettings(wm.copy(includeCreatedAt = it)) },
            )
            SettingCheckRow(
                checked = wm.includeExportKind,
                text = S.watermarkIncludeExportKind,
                onCheckedChange = { viewModel.setWatermarkSettings(wm.copy(includeExportKind = it)) },
            )
            SettingCheckRow(
                checked = wm.visible,
                text = S.watermarkVisible,
                onCheckedChange = { viewModel.setWatermarkSettings(wm.copy(visible = it)) },
            )
            OutlinedTextField(
                value = wm.author,
                onValueChange = { viewModel.setWatermarkSettings(wm.copy(author = it.take(120))) },
                label = { Text(S.watermarkAuthorLabel) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
internal fun TextSizeSettingsCard(state: InkuUiState, viewModel: InkuViewModel) {
    SettingsCard(S.settingsTextSizeTitle, S.settingsTextSizeSubtitle, "${(state.uiTextScale * 100).toInt()}%") {
        val scaleIndex = UI_TEXT_SCALE_CHOICES.indexOfFirst { it == state.uiTextScale }.coerceAtLeast(0)
        Slider(
            value = scaleIndex.toFloat(),
            onValueChange = { raw ->
                val idx = raw.roundToInt().coerceIn(0, UI_TEXT_SCALE_CHOICES.lastIndex)
                viewModel.setUiTextScale(UI_TEXT_SCALE_CHOICES[idx])
            },
            valueRange = 0f..UI_TEXT_SCALE_CHOICES.lastIndex.toFloat(),
            steps = (UI_TEXT_SCALE_CHOICES.size - 2).coerceAtLeast(0),
            modifier = Modifier.fillMaxWidth(),
        )
        WrapRow {
            UI_TEXT_SCALE_CHOICES.forEach { scale ->
                ChipButton(
                    "${(scale * 100).toInt()}%",
                    selected = state.uiTextScale == scale,
                    onClick = { viewModel.setUiTextScale(scale) },
                )
            }
        }
        Text(S.settingsTextSizeSample, style = MaterialTheme.typography.bodyLarge)
    }
}

@Composable
internal fun VersionInfoPanel(viewModel: InkuViewModel, modifier: Modifier = Modifier,
    header: @Composable () -> Unit = { SettingsHeader(SettingsPane.Version, viewModel) }) {
    val renderEngineIdentity = remember {
        "${NativeRenderBridge.renderEngineId()} ${NativeRenderBridge.renderEngineVersion()}"
    }
    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
    ) {
        header()
        SettingsCard("inku Android", S.application, BuildConfig.VERSION_NAME) {
            VersionInfoRow("versionName", BuildConfig.VERSION_NAME)
            VersionInfoRow("versionCode", BuildConfig.VERSION_CODE.toString())
            VersionInfoRow("build number", BuildConfig.BUILD_NUMBER.toString())
            VersionInfoRow("build type", BuildConfig.BUILD_TYPE)
            VersionInfoRow("applicationId", BuildConfig.APPLICATION_ID)
            VersionInfoRow("render engine", renderEngineIdentity)
            VersionInfoRow(S.appInfoOnpuEngine, NativeRenderBridge.onpuEngineVersion(), S.appInfoHintOnpuEngine)
            VersionInfoRow("canvas schema", CanvasAspects.REGISTRY_SCHEMA)
            VersionInfoRow("platform", "Android API ${android.os.Build.VERSION.SDK_INT}")
        }
        val context = LocalContext.current
        val ddl3dRegistered = remember(context) { ddl3dRegistration(context) }
        var noticesOpen by remember { mutableStateOf(false) }
        ddl3dRegistered?.let { registered ->
            SettingsCard(S.ddl3dTitle, S.ddl3dNotices, registered.build) {
                SecondarySmallButton(S.ddl3dNotices, onClick = { noticesOpen = true })
            }
            if (noticesOpen) Ddl3DNoticesDialog(registered, onDismiss = { noticesOpen = false })
        }
        AboutInkuExtendedSections()
    }
}

@Composable
private fun VersionInfoRow(label: String, value: String, hint: String? = null) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.Top,
    ) {
        if (hint != null) {
            InkuTooltip(hint) {
                Text(label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        } else {
            Text(label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Text(
            value,
            modifier = Modifier.padding(start = Dimens.spaceL).weight(1f),
            style = MaterialTheme.typography.bodySmall,
            textAlign = TextAlign.End,
        )
    }
}

@Composable
internal fun ChatGptSettingsPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier,
    header: @Composable () -> Unit = { SettingsHeader(SettingsPane.ChatGpt, viewModel) }) {
    val context = LocalContext.current
    val plan = state.chatGptPlan
    var confirmingSignOut by remember { mutableStateOf(false) }
    // One connection per device, and one action for its state: the core's
    // `sign_in_connection_view` (2026-11-14, the author: "複数登録ある前提がいらない").
    // The status line is read from it every time; nothing from an earlier action is kept.
    val view = plan.connection
    val label = view?.optStringOrNull("label")
    Column(
        modifier = modifier.testTag("ChatGPTPlanSettings").verticalScroll(rememberScrollState()).padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
    ) {
        header()
        SettingsCard(S.chatGptPlan, S.chatGptPlanDescription, view?.optStringOrNull("status")?.let { chatGptStatusText(it, S) }.orEmpty()) {
            label?.let { Text(it, style = MaterialTheme.typography.bodyMedium) }
            if (plan.pending) Text(S.chatGptPending, style = MaterialTheme.typography.bodyMedium)
            view?.optJSONObject("primary")?.let { action ->
                val enabled = action.optBoolean("enabled")
                when (action.getString("action")) {
                    "sign_in" -> PrimarySmallButton(S.chatGptContinue, onClick = { viewModel.authorizeChatGpt() }, enabled = enabled)
                    "grant_plan" -> PrimarySmallButton(S.chatGptEnablePlan, onClick = { viewModel.authorizeChatGpt(consent = true) }, enabled = enabled)
                    "new_sign_in" -> PrimarySmallButton(S.chatGptNewSignIn, onClick = { viewModel.authorizeChatGpt(newRegistration = true) }, enabled = enabled)
                    "retry" -> PrimarySmallButton(S.chatGptRetry, onClick = viewModel::retryChatGptQuota, enabled = enabled)
                }
            }
            // While Chrome is signing in. Android cannot open the same page again, so only cancel comes.
            view.rows("attempt_actions").filter { it.getString("action") == "cancel" }.forEach { action ->
                SecondarySmallButton(S.cancel, onClick = viewModel::cancelChatGptAuthorization, enabled = action.optBoolean("enabled"))
            }
            if (view?.optBoolean("guide") == true) {
                Text(S.chatGptModelSettingsGuide, style = MaterialTheme.typography.bodyMedium)
                SecondarySmallButton(S.chatGptOpenModels, icon = "drawing-model", onClick = { viewModel.setSettingsPane(SettingsPane.Models) })
            }
            view?.optJSONObject("manage_usage")?.let { usage ->
                TextButton(onClick = { if (!openChatGptBrowser(context, usage.getString("url"))) viewModel.chatGptBrowserUnavailable() },
                    contentPadding = PaddingValues(0.dp)) { Text(S.chatGptManageUsage, style = MaterialTheme.typography.labelMedium) }
            }
        }
        // Ending the connection, apart from the action above and asked first: it revokes and
        // drops the tokens, and keeps the registration, so the next sign-in uses the same one.
        val signOut = view?.optJSONObject("sign_out")
        val notice = view?.optStringOrNull("notice")
        if (signOut != null || notice != null) {
            Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM), modifier = Modifier.padding(top = Dimens.spaceL)) {
                notice?.let { Text(chatGptNoticeText(it, S), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                signOut?.let { action ->
                    TextButton(onClick = { if (action.optBoolean("confirm")) confirmingSignOut = true else viewModel.signOutChatGpt() },
                        enabled = action.optBoolean("enabled"), contentPadding = PaddingValues(0.dp)) {
                        IconBeside("btn-unlink", tint = MaterialTheme.colorScheme.error) {
                            Text(S.chatGptSignOut, color = MaterialTheme.colorScheme.error)
                        }
                    }
                }
            }
        }
    }
    if (confirmingSignOut) {
        AlertDialog(
            onDismissRequest = { confirmingSignOut = false },
            title = { Text(S.chatGptSignOut) },
            text = { Text(S.chatGptSignOutBody) },
            confirmButton = {
                TextButton(onClick = {
                    confirmingSignOut = false
                    viewModel.signOutChatGpt()
                }) { Text(S.chatGptSignOutConfirm) }
            },
            dismissButton = { TextButton(onClick = { confirmingSignOut = false }) { Text(S.cancel) } },
        )
    }
}

/** The core's `notice` beside sign-out. */
private fun chatGptNoticeText(key: String, strings: InkuStrings): String = when (key) {
    "chatgpt_disconnect_in_settings" -> strings.chatGptDisconnectInSettings
    else -> chatGptStatusText(key, strings)
}

/** A code the core answers as a status (Web `chatgptStatus`): a registration's state or the last failure. */
private fun chatGptStatusText(code: String, strings: InkuStrings): String = when (code) {
    "chatgpt_connected" -> strings.chatGptConnected
    "chatgpt_signed_out" -> strings.chatGptNotConnected
    "chatgpt_exported" -> strings.chatGptExported
    "chatgpt_scope_required" -> strings.chatGptScopeRequiredStatus
    "chatgpt_revocation_unconfirmed" -> strings.chatGptRevocationUnconfirmed
    "chatgpt_account_changed" -> strings.chatGptAccountChanged
    else -> strings.chatGptError(code)
}

/** A card's status in model settings: the connection's status (core `sign_in_connection_view`). */
private fun chatGptCardStatus(plan: app.inku.mobile.llm.ChatGptPlanView, strings: InkuStrings): String =
    plan.connection?.optStringOrNull("status")?.let { chatGptStatusText(it, strings) }.orEmpty()

private fun JSONObject?.rows(key: String): List<JSONObject> =
    this?.optJSONArray(key)?.let { array -> (0 until array.length()).map(array::getJSONObject) }.orEmpty()

private fun JSONObject.optStringOrNull(key: String): String? = if (isNull(key)) null else optString(key).takeIf(String::isNotEmpty)

/**
 * The status beside a ChatGPT model while drawing: the core's `status` as the other hosts word it
 * (I-738). A failure is the status itself (the core answers its code), so one line, as macOS shows
 * only the failure's text (`AppModel.swift` `receive(_ diagnostic:)`, `DrawingFailureMessage.swift`).
 */
/** Whether the model selection can be opened: the core's `model_choice` (the plan is usable, or the usage limit was reached on a registration allowed the plan). */
internal fun chatGptModelChoice(plan: app.inku.mobile.llm.ChatGptPlanView): Boolean =
    plan.connection?.optBoolean("model_choice") == true

/** Explicit Chrome launch, without logging the authorization URL. */
private fun openChatGptBrowser(context: Context, url: String): Boolean = try {
    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).setPackage("com.android.chrome").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    true
} catch (_: Exception) { false }

@Composable
private fun ChatGptModelCard(state: InkuUiState, viewModel: InkuViewModel) {
    val plan = state.chatGptPlan
    val session = plan.activeSession
    val provider = state.providerSettings.firstOrNull { it.providerId == "chatgpt" } ?: return
    var picker by remember(session) { mutableStateOf(false) }
    SettingsCard(S.chatGptPlan, plan.active?.label.orEmpty(), chatGptCardStatus(plan, S)) {
        // As the other services: the model selection first, the account below.
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(S.publishedModels, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(S.modelPublishedCount(plan.publishedModels.size), style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Bold)
            }
            PrimarySmallButton(S.modelSelection, onClick = { picker = true }, enabled = session != null && chatGptModelChoice(plan))
        }
        if (plan.publishedModels.isEmpty()) Text(S.noPublishedModels, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        else WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
            plan.publishedModels.forEach { id -> PublishedModelChip(plan.models?.firstOrNull { it.id == id }?.label ?: id) }
        }
        HorizontalDivider(color = LocalInkuColors.current.cardHairline)
        TextButton(onClick = { viewModel.setSettingsPane(SettingsPane.ChatGpt) }, contentPadding = PaddingValues(0.dp)) {
            Text("${S.chatGptPlan} ▸", style = MaterialTheme.typography.labelMedium)
        }
    }
    if (picker && session != null) {
        ProviderModelPickerDialog(
            state = state,
            provider = provider.copy(displayName = S.chatGptPlan),
            candidateModelIds = plan.models?.map { it.id }, selectedModels = plan.publishedModels,
            candidateLabels = plan.models?.associate { it.id to it.label }.orEmpty(),
            onDismiss = { picker = false }, onFetchModels = { viewModel.fetchProviderModels("chatgpt") },
            fetchState = state.providerModelFetchStates["chatgpt"],
            publication = remember(plan, state.modelCatalogObservations) { chatGptPublication(state) },
            onSave = { models ->
                picker = false
                viewModel.publishChatGptModels(session, models)
            },
        )
    }
}

@Composable
internal fun ModelSettingsPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier,
    /** The phone's page has a bar of its own and passes nothing. */
    header: @Composable () -> Unit = { SettingsHeader(state.settingsPane, viewModel) }) {
    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
    ) {
        header()

        Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceL)) {
            // A deleted built-in service stays in the table switched off (see
            // `InkuRepository.deleteProvider`); it is not listed. The on-device
            // LiteRT models come last, after the services and the add button
            // (the author, 2026-10-26).
            val listed = state.providerSettings.filter { it.isEnabled || it.isDefaultLocal || (it.providerId == "chatgpt" && state.chatGptPlan.active != null) }
            @Composable
            fun card(provider: app.inku.mobile.data.db.ProviderSettingEntity) {
                if (provider.providerId == "chatgpt") {
                    ChatGptModelCard(state, viewModel)
                } else {
                ProviderConnectionCard(
                    state = state,
                    provider = provider,
                    candidateModelIds = state.providerModelCandidates[provider.providerId],
                    modelAssets = state.modelAssets,
                    onSave = viewModel::saveProviderSetting,
                    onClearApiKey = { viewModel.clearProviderApiKey(provider.providerId) },
                    onDelete = { viewModel.deleteProvider(provider.providerId) },
                    onFetchModels = { viewModel.fetchProviderModels(provider.providerId) },
                    onAcceptModelLicense = viewModel::acceptModelLicense,
                    onDownloadModel = viewModel::downloadModel,
                    onRedownloadModel = viewModel::redownloadModel,
                    statusMessage = state.message,
                    fetchState = state.providerModelFetchStates[provider.providerId],
                )
                }
            }
            // Sign in with ChatGPT comes first of all, signed in or not
            // (2026-11-14): the core's `provider_groups` order, and the
            // card that starts the sign-in at the same place.
            if (state.chatGptPlan.active == null) {
                SettingsCard(S.chatGptPlan, S.chatGptConnectionSubtitle, chatGptCardStatus(state.chatGptPlan, S)) {
                    SecondarySmallButton(S.chatGptContinue, onClick = { viewModel.setSettingsPane(SettingsPane.ChatGpt) })
                }
            }
            app.inku.mobile.data.SignInServices.order(listed.filterNot { it.isDefaultLocal }.distinctBy { it.providerId }) { it.providerId }
                .forEach { card(it) }
            AddProviderCard(onAdd = viewModel::saveProviderSetting)
            listed.filter { it.isDefaultLocal }.forEach { card(it) }
        }
    }
}

@Composable
private fun ProviderConnectionCard(
    state: InkuUiState,
    provider: app.inku.mobile.data.db.ProviderSettingEntity,
    candidateModelIds: List<String>?,
    modelAssets: List<app.inku.mobile.data.db.ModelAssetEntity>,
    onSave: (String, String, String, String, String, String, (String?) -> Unit) -> Unit,
    onClearApiKey: () -> Unit,
    onDelete: () -> Unit,
    onFetchModels: () -> Unit,
    onAcceptModelLicense: (String) -> Unit,
    onDownloadModel: (String) -> Unit,
    onRedownloadModel: (String) -> Unit,
    statusMessage: String?,
    fetchState: ProviderModelFetchState?,
) {
    val requiresKey = app.inku.mobile.llm.requiresApiKey(provider.providerId)
    val keySet = !provider.encryptedApiKey.isNullOrBlank()
    var displayName by remember(provider.providerId, provider.displayName) { mutableStateOf(provider.displayName) }
    val kind = provider.kind
    var baseUrl by remember(provider.providerId, provider.baseUrl) { mutableStateOf(provider.baseUrl.orEmpty()) }
    var apiKey by remember(provider.providerId, provider.encryptedApiKey) { mutableStateOf("") }
    var editNameOpen by remember(provider.providerId) { mutableStateOf(false) }
    var editBaseUrlOpen by remember(provider.providerId) { mutableStateOf(false) }
    var editApiKeyOpen by remember(provider.providerId) { mutableStateOf(false) }
    var modelPickerOpen by remember(provider.providerId) { mutableStateOf(false) }
    var confirmClearKey by remember(provider.providerId) { mutableStateOf(false) }
    var confirmDeleteService by remember(provider.providerId) { mutableStateOf(false) }
    // The fields show the saved values; a refused save leaves them as they
    // were and says why here, instead of showing a value that was not kept.
    var saveError by remember(provider.providerId) { mutableStateOf<String?>(null) }
    fun save(name: String, url: String, key: String, models: String) {
        saveError = null
        onSave(provider.providerId, name, kind, url, key, models) { error -> saveError = error }
    }
    val publishedModels = remember(provider.providerId, provider.publishedModelsJson) {
        parsePublishedModelIds(provider.publishedModelsJson).joinToString("\n")
    }
    val publishedModelIds = remember(provider.providerId, provider.publishedModelsJson) {
        parsePublishedModelIds(provider.publishedModelsJson)
    }
    val apiKeyState = if (keySet) S.apiKeySetAlready else S.apiKeyUnset
    // Web's `model-connection-details`: the URL, key and deletion are set once
    // and folded below the model selection, which is what is used day to day.
    var connectionOpen by remember(provider.providerId) { mutableStateOf(false) }
    SettingsCard(
        provider.displayName,
        // Web's provider choice meta: the key state is read without opening the fold.
        if (provider.isDefaultLocal) "Service ID: ${provider.providerId}" else "Service ID: ${provider.providerId} · $apiKeyState",
        "",
        titleAction = {
            SecondarySmallButton(text = S.change, onClick = { editNameOpen = true })
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM), modifier = Modifier.testTag("ProviderCard:${provider.providerId}")) {
            saveError?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.labelSmall) }
            Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(S.publishedModels, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Text(S.modelPublishedCount(publishedModelIds.size), style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Bold)
                    }
                    PrimarySmallButton(text = S.modelSelection, onClick = { modelPickerOpen = true },
                        modifier = Modifier.testTag("ProviderModelSelect:${provider.providerId}"))
                }
                if (publishedModelIds.isEmpty()) {
                    Text(S.noPublishedModels, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                } else {
                    WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
                        publishedModelIds.forEach { modelId ->
                            PublishedModelChip(modelDisplayName(modelId, provider.providerId))
                        }
                    }
                }
            }
            // The on-device service has no URL or key to set, and cannot be deleted.
            if (!provider.isDefaultLocal) {
                HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                TextButton(onClick = { connectionOpen = !connectionOpen }, contentPadding = PaddingValues(0.dp),
                    modifier = Modifier.testTag("ProviderConnection:${provider.providerId}")) {
                    Text("${S.connectionSettings} ${if (connectionOpen) "▾" else "▸"}", style = MaterialTheme.typography.labelMedium)
                }
            }
            if (connectionOpen && !provider.isDefaultLocal) {
                ModelSettingValueRow(
                    label = "Base URL",
                    value = baseUrl.ifBlank { provider.baseUrl ?: "-" },
                    action = S.edit,
                    onAction = { editBaseUrlOpen = true },
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(S.apiKey, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), verticalAlignment = Alignment.CenterVertically) {
                            Text(apiKeyState, style = MaterialTheme.typography.bodySmall)
                            // Only where a key is optional; a cloud service always needs one.
                            if (!keySet && !requiresKey) Text(S.apiKeyLocalNote, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                    SecondarySmallButton(
                        text = if (keySet) S.delete else S.add,
                        onClick = {
                            if (keySet) confirmClearKey = true else editApiKeyOpen = true
                        },
                    )
                }
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    OutlinedButton(
                        onClick = { confirmDeleteService = true },
                        modifier = Modifier.height(Dimens.controlSizeSmall),
                        shape = RoundedCornerShape(Dimens.radiusCard),
                        contentPadding = PaddingValues(horizontal = Dimens.spaceM, vertical = 0.dp),
                    ) {
                        Text(S.serviceDeleteTitle, style = MaterialTheme.typography.labelSmall, maxLines = 1)
                    }
                }
            }
        }
    }
    if (editNameOpen) {
        TextEditDialog(
            title = S.serviceNameChange,
            label = S.serviceName,
            initialValue = displayName,
            onDismiss = { editNameOpen = false },
            onSave = { value ->
                editNameOpen = false
                save(value, baseUrl, "", publishedModels)
            },
        )
    }
    if (editBaseUrlOpen) {
        TextEditDialog(
            title = S.baseUrlChange,
            label = "Base URL",
            initialValue = baseUrl,
            keyboardOptions = UrlKeyboardOptions,
            onDismiss = { editBaseUrlOpen = false },
            onSave = { value ->
                editBaseUrlOpen = false
                save(displayName, value, "", publishedModels)
            },
        )
    }
    if (editApiKeyOpen) {
        TextEditDialog(
            title = S.apiKeySet,
            label = S.newApiKey,
            initialValue = apiKey,
            secret = true,
            onDismiss = { editApiKeyOpen = false },
            onSave = { value ->
                apiKey = value
                editApiKeyOpen = false
                if (apiKey.isNotBlank()) {
                    save(displayName, baseUrl, apiKey, publishedModels)
                    apiKey = ""
                }
            },
        )
    }
    if (modelPickerOpen) {
        if (provider.isDefaultLocal) {
            LocalModelManagementDialog(
                provider = provider,
                modelAssets = modelAssets,
                selectedModels = publishedModelIds,
                onDismiss = { modelPickerOpen = false },
                onAcceptModelLicense = onAcceptModelLicense,
                onDownloadModel = onDownloadModel,
                onRedownloadModel = onRedownloadModel,
                statusMessage = statusMessage,
                onSave = { selected ->
                    modelPickerOpen = false
                    save(displayName, baseUrl, "", selected.joinToString("\n"))
                },
            )
        } else {
            ProviderModelPickerDialog(
                state = state,
                provider = provider,
                candidateModelIds = candidateModelIds,
                selectedModels = publishedModelIds,
                onDismiss = { modelPickerOpen = false },
                onFetchModels = onFetchModels,
                fetchState = fetchState,
                onSave = { selected ->
                    modelPickerOpen = false
                    save(displayName, baseUrl, "", selected.joinToString("\n"))
                },
            )
        }
    }
    if (confirmClearKey) {
        AlertDialog(
            onDismissRequest = { confirmClearKey = false },
            title = { Text(S.apiKeyDelete) },
            text = { Text(S.apiKeyDeleteBody(provider.displayName)) },
            confirmButton = {
                TextButton(onClick = {
                    confirmClearKey = false
                    onClearApiKey()
                }) { Text(S.delete) }
            },
            dismissButton = { TextButton(onClick = { confirmClearKey = false }) { Text(S.cancel) } },
        )
    }
    if (confirmDeleteService) {
        AlertDialog(
            onDismissRequest = { confirmDeleteService = false },
            title = { Text(S.serviceDeleteAction) },
            text = { Text(S.serviceDeleteBody(provider.displayName)) },
            confirmButton = {
                TextButton(onClick = {
                    confirmDeleteService = false
                    onDelete()
                }) { Text(S.delete) }
            },
            dismissButton = { TextButton(onClick = { confirmDeleteService = false }) { Text(S.cancel) } },
        )
    }
}

@Composable
private fun ModelSettingValueRow(label: String, value: String, action: String, onAction: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(value.ifBlank { "-" }, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        SecondarySmallButton(text = action, onClick = onAction)
    }
}

@Composable
private fun PublishedModelChip(label: String) {
    Surface(
        color = LocalInkuColors.current.chipSurface,
        shape = RoundedCornerShape(100),
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
        modifier = Modifier.widthIn(max = Dimens.publishedChipMaxWidth),
    ) {
        Text(
            label,
            modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
            style = MaterialTheme.typography.labelSmall,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun TextEditDialog(
    title: String,
    label: String,
    initialValue: String,
    onDismiss: () -> Unit,
    onSave: (String) -> Unit,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    secret: Boolean = false,
) {
    var value by remember(title, initialValue) { mutableStateOf(initialValue) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            ImeAwareOutlinedTextField(
                value = value,
                onValueChange = { value = it },
                label = label,
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
                keyboardOptions = if (secret) SecretKeyboardOptions else keyboardOptions,
                visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
            )
        },
        confirmButton = {
            TextButton(onClick = { onSave(value.trim()) }) { IconBeside("btn-save") { Text(S.save) } }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(S.cancel) }
        },
    )
}

@Composable
private fun ProviderModelPickerDialog(
    state: InkuUiState,
    provider: app.inku.mobile.data.db.ProviderSettingEntity,
    candidateModelIds: List<String>?,
    selectedModels: List<String>,
    onDismiss: () -> Unit,
    onFetchModels: () -> Unit,
    fetchState: ProviderModelFetchState?,
    candidateLabels: Map<String, String> = emptyMap(),
    /**
     * A sign-in service's `chatgpt_publication`. With it, the rows are its
     * models and the draft, what may be pressed and the saved body are the
     * core's `sign_in_publication_draft` (Web's picker, 2026-11-14 step 2).
     */
    publication: JSONObject? = null,
    onSave: (List<String>) -> Unit,
) {
    var search by remember(provider.providerId) { mutableStateOf("") }
    val normalizedSelection = selectedModels.map { app.inku.mobile.data.ModelCatalog.rawId(provider.providerId, it) }.toSet()
    var selected by remember(provider.providerId, provider.publishedModelsJson) { mutableStateOf(normalizedSelection) }
    val catalog = state.modelCatalog
    val observation = state.modelCatalogObservations[provider.providerId]
    val publicationKey = publication?.toString()
    var draft by remember(provider.providerId, publicationKey) { mutableStateOf<JSONObject?>(null) }
    fun draftAnswer(edit: JSONObject?): JSONObject? = publication?.let {
        app.inku.mobile.data.catalogRequest("sign_in_publication_draft", JSONObject().put("service", provider.providerId)
            .put("publication", it).put("draft", draft ?: JSONObject.NULL).put("edit", edit ?: JSONObject.NULL))
    }
    val shownDraft = remember(publicationKey, draft?.toString()) { draftAnswer(null) }
    val draftRows = shownDraft.rows("rows")
    fun editDraft(edit: JSONObject) { draft = draftAnswer(edit)?.getJSONObject("draft") }
    // Resolved once per list, not on every keystroke in the search field.
    val candidateModels = remember(catalog, provider.providerId, candidateModelIds, observation, normalizedSelection, publicationKey) {
        if (publication != null) publication.rows("models").map { catalog.classify(it) }
        else (catalog.defaults(provider.providerId) + catalog.ids(provider.providerId) + candidateModelIds.orEmpty() + observation?.seen.orEmpty() + normalizedSelection)
            .map { app.inku.mobile.data.ModelCatalog.rawId(provider.providerId, it) }.distinct()
            .map { catalog.resolve(provider.providerId, it, candidateModelIds?.toSet()) }
    }
    val offeredForSelection = if (provider.providerId == "chatgpt") candidateModelIds.orEmpty().toSet() else null
    val candidateIds = candidateModels.filter { it.publishable && (offeredForSelection == null || it.id in offeredForSelection) }.map { it.id }.toSet()
    val chosen: Set<String> = if (shownDraft != null) draftRows.filter { it.optBoolean("selected") }.mapTo(linkedSetOf()) { it.getString("id") }
        else selected
    val selectionChanged = if (shownDraft != null) shownDraft.optBoolean("dirty")
        else selected != normalizedSelection
    val fetching = fetchState?.loading == true
    val english = S.code == "en"
    val searchTexts = remember(candidateModels, candidateLabels, english) {
        candidateModels.associate { model ->
            model.id to listOf(model.id, candidateLabels[model.id] ?: model.name, model.record.toString())
                .plus(model.labels.map { it.name(english) }).joinToString("\u0000").lowercase()
        }
    }
    val filtered = remember(candidateModels, searchTexts, search) {
        val query = search.trim().lowercase()
        if (query.isBlank()) candidateModels else candidateModels.filter { searchTexts[it.id].orEmpty().contains(query) }
    }
    // Web's `model-picker-dialog`: nearly the whole screen, as the list is what
    // the dialog is for (the author, 2026-10-26: "もっと大きく").
    Dialog(onDismissRequest = onDismiss, properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Surface(
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
            // As in the add dialog: the search field brings up the keyboard, and
            // the list gives way to it instead of the save button going under it.
            modifier = Modifier.fillMaxWidth(0.96f).fillMaxHeight(0.94f).imePadding().testTag("ProviderModelPicker"),
        ) {
            Column(
                modifier = Modifier.fillMaxSize().padding(Dimens.spaceL),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(provider.displayName, style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f),
                        maxLines = 1, overflow = TextOverflow.Ellipsis)
                    TextButton(onClick = onDismiss) { Text(S.close) }
                }
                ImeAwareOutlinedTextField(
                    value = search,
                    onValueChange = { search = it },
                    label = S.modelSearch,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), modifier = Modifier.fillMaxWidth()) {
                    ModelPickerActionButton(
                        text = S.modelListFetch,
                        onClick = onFetchModels,
                        enabled = !fetching && !selectionChanged,
                        modifier = Modifier.weight(1.5f),
                    )
                    ModelPickerActionButton(text = S.selectAll, onClick = {
                        if (shownDraft != null) editDraft(JSONObject().put("kind", "select_all").put("selected", true).put("ids", JSONArray(filtered.map { it.id })))
                        else selected = filtered.filter { it.id in candidateIds }.map { it.id }.toSet()
                    }, modifier = Modifier.weight(1f), enabled = !fetching)
                    ModelPickerActionButton(text = S.selectNone, onClick = {
                        if (shownDraft != null) editDraft(JSONObject().put("kind", "select_all").put("selected", false).put("ids", JSONArray(candidateModels.map { it.id })))
                        else selected = emptySet()
                    }, modifier = Modifier.weight(1f), enabled = !fetching)
                }
                Text(S.modelPickerCount(filtered.size, candidateModels.size), style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                ModelCatalogRows(catalog, filtered, chosen, S,
                    onSelect = { id, checked ->
                        if (shownDraft != null) {
                            editDraft(JSONObject().put("kind", "toggle_model").put("id", id).put("selected", checked))
                            return@ModelCatalogRows
                        }
                        selected = if (checked) selected + id else selected - id
                    },
                    modifier = Modifier.fillMaxWidth().weight(1f), enabled = !fetching, names = candidateLabels,
                    offeredForSelection = offeredForSelection,
                    providerId = provider.providerId)
                fetchState?.let {
                    Text(
                        it.message,
                        style = MaterialTheme.typography.labelSmall,
                        color = if (it.failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                if (selectionChanged) {
                    Text(S.modelListFetchSaveFirst, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                // Web's `model-picker-footer`: how many would be published, whether it changed, then cancel and save.
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                    Column(Modifier.weight(1f)) {
                        val saveBody = shownDraft?.getJSONObject("save")
                        Text(S.modelPublishedCount(saveBody?.getJSONArray("published_models")?.length() ?: selected.count { it in candidateIds }),
                            style = MaterialTheme.typography.labelMedium)
                        if (selectionChanged) Text(S.modelDraftChanges, style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
                    }
                    TextButton(onClick = onDismiss) { Text(S.cancel) }
                    PrimarySmallButton(text = S.save, icon = "btn-save", onClick = {
                    onSave(shownDraft?.let(::publishedModelIds) ?: selected.filter { it in candidateIds })
                    }, enabled = !fetching && shownDraft?.optBoolean("can_save") != false)
                }
            }
        }
    }
}

@Composable
private fun LocalModelManagementDialog(
    provider: app.inku.mobile.data.db.ProviderSettingEntity,
    modelAssets: List<app.inku.mobile.data.db.ModelAssetEntity>,
    selectedModels: List<String>,
    onDismiss: () -> Unit,
    onAcceptModelLicense: (String) -> Unit,
    onDownloadModel: (String) -> Unit,
    onRedownloadModel: (String) -> Unit,
    statusMessage: String?,
    onSave: (List<String>) -> Unit,
) {
    var selected by remember(provider.providerId, selectedModels) { mutableStateOf(selectedModels.toSet()) }
    val assetIds = modelAssets.map { it.modelId }.toSet()
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth(0.94f)
                .heightIn(max = Dimens.localModelDialogMaxHeight),
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
            tonalElevation = Dimens.spaceM,
        ) {
            Column(
                modifier = Modifier.padding(Dimens.spaceL),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("LiteRT-LM", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Medium)
                        Text(S.localModels, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                        ModelPickerActionButton(text = S.selectAll, onClick = { selected = assetIds }, modifier = Modifier.width(Dimens.modelActionWidth))
                        ModelPickerActionButton(text = S.selectNone, onClick = { selected = emptySet() }, modifier = Modifier.width(Dimens.modelActionWidth))
                    }
                }

                Column(
                    modifier = Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    modelAssets.forEach { asset ->
                        LocalModelAssetRow(
                            asset = asset,
                            checked = selected.contains(asset.modelId),
                            onCheckedChange = { checked ->
                                selected = if (checked) selected + asset.modelId else selected - asset.modelId
                            },
                            onAcceptModelLicense = { onAcceptModelLicense(asset.modelId) },
                            onDownloadModel = { onDownloadModel(asset.modelId) },
                            onRedownloadModel = { onRedownloadModel(asset.modelId) },
                        )
                    }
                }

                statusMessage?.takeIf { it.contains(S.model) || it.contains("Gemma") || it.contains("LiteRT") }?.let {
                    Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(onClick = onDismiss) { Text(S.cancel) }
                    TextButton(onClick = { onSave(selected.filter { it in assetIds }) }) { IconBeside("btn-save") { Text(S.save) } }
                }
            }
        }
    }
}

@Composable
private fun LocalModelAssetRow(
    asset: app.inku.mobile.data.db.ModelAssetEntity,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    onAcceptModelLicense: () -> Unit,
    onDownloadModel: () -> Unit,
    onRedownloadModel: () -> Unit,
) {
    val isReady = asset.downloadState == "ready"
    val isBusy = asset.downloadState in setOf("queued", "connecting", "downloading", "verifying")
    val progressValue = if (asset.bytesTotal != null && asset.bytesTotal > 0L) {
        (asset.bytesDownloaded.toFloat() / asset.bytesTotal.toFloat()).coerceIn(0f, 1f)
    } else {
        null
    }
    val progress = if (asset.bytesTotal != null && asset.bytesTotal > 0L) {
        val percent = (asset.bytesDownloaded * 100.0 / asset.bytesTotal).coerceIn(0.0, 100.0)
        " ${"%.1f".format(percent)}%"
    } else {
        ""
    }
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
    ) {
        Column(
            modifier = Modifier.padding(Dimens.spaceM),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Checkbox(checked = checked, onCheckedChange = onCheckedChange)
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                    Text(asset.displayName, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(asset.qualityTier, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                }
                StatusPill(modelStatusLabel(asset.downloadState), modelStatusColor(asset.downloadState))
            }
            progressValue?.let {
                LinearProgressIndicator(
                    progress = { it },
                    modifier = Modifier.fillMaxWidth().height(Dimens.spaceXs),
                    color = if (isReady) MaterialTheme.colorScheme.secondary else MaterialTheme.colorScheme.primary,
                    trackColor = LocalInkuColors.current.progressTrack,
                )
            }
            Text(
                S.downloadStateOf(modelStatusLabel(asset.downloadState), progress),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                when {
                    asset.licenseAcceptedAt == null -> {
                        SecondarySmallButton(text = S.licenseAccept, onClick = onAcceptModelLicense)
                    }
                    isReady -> {
                        SecondarySmallButton(text = S.downloadAgain, onClick = onRedownloadModel, enabled = !isBusy)
                    }
                    else -> {
                        SecondarySmallButton(text = S.downloadAgain, onClick = onRedownloadModel, enabled = !isBusy)
                        Spacer(modifier = Modifier.width(Dimens.spaceM))
                        PrimarySmallButton(text = if (isBusy) S.downloading else S.download, onClick = onDownloadModel, enabled = !isBusy)
                    }
                }
            }
        }
    }
}

@Composable
private fun ModelPickerActionButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) {
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.height(Dimens.buttonHeightSmall),
        shape = RoundedCornerShape(Dimens.radiusCard),
        contentPadding = PaddingValues(horizontal = Dimens.spaceXs, vertical = 0.dp),
    ) {
        Text(text, maxLines = 1, overflow = TextOverflow.Clip, fontSize = TypeScale.labelTiny * LocalUiTextScale.current)
    }
}

@Composable
private fun AddProviderCard(
    onAdd: (String, String, String, String, String, String, (String?) -> Unit) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    var providerId by remember { mutableStateOf("") }
    var displayName by remember { mutableStateOf("") }
    var kind by remember { mutableStateOf("openai-compatible") }
    var baseUrl by remember { mutableStateOf("") }
    var apiKey by remember { mutableStateOf("") }
    var adding by remember { mutableStateOf(false) }
    var addError by remember { mutableStateOf<String?>(null) }
    // Closing forgets what was typed, the key above all: it would otherwise
    // wait in memory and come back filled in the next time the dialog opens.
    fun close() {
        open = false
        providerId = ""
        displayName = ""
        kind = "openai-compatible"
        baseUrl = ""
        apiKey = ""
        adding = false
        addError = null
    }
    SecondaryActionButton(text = S.providerAdd, onClick = { open = true })
    if (open) {
        AlertDialog(
            onDismissRequest = ::close,
            // The dialog window is panned, not resized, for the keyboard; the
            // inset has to shrink the dialog itself for its buttons to stay
            // above the keys when the last field is being typed in.
            modifier = Modifier.imePadding(),
            title = { Text(S.providerAdd) },
            text = {
                // A ceiling rather than a fixed height: with the keyboard up the
                // dialog has to shrink, or its buttons end up under the keys.
                Column(
                    modifier = Modifier.fillMaxWidth().heightIn(max = Dimens.addProviderCardHeight).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    ImeAwareOutlinedTextField(value = providerId, onValueChange = { providerId = it }, label = S.serviceId, modifier = Modifier.fillMaxWidth(), singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii, autoCorrectEnabled = false))
                    ImeAwareOutlinedTextField(value = displayName, onValueChange = { displayName = it }, label = S.serviceName, modifier = Modifier.fillMaxWidth(), singleLine = true)
                    CompactLabel(S.providerKind)
                    WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
                        listOf("openai-compatible" to "OpenAI compatible", "anthropic" to "Claude API", "gemini" to "Gemini API").forEach { (value, label) ->
                            MiniPill(label, selected = kind == value, onClick = { kind = value })
                        }
                    }
                    ImeAwareOutlinedTextField(value = baseUrl, onValueChange = { baseUrl = it }, label = "Base URL", modifier = Modifier.fillMaxWidth(), singleLine = true, keyboardOptions = UrlKeyboardOptions)
                    ImeAwareOutlinedTextField(
                        value = apiKey,
                        onValueChange = { apiKey = it },
                        label = S.apiKey,
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                        keyboardOptions = SecretKeyboardOptions,
                        visualTransformation = PasswordVisualTransformation(),
                    )
                    // A refused service keeps what was typed, so only the
                    // field that was wrong has to be typed again.
                    addError?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.labelSmall) }
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        adding = true
                        addError = null
                        onAdd(providerId, displayName, kind, baseUrl, apiKey, "") { error ->
                            if (error == null) close() else { adding = false; addError = error }
                        }
                    },
                    enabled = providerId.isNotBlank() && !adding,
                ) { Text(S.add) }
            },
            dismissButton = {
                TextButton(onClick = ::close) { Text(S.cancel) }
            },
        )
    }
}

/**
 * Web's settings pages' icons (SettingsModal.svelte, settings-v2): a page's 16
 * icon in the settings list, and its 22 heading icon beside its title. Version is
 * the inku logo, which has only a 22 shape (drawn at 16 in the list). Home has none.
 */
internal fun settingsPaneIcon(pane: SettingsPane): String? = when (pane) {
    SettingsPane.Home -> null
    SettingsPane.Misc -> "set-display"
    SettingsPane.DrawDefaults -> "btn-change"
    SettingsPane.Examples -> "btn-examples"
    SettingsPane.Models -> "drawing-model"
    SettingsPane.ChatGpt -> "set-chatgpt"
    SettingsPane.Demo -> "set-demo"
    SettingsPane.Image -> "tab-image"
    SettingsPane.Export -> "set-file-save"
    SettingsPane.Limits -> "set-limits"
    SettingsPane.Plugins -> "set-plugins"
    SettingsPane.Saijiki -> "set-unread"
    SettingsPane.DataManagement -> "set-db"
    SettingsPane.DrawingLog -> "set-logs"
    SettingsPane.Version -> "rail-logo-inku"
}

/** A settings page's title with its 22 heading icon on the left (Web `InkuIcon heading`). */
@Composable
internal fun SettingsHeadingTitle(pane: SettingsPane, title: String) {
    val words = @Composable { Text(title, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Medium) }
    val icon = settingsPaneIcon(pane)
    if (icon == null) {
        words()
    } else {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
            InkuIcon(icon, heading = true)
            words()
        }
    }
}

@Composable
private fun settingsPaneTitle(pane: SettingsPane): String = when (pane) {
    SettingsPane.Home -> S.settings
    SettingsPane.DrawDefaults -> S.drawDefaultsTitle
    SettingsPane.Examples -> phoneExamplesStrings(LocalUiLanguage.current).title
    SettingsPane.DrawingLog -> S.drawingLogTitle
    SettingsPane.Models -> S.modelSettings
    SettingsPane.ChatGpt -> S.chatGptPlan
    SettingsPane.Demo -> S.demo
    SettingsPane.Image -> S.imageTab
    SettingsPane.Export -> S.export
    SettingsPane.Limits -> S.settingsLimitsTitle
    SettingsPane.Plugins -> S.settingsPluginsTitle
    SettingsPane.Saijiki -> S.saijikiPaneTitle
    SettingsPane.DataManagement -> S.dataPaneTitle
    SettingsPane.Misc -> S.settingsMisc
    SettingsPane.Version -> S.versionInfo
}

@Composable
private fun settingsPaneSubtitle(pane: SettingsPane): String = when (pane) {
    SettingsPane.Home -> "List + Detail"
    SettingsPane.DrawDefaults -> S.drawDefaultsPaneSubtitle
    SettingsPane.Examples -> phoneExamplesStrings(LocalUiLanguage.current).settingsHint
    SettingsPane.DrawingLog -> S.drawingLogPaneSubtitle
    SettingsPane.Models -> "OpenAI / Claude / Gemini / NVIDIA"
    SettingsPane.ChatGpt -> S.chatGptConnectionSubtitle
    SettingsPane.Demo -> S.demoSubtitle
    SettingsPane.Image -> S.settingsImageHint
    SettingsPane.Export -> "PNG / SVG templates"
    SettingsPane.Limits -> S.settingsLimitsSubtitle
    SettingsPane.Plugins -> S.settingsPluginsDescription
    SettingsPane.Saijiki -> S.saijikiPaneSubtitle
    SettingsPane.DataManagement -> S.dataPaneSubtitle
    SettingsPane.Misc -> S.miscSubtitle
    SettingsPane.Version -> "version / build"
}

@Composable
internal fun SettingCheckRow(
    checked: Boolean,
    text: String,
    /** A decorative Inku icon before [text] (Web's icon beside a setting's words). */
    icon: String? = null,
    enabled: Boolean = true,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().clickable(enabled = enabled) { onCheckedChange(!checked) },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Checkbox(checked = checked, onCheckedChange = onCheckedChange, enabled = enabled)
        icon?.let { InkuIcon(it) }
        Text(text, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
    }
}

private fun parsePublishedModelIds(value: String): List<String> {
    synchronized(PublishedModelIdCache) {
        PublishedModelIdCache[value]?.let { return it }
    }
    val parsed = app.inku.mobile.data.ProviderSettingsCodec.parseModelIds(value)
    synchronized(PublishedModelIdCache) {
        PublishedModelIdCache[value] = parsed
    }
    return parsed
}

private val PublishedModelIdCache = object : LinkedHashMap<String, List<String>>(64, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, List<String>>?): Boolean = size > 64
}

private fun catalogModelFor(state: InkuUiState, providerId: String, modelId: String): app.inku.mobile.data.CatalogModel {
    val id = app.inku.mobile.data.ModelCatalog.rawId(providerId, modelId)
    val observation = state.modelCatalogObservations[providerId]
    return state.modelCatalog.resolve(providerId, id, state.providerModelCandidates[providerId]?.toSet(),
        observation?.records?.get(id))
}

/**
 * The inputs the model lists are built from. The lists are rebuilt only when
 * one of them is a new object: building them makes a core call per published
 * model, and the running row asked for a label every 100 ms.
 */
private fun modelListInputs(state: InkuUiState, vararg extra: Any?): List<Any?> = listOf(
    state.modelAssets, state.providerSettings, state.providerModelCandidates, state.modelCatalog,
    state.modelCatalogObservations, state.chatGptPlan, state.uiLanguage, *extra,
)

private class ModelListMemo<T>(val inputs: List<Any?>, val value: T)

private fun <T> remembered(slot: java.util.concurrent.atomic.AtomicReference<ModelListMemo<T>?>, inputs: List<Any?>, build: () -> T): T {
    slot.get()?.let { memo ->
        if (memo.inputs.size == inputs.size && memo.inputs.indices.all { memo.inputs[it] === inputs[it] }) return memo.value
    }
    return build().also { slot.set(ModelListMemo(inputs, it)) }
}

private val modelChoicesWithChatGpt = java.util.concurrent.atomic.AtomicReference<ModelListMemo<List<ModelChoice>>?>(null)
private val modelChoicesWithoutChatGpt = java.util.concurrent.atomic.AtomicReference<ModelListMemo<List<ModelChoice>>?>(null)

private fun modelChoicesFor(state: InkuUiState, includeChatGpt: Boolean = true): List<ModelChoice> =
    remembered(if (includeChatGpt) modelChoicesWithChatGpt else modelChoicesWithoutChatGpt, modelListInputs(state)) {
        buildModelChoices(state, includeChatGpt)
    }

/**
 * The choices by group: the on-device models, then the services, in the core's
 * `provider_groups` order (a signed-in service such as Sign in with ChatGPT
 * first of all, 2026-11-14).
 */
internal fun routingForState(state: InkuUiState): app.inku.mobile.llm.ModelRouting {
    val available = state.providerModelCandidates + ("local-litert-lm" to state.modelAssets.map { it.modelId })
    return app.inku.mobile.llm.ModelRouting(state.providerSettings, available, state.modelCatalogObservations,
        state.chatGptPlan)
}

internal fun routingChoices(state: InkuUiState, operation: String, stage: String, effect: String? = null): Map<String, List<JSONObject>> {
    val groups = routingForState(state).choices(operation, stage, effect).getJSONObject("groups")
    return groups.keys().asSequence().associateWith { provider ->
        val rows = groups.getJSONObject(provider).getJSONArray("models")
        (0 until rows.length()).map(rows::getJSONObject).filter { it.optBoolean("offered") }
    }
}

private fun buildModelChoices(state: InkuUiState, includeChatGpt: Boolean): List<ModelChoice> {
    val choices = routingChoices(state, "pipeline", "stage1", "generate_sketch")
    val groups = mutableListOf<Pair<String, List<ModelChoice>>>()
    val local = choices["local-litert-lm"].orEmpty().mapNotNull { row ->
        val asset = state.modelAssets.firstOrNull { it.modelId == row.getString("ref") } ?: return@mapNotNull null
        ModelChoice(asset.modelId, "${asset.displayName} ${asset.qualityTier}", "LiteRT-LM")
    }
    groups += "local-litert-lm" to local
    state.providerSettings.filter { it.isEnabled && !it.isDefaultLocal && (includeChatGpt || it.providerId != "chatgpt") }
        .distinctBy { it.providerId }.forEach { provider ->
            groups += provider.providerId to choices[provider.providerId].orEmpty().map { row ->
                val id = row.getString("id")
                ModelChoice(row.getString("ref"), modelDisplayName(id, provider.providerId), providerGroupLabel(provider, state.uiLanguage))
            }
        }
    return app.inku.mobile.data.SignInServices.order(groups.distinctBy { it.first }) { it.first }
        .flatMap { it.second }.distinctBy { it.id }
}

/** A service's name on screen: a sign-in service's from the core, in the screen's language. */
internal fun providerGroupLabel(provider: app.inku.mobile.data.db.ProviderSettingEntity, language: UiLanguage): String =
    if (app.inku.mobile.data.SignInServices.isSignIn(provider.providerId)) {
        app.inku.mobile.data.SignInServices.label(provider.providerId, language.code)
    } else provider.displayName

internal fun modelProviderGroupsFor(state: InkuUiState): List<app.inku.mobile.data.db.ProviderSettingEntity> {
    val local = state.providerSettings.filter { it.isDefaultLocal }
    val remote = state.providerSettings.filter { it.isEnabled && !it.isDefaultLocal }
    // The on-device models before the services; a signed-in service before both (core `provider_groups`).
    return app.inku.mobile.data.SignInServices.order((local + remote).distinctBy { it.providerId }) { it.providerId }
}

internal fun providerOfModelId(modelId: String, state: InkuUiState): String {
    val rows = providerReferenceRows(state)
    return app.inku.mobile.data.catalogRequest("resolve_display", JSONObject().put("providers", rows)
        .put("ref", modelId).put("default_provider", "local-litert-lm")).getString("provider")
}

internal fun publishedModelIds(draft: JSONObject): List<String> =
    draft.getJSONObject("save").getJSONArray("published_models").strings()

internal fun chatGptPublication(state: InkuUiState, published: List<String> = state.chatGptPlan.publishedModels): JSONObject {
    val plan = state.chatGptPlan
    val profile = JSONObject().put("published_models", JSONArray(published))
    plan.activeSession?.let { profile.put("id", it.profileId).put("generation", it.generation) }
    val models = JSONArray().apply { plan.models.orEmpty().forEach { put(JSONObject().put("id", it.id).put("label", it.label)) } }
    val policy = app.inku.mobile.llm.ChatGptModelPolicy.of(state.modelCatalogObservations["chatgpt"]?.records.orEmpty())
    return app.inku.mobile.llm.ChatGptCore.publication(profile, policy, models)
}

private fun modelChoiceStatusLabel(downloadState: String, strings: InkuStrings): String {
    return when (downloadState) {
        "ready" -> "ready"
        "ready_to_download" -> strings.downloadable
        "license_required" -> strings.licenseRequired
        else -> downloadState
    }
}

private fun providerReferenceRows(state: InkuUiState) = JSONObject().also { rows ->
    state.providerSettings.forEach { provider -> rows.put(provider.providerId,
        app.inku.mobile.data.ProviderSettingsCodec.toCore(provider.copy(encryptedApiKey = null), if (provider.isDefaultLocal)
            app.inku.mobile.data.ProviderSettingsCodec.parseModelIds(provider.publishedModelsJson)
            else state.providerModelCandidates[provider.providerId] ?: app.inku.mobile.data.ProviderSettingsCodec.catalogIds(provider.providerId))) }
}

private fun qualifyModelId(providerId: String, modelId: String, state: InkuUiState): String =
    app.inku.mobile.data.catalogRequest("qualify_ref", JSONObject().put("providers", providerReferenceRows(state))
        .put("provider", providerId).put("ref", modelId)).getString("ref")

internal fun modelDisplayName(modelId: String, providerId: String): String = modelId.removePrefix("$providerId:")

@Composable
internal fun SettingsCard(
    title: String,
    sub: String,
    status: String,
    titleAction: (@Composable () -> Unit)? = null,
    /** An Inku icon on the left of [title] (Web's settings section heading icon). */
    titleIcon: String? = null,
    actions: @Composable () -> Unit,
) {
    Card(
        shape = RoundedCornerShape(Dimens.radiusCard),
        colors = CardDefaults.cardColors(containerColor = LocalInkuColors.current.settingsCardSurface),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier
                .border(Dimens.hairline, LocalInkuColors.current.cardHairline, RoundedCornerShape(Dimens.radiusCard))
                .padding(Dimens.spaceL),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (titleIcon == null) {
                    Text(title, style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                } else {
                    IconBeside(titleIcon, Modifier.weight(1f)) {
                        Text(title, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                titleAction?.invoke()
            }
            Text(sub, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (status.isNotBlank()) {
                Text(status, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
            }
            actions()
        }
    }
}

@Composable
private fun StatusPill(text: String, color: Color) {
    Text(
        text,
        modifier = Modifier
            .background(color.copy(alpha = 0.18f), RoundedCornerShape(100))
            .border(Dimens.hairline, color.copy(alpha = 0.42f), RoundedCornerShape(100))
            .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
        style = MaterialTheme.typography.labelSmall,
        color = color,
        maxLines = 1,
    )
}

/**
 * The downloader records why a download failed (`failed_sha256`,
 * `failed_http_<code>`, `failed_size`), and a start-up finds an unfinished one
 * `interrupted`; each reads as the failure or the stop it is, not as LOCAL.
 */
private fun modelStatusLabel(state: String?): String = when {
    state == "ready" -> "READY"
    state == "queued" -> "QUEUED"
    state == "connecting" -> "CONNECT"
    state == "downloading" -> "GETTING"
    state == "verifying" -> "VERIFY"
    state == "failed" || state?.startsWith("failed_") == true -> "FAILED"
    state == "cancelled" || state == "interrupted" -> "STOPPED"
    state == "ready_to_download" -> "LICENSED"
    else -> "LOCAL"
}

@Composable
private fun modelStatusColor(state: String?): Color = when {
    state == "ready" -> MaterialTheme.colorScheme.secondary
    state in setOf("queued", "connecting", "downloading", "verifying") -> MaterialTheme.colorScheme.primary
    state in setOf("failed", "cancelled", "interrupted") || state?.startsWith("failed_") == true -> LocalInkuColors.current.statusFailed
    state == "ready_to_download" -> LocalInkuColors.current.statusReady
    else -> MaterialTheme.colorScheme.onSurfaceVariant
}

@Composable
internal fun SwatchStrip(colors: List<String>) {
    Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
        colors.forEach { hex ->
            Box(
                modifier = Modifier
                    .size(Dimens.spaceL)
                    .background(parseColor(hex), RoundedCornerShape(Dimens.radiusCard))
                    .border(Dimens.hairline, SwatchHairline, RoundedCornerShape(Dimens.radiusCard)),
            )
        }
    }
}

internal fun modelLabelFor(state: InkuUiState, modelId: String): String {
    val answer = app.inku.mobile.data.catalogRequest("resolve_display", JSONObject()
        .put("providers", providerReferenceRows(state)).put("ref", modelId)
        .put("default_provider", "local-litert-lm").put("language", state.uiLanguage.code))
    return answer.optString("display_name").takeIf { it.isNotBlank() }
        ?: modelChoicesFor(state).firstOrNull { it.id == modelId }?.label
        ?: state.modelAssets.firstOrNull { it.modelId == modelId }?.displayName
        ?: modelId
}

internal data class SharePayload(
    val uri: Uri,
    val mimeType: String,
    val subject: String,
    val clipLabel: String,
    val chooserTitle: String,
)

/**
 * The shared export folder, with yesterday's files cleared out.
 *
 * Every export lands here for the share sheet and nothing removed it: a 2160px
 * PNG can be megabytes, and each work and height kept its own file. A
 * file older than a day has long been read by whatever it was shared to.
 */
internal fun exportCacheDir(context: Context): File {
    val dir = File(context.cacheDir, "exports")
    check(dir.isDirectory || dir.mkdirs()) { "Export cache is unavailable." }
    val cutoff = System.currentTimeMillis() - EXPORT_RETENTION_MS
    dir.listFiles()?.forEach { file ->
        if (file.isFile && file.lastModified() < cutoff) file.delete()
    }
    return dir
}

private const val EXPORT_RETENTION_MS = 24L * 60L * 60L * 1000L

internal fun launchShareIntent(context: Context, payload: SharePayload) {
    val intent = Intent(Intent.ACTION_SEND).apply {
        type = payload.mimeType
        putExtra(Intent.EXTRA_SUBJECT, payload.subject)
        putExtra(Intent.EXTRA_STREAM, payload.uri)
        clipData = ClipData.newUri(context.contentResolver, payload.clipLabel, payload.uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    context.startActivity(Intent.createChooser(intent, payload.chooserTitle))
}

@Composable
internal fun CompactLabel(text: String, icon: String? = null) {
    val color = MaterialTheme.colorScheme.onSurfaceVariant
    if (icon == null) {
        Text(text, style = MaterialTheme.typography.labelMedium, color = color)
    } else {
        IconBeside(icon, tint = color) { Text(text, style = MaterialTheme.typography.labelMedium, color = color) }
    }
}

@OptIn(ExperimentalFoundationApi::class)
internal fun kotlinx.coroutines.CoroutineScope.launchImeBringIntoViewGuard(requester: BringIntoViewRequester) {
    launch {
        listOf(80L, 220L, 420L, 700L, 1000L).forEach { waitMs ->
            delay(waitMs)
            requester.bringIntoView()
        }
    }
}

internal fun placementFailureText(error: Throwable, strings: InkuStrings): String {
    val fallback = placementText("error", strings.code == "ja")
    return app.inku.mobile.ui.i18n.messageFor(error, strings, fallback).ifBlank { fallback }
}

internal fun androidx.compose.ui.graphics.drawscope.DrawScope.drawDdlKeywordHighlights(
    layout: TextLayoutResult,
    text: String,
    tokens: List<DdlVocabularyToken>,
    excluded: List<RangeDisplaySpan>,
    spans: List<DdlKeywordSpan>,
) {
    if (text.isBlank() || tokens.isEmpty()) return
    val horizontalPad = Dimens.hairline.toPx()
    val verticalPad = Dimens.hairline.toPx()
    val radius = Dimens.highlightCorner.toPx()
    spans.forEach { (index, start, end) ->
        if (excluded.any { it.start < end && it.nameEnd > start }) return@forEach
        var segmentStart = start
        while (segmentStart < end) {
            val line = layout.getLineForOffset(segmentStart)
            val segmentEnd = minOf(end, layout.getLineEnd(line, visibleEnd = false))
            val firstBox = layout.getBoundingBox(segmentStart)
            val lastBox = layout.getBoundingBox(segmentEnd - 1)
            val top = minOf(firstBox.top, lastBox.top) + verticalPad
            val bottom = maxOf(firstBox.bottom, lastBox.bottom) - verticalPad
            drawRoundRect(
                color = tokens[index].color.copy(alpha = 0.92f),
                topLeft = Offset(firstBox.left - horizontalPad, top),
                size = Size((lastBox.right - firstBox.left) + horizontalPad * 2f, bottom - top),
                cornerRadius = CornerRadius(radius, radius),
            )
            segmentStart = segmentEnd
        }
    }
}

internal class DdlKeywordHighlightTransformation(
    private val tokens: List<DdlVocabularyToken>,
    private val spans: List<DdlKeywordSpan>,
) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        if (tokens.isEmpty() || text.text.isBlank()) {
            return TransformedText(text, OffsetMapping.Identity)
        }
        val builder = AnnotatedString.Builder(text)
        ddlTitleLineSpans(text.text).forEach { span ->
            builder.addStyle(SpanStyle(fontWeight = FontWeight.Bold), span.first, span.last + 1)
        }
        spans.forEach { (index, start, end) ->
            val color = tokens[index].color
            builder.addStyle(SpanStyle(color = if (isLightColor(color)) PillInkOnLight else PillInkOnDark), start, end)
        }
        return TransformedText(builder.toAnnotatedString(), OffsetMapping.Identity)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun WrapRow(
    modifier: Modifier = Modifier,
    horizontal: androidx.compose.ui.unit.Dp = Dimens.spaceM,
    vertical: androidx.compose.ui.unit.Dp = Dimens.spaceM,
    content: @Composable () -> Unit,
) {
    FlowRow(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(horizontal),
        verticalArrangement = Arrangement.spacedBy(vertical),
    ) {
        content()
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun ImeAwareOutlinedTextField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    label: String? = null,
    minLines: Int = 1,
    maxLines: Int = Int.MAX_VALUE,
    singleLine: Boolean = false,
    enabled: Boolean = true,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    visualTransformation: VisualTransformation = VisualTransformation.None,
) {
    val bringIntoViewRequester = remember { BringIntoViewRequester() }
    val scope = rememberCoroutineScope()
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = label?.let { { Text(it) } },
        modifier = modifier
            .bringIntoViewRequester(bringIntoViewRequester)
            .onFocusChanged { focusState ->
                if (focusState.isFocused) {
                    scope.launchImeBringIntoViewGuard(bringIntoViewRequester)
                }
            },
        minLines = minLines,
        maxLines = maxLines,
        singleLine = singleLine,
        enabled = enabled,
        keyboardOptions = keyboardOptions,
        visualTransformation = visualTransformation,
        shape = RoundedCornerShape(Dimens.radiusCard),
    )
}

/**
 * How an API key is typed: masked on screen, and with the password keyboard,
 * which keeps it out of the keyboard's suggestions and learned words.
 */
private val SecretKeyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false)
private val UrlKeyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, autoCorrectEnabled = false)

@Composable
private fun MiniPill(
    text: String,
    selected: Boolean = false,
    onClick: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    /** An Inku icon on the left of [text]; with [iconOnly] it is drawn alone and [text] is its name. */
    icon: String? = null,
    iconOnly: Boolean = false,
    enabled: Boolean = true,
) {
    // The pill is the app's densest control and it draws at about 26dp tall.
    // `minimumInteractiveComponentSize` keeps that drawing and gives the touch
    // the 48dp Android asks for; a pill with no `onClick` is a label and gets
    // neither, since reserving a touch slot for something untouchable only
    // spreads the row out.
    val base = modifier
        .then(if (onClick != null) Modifier.minimumInteractiveComponentSize() else Modifier)
        .background(
            if (selected) MaterialTheme.colorScheme.primary else LocalInkuColors.current.miniPillSurface,
            RoundedCornerShape(100),
        )
    val pill = (onClick?.let { base.clickable(enabled = enabled, onClick = it) } ?: base).padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs)
    val color = if (selected) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface
    val words: @Composable (Modifier) -> Unit = { wordsModifier ->
        Text(
            text,
            modifier = wordsModifier,
            style = MaterialTheme.typography.labelSmall,
            color = color,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
    when {
        icon == null -> words(pill)
        iconOnly -> Box(pill, contentAlignment = Alignment.Center) { InkuIcon(icon, contentDescription = text, tint = color) }
        else -> IconBeside(icon, modifier = pill, tint = color) { words(Modifier) }
    }
}

@Composable
internal fun ChipButton(text: String, selected: Boolean = false, modifier: Modifier = Modifier, enabled: Boolean = true, icon: String? = null, onClick: () -> Unit) {
    // The modifier goes on the button itself. A `testTag` on a Box around one of
    // these is not in the merged semantics tree at all -- the button merges its
    // descendants and the bare wrapper is dropped, so the tag can never be found.
    if (selected) {
        Button(
            onClick = onClick,
            enabled = enabled,
            modifier = modifier,
            shape = RoundedCornerShape(100),
            colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.secondary, contentColor = MaterialTheme.colorScheme.onSecondary),
        ) { ButtonLabel(text, icon) }
    } else {
        OutlinedButton(
            onClick = onClick,
            enabled = enabled,
            modifier = modifier,
            shape = RoundedCornerShape(100),
            colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.onSurfaceVariant),
        ) { ButtonLabel(text, icon) }
    }
}

/** A button's words, with an Inku icon on their left when it has one (Web `.has-icon`). */
@Composable
private fun ButtonLabel(text: String, icon: String?) {
    if (icon == null) Text(text, maxLines = 1) else IconBeside(icon) { Text(text, maxLines = 1) }
}

@Composable
private fun SecondaryActionButton(text: String, onClick: () -> Unit, enabled: Boolean = true, modifier: Modifier = Modifier, icon: String? = null) {
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.fillMaxWidth().heightIn(min = Dimens.buttonHeightLarge),
        shape = RoundedCornerShape(Dimens.radiusCard),
    ) { ButtonLabel(text, icon) }
}

@Composable
internal fun PrimarySmallButton(text: String, onClick: () -> Unit, enabled: Boolean = true, modifier: Modifier = Modifier, icon: String? = null) {
    Button(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.heightIn(min = Dimens.buttonHeightSmall),
        shape = RoundedCornerShape(Dimens.radiusCard),
        colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary, contentColor = MaterialTheme.colorScheme.onPrimary),
    ) { ButtonLabel(text, icon) }
}

@Composable
internal fun SecondarySmallButton(text: String, onClick: () -> Unit, enabled: Boolean = true, modifier: Modifier = Modifier, icon: String? = null) {
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.heightIn(min = Dimens.buttonHeightSmall),
        shape = RoundedCornerShape(Dimens.radiusCard),
    ) { ButtonLabel(text, icon) }
}

@Composable
internal fun ArtworkPreview(
    item: HistoryItemEntity,
    modifier: Modifier = Modifier,
    presentationMode: Boolean = false,
    presentationBackground: Color = Color.White,
    rotationDegrees: Int = 0,
    rangeBounds: DdlRangeBounds? = null,
    fitArtwork: Boolean = false,
    zoom: Float = 1f,
    panX: Float = 0f,
    panY: Float = 0f,
    viewportSize: IntSize = IntSize.Zero,
    onStatus: ((ArtworkPreviewStatus) -> Unit)? = null,
) {
    var pixelSize by remember { mutableStateOf(IntSize.Zero) }
    // The SVG's cached hash, not the multi-MB string, is compared on recomposition.
    val source = remember(item.id, item.renderHash, item.displaySvg.hashCode()) { Any() }
    val whole by produceState<ArtworkDisplayState>(initialValue = ArtworkDisplayState(), source, pixelSize, rotationDegrees) {
        val request = Any()
        value = ArtworkDisplayState(source, request, loading = true)
        try {
            if (pixelSize.width > 0 && pixelSize.height > 0) {
                ArtworkBitmapCache.frames(item.displaySvg, pixelSize, rotationDegrees).collect {
                    value = ArtworkDisplayState(source, request, it, loading = it.coarse)
                }
            }
        } catch (cancelled: kotlinx.coroutines.CancellationException) { throw cancelled }
        catch (failure: Exception) {
            android.util.Log.w("InkuDisplay", "Whole display failed", failure)
            if (value.request === request) value = value.copy(failed = true)
        } finally {
            if (value.request === request) value = value.copy(loading = false)
        }
    }
    val painter = whole.takeIf { it.source === source }?.frame?.painter
    val detail by produceState<ArtworkDisplayState>(initialValue = ArtworkDisplayState(),
        source, pixelSize, rotationDegrees, zoom, panX, panY, viewportSize, painter) {
        val request = Any()
        val previous = value.frame.takeIf { value.source === source }
        value = ArtworkDisplayState(source, request, previous)
        try {
            val input = if (presentationMode && painter == AndroidDisplayRenderer.Painter.Skia) displayWindowInput(
                pixelSize.width.toDouble(), pixelSize.height.toDouble(), viewportSize.width.toDouble(), viewportSize.height.toDouble(),
                zoom.toDouble(), panX.toDouble(), panY.toDouble(), rotationDegrees,
            ) else null
            if (input == null) { value = value.copy(frame = null); return@produceState }
            // Zoom and pan change on every frame of a gesture, and each change
            // restarts this producer. The detail is drawn once the view has
            // settled; meanwhile the previous detail stays on screen.
            kotlinx.coroutines.delay(DETAIL_SETTLE_MS)
            value = value.copy(loading = true)
            val region = ArtworkBitmapCache.renderer.detailRegion(input.zoomed, input.visible)
            if (region == null) { value = value.copy(frame = null); return@produceState }
            ArtworkBitmapCache.renderer.window(item.displaySvg, region, rotationDegrees).collect {
                value = ArtworkDisplayState(source, request, it, loading = !it.complete)
            }
        } catch (cancelled: kotlinx.coroutines.CancellationException) { throw cancelled }
        catch (failure: Exception) {
            android.util.Log.w("InkuDisplay", "Window display failed", failure)
            if (value.request === request) value = value.copy(failed = true)
        } finally {
            if (value.request === request) value = value.copy(loading = false)
        }
    }
    val currentWhole = whole.takeIf { it.source === source }
    val currentDetail = detail.takeIf { it.source === source }
    val status = ArtworkPreviewStatus(currentWhole?.loading == true || currentDetail?.loading == true,
        currentWhole?.failed == true, currentDetail?.failed == true, shown = currentWhole?.frame?.coarse == false)
    LaunchedEffect(status, source) { onStatus?.invoke(status) }
    val wholeFrame = currentWhole?.frame
    val bitmap = remember(wholeFrame) { wholeFrame?.bitmap?.asImageBitmap() }
    val canvasBoxColor = LocalInkuColors.current.serverCanvasBox
    Surface(color = canvasBoxColor, shape = RoundedCornerShape(0.dp), modifier = modifier) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .onSizeChanged { pixelSize = it },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawRect(if (presentationMode) presentationBackground else canvasBoxColor)
            }
            bitmap?.let { image ->
                Image(
                    bitmap = image,
                    contentDescription = null,
                    modifier = Modifier.fillMaxSize(),
                    contentScale = if (fitArtwork) ContentScale.Fit else ContentScale.FillBounds,
                )
                currentDetail?.frame?.let { frame ->
                    frame.region?.let { region ->
                        val unit = displayedWindowFraction(region, rotationDegrees)
                        val tileImage = remember(frame) { frame.bitmap.asImageBitmap() }
                        Canvas(Modifier.fillMaxSize()) {
                            drawImage(tileImage,
                                dstOffset = IntOffset((unit.x * size.width).roundToInt(), (unit.y * size.height).roundToInt()),
                                dstSize = IntSize(maxOf(1, (unit.width * size.width).roundToInt()), maxOf(1, (unit.height * size.height).roundToInt())))
                        }
                    }
                }
                RangeFrameOverlay(rangeBounds, image, rotationDegrees, fitArtwork)
            }
            if (!presentationMode) ArtworkDisplayStatus(status, Modifier.align(Alignment.Center))
        }
    }
}

private data class ArtworkDisplayState(val source: Any? = null, val request: Any? = null,
    val frame: AndroidDisplayRenderer.Frame? = null, val loading: Boolean = false, val failed: Boolean = false)

internal data class ArtworkPreviewStatus(val loading: Boolean = false, val wholeFailed: Boolean = false,
    val detailFailed: Boolean = false,
    /** The whole picture is on the screen, not only its coarse one. */
    val shown: Boolean = false)

@Composable
internal fun ArtworkDisplayStatus(status: ArtworkPreviewStatus, modifier: Modifier = Modifier) {
    if (status.loading) {
        val label = S.artworkDisplaying
        CircularProgressIndicator(modifier = modifier.semantics { contentDescription = label })
    } else if (status.wholeFailed || status.detailFailed) {
        Text(if (status.wholeFailed) S.artworkDisplayFailed else S.artworkDetailFailed,
            modifier = modifier, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.labelSmall)
    }
}

@Composable
private fun RangeFrameOverlay(bounds: DdlRangeBounds?, image: ImageBitmap, rotationDegrees: Int = 0,
    fitArtwork: Boolean = true) {
    if (bounds == null) return
    val color = MaterialTheme.colorScheme.primary
    Canvas(Modifier.fillMaxSize()) {
        val frame = rangeFrame(bounds, size.width, size.height,
            if (fitArtwork) image.width.toFloat() else size.width,
            if (fitArtwork) image.height.toFloat() else size.height, rotationDegrees)
        val topLeft = Offset(frame.left, frame.top)
        val extent = Size(frame.right - frame.left, frame.bottom - frame.top)
        drawRect(Color.White, topLeft, extent, style = Stroke(width = Dimens.rangeFrameUnderlayStroke.toPx()))
        drawRect(color, topLeft, extent, style = Stroke(width = Dimens.rangeFrameStroke.toPx()))
    }
}

internal fun parseColor(value: String): Color {
    return Color(android.graphics.Color.parseColor(value))
}

internal fun svgAspectRatio(svgText: String): Float? {
    SvgViewBoxRegex.find(svgText)?.let { match ->
        val width = match.groupValues.getOrNull(1)?.toFloatOrNull()
        val height = match.groupValues.getOrNull(2)?.toFloatOrNull()
        if (width != null && height != null && width > 0f && height > 0f) {
            return width / height
        }
    }
    val width = SvgWidthRegex.find(svgText)?.groupValues?.getOrNull(1)?.toFloatOrNull()
    val height = SvgHeightRegex.find(svgText)?.groupValues?.getOrNull(1)?.toFloatOrNull()
    return if (width != null && height != null && width > 0f && height > 0f) width / height else null
}

/**
 * The tooltips setting ([SETTING_KEY_SHOW_TOOLTIPS]), provided beside the theme
 * at the top of the screen. Every TooltipBox reads it as `enableUserInput`: off,
 * a long press opens nothing, and the box itself stays, so what it wraps keeps
 * its state (Swift `showTooltips`, Web `tooltipsEnabled`).
 */
internal val LocalShowTooltips = compositionLocalOf { true }

/** A plain tooltip on a long press, opened only while the tooltips setting is on. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun InkuTooltip(text: String, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(text) } },
        state = rememberTooltipState(),
        enableUserInput = LocalShowTooltips.current,
        content = content,
    )
}

@Composable
internal fun MascotWidget(
    mascotKind: String,
    modifier: Modifier = Modifier,
) {
    Box(modifier = modifier.padding(Dimens.spaceXs)) {
        if (mascotKind == "yuragi") {
            YuragiMascotView()
        } else {
            IncuMascotView()
        }
    }
}

@Composable
internal fun IncuMascotView(modifier: Modifier = Modifier) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val isAnimated = remember {
        try {
            android.provider.Settings.Global.getFloat(
                context.contentResolver,
                android.provider.Settings.Global.ANIMATOR_DURATION_SCALE,
                1.0f
            ) != 0.0f
        } catch (_: Throwable) {
            true
        }
    }

    val transition = rememberInfiniteTransition(label = "incu_anim")
    val timeMs by if (isAnimated) {
        transition.animateFloat(
            initialValue = 0f,
            targetValue = 420000f, // 420s LCM of periods
            animationSpec = infiniteRepeatable(
                animation = tween(durationMillis = 420000, easing = LinearEasing)
            ),
            label = "time_ms"
        )
    } else {
        remember { mutableStateOf(0f) }
    }

    Box(
        modifier = modifier
            .testTag("mascot_incu")
            .size(Dimens.controlSizeSmall)
            .background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(Dimens.radiusCard)),
        contentAlignment = Alignment.Center
    ) {
        Canvas(modifier = Modifier.size(Dimens.controlSizeSmall)) {
            val scaleFactor = size.width / 92f
            val timeSec = timeMs / 1000.0

            val spinAngle = if (isAnimated) ((timeSec % MascotArt.INCU_SPIN_PERIOD_SEC) / MascotArt.INCU_SPIN_PERIOD_SEC * 360.0).toFloat() else 0f

            withTransform({
                scale(scaleFactor, scaleFactor, pivot = Offset.Zero)
                rotate(spinAngle, pivot = Offset(46f, 46f))
            }) {
                for (cell in MascotArt.INCU_GRID) {
                    if (cell.face == MascotArt.IncuFace.NONE) continue

                    val hexColor = when (cell.face) {
                        MascotArt.IncuFace.TOP -> {
                            if (cell.isIncubator) {
                                val phase = ((timeSec % MascotArt.INCU_INCUBATE_TOP_PERIOD_SEC) / MascotArt.INCU_INCUBATE_TOP_PERIOD_SEC)
                                if (isAnimated && phase >= 0.5) MascotArt.COLOR_INCUBATE_TOP else MascotArt.COLOR_TOP
                            } else MascotArt.COLOR_TOP
                        }
                        MascotArt.IncuFace.LEFT -> {
                            if (cell.isIncubator) {
                                val phase = ((timeSec % MascotArt.INCU_INCUBATE_LEFT_PERIOD_SEC) / MascotArt.INCU_INCUBATE_LEFT_PERIOD_SEC)
                                if (isAnimated && phase >= 0.5) MascotArt.COLOR_INCUBATE_LEFT else MascotArt.COLOR_LEFT
                            } else MascotArt.COLOR_LEFT
                        }
                        MascotArt.IncuFace.RIGHT -> {
                            if (cell.isIncubator) {
                                val phase = ((timeSec % MascotArt.INCU_INCUBATE_RIGHT_PERIOD_SEC) / MascotArt.INCU_INCUBATE_RIGHT_PERIOD_SEC)
                                if (isAnimated && phase >= 0.5) MascotArt.COLOR_INCUBATE_RIGHT else MascotArt.COLOR_RIGHT
                            } else MascotArt.COLOR_RIGHT
                        }
                        else -> MascotArt.COLOR_TOP
                    }
                    val color = Color(android.graphics.Color.parseColor(hexColor))

                    val (cellScale, cellAngle, cornerRadius) = if (isAnimated) {
                        val rawT = (timeSec - cell.delaySeconds) % MascotArt.INCU_BREATHE_PERIOD_SEC
                        val t = if (rawT < 0) rawT + MascotArt.INCU_BREATHE_PERIOD_SEC else rawT
                        val normT = t / MascotArt.INCU_BREATHE_PERIOD_SEC
                        when {
                            normT < 0.10 -> Triple(1.0f, 0.0f, 0.0f)
                            normT < 0.40 -> {
                                val p = ((normT - 0.10) / 0.30).toFloat()
                                Triple(1.0f - p * 0.67f, p * 180f, p * 8.0f)
                            }
                            normT < 0.60 -> Triple(0.33f, 180.0f, 8.0f)
                            normT < 0.90 -> {
                                val p = ((normT - 0.60) / 0.30).toFloat()
                                Triple(0.33f + p * 0.67f, 180f + p * 180f, 8.0f * (1.0f - p))
                            }
                            else -> Triple(1.0f, 360.0f, 0.0f)
                        }
                    } else Triple(1.0f, 0.0f, 0.0f)

                    val col = cell.x + 2
                    val row = cell.y + 2
                    val baseLeft = col * 19.0f
                    val baseTop = row * 19.0f
                    val cellCenterX = baseLeft + 8.0f
                    val cellCenterY = baseTop + 8.0f

                    withTransform({
                        rotate(cellAngle, pivot = Offset(46f, 46f))
                        scale(cellScale, cellScale, pivot = Offset(cellCenterX, cellCenterY))
                    }) {
                        if (cornerRadius > 0f) {
                            drawRoundRect(
                                color = color,
                                topLeft = Offset(baseLeft, baseTop),
                                size = Size(16.0f, 16.0f),
                                cornerRadius = CornerRadius(cornerRadius, cornerRadius)
                            )
                        } else {
                            drawRect(
                                color = color,
                                topLeft = Offset(baseLeft, baseTop),
                                size = Size(16.0f, 16.0f)
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun YuragiMascotView(modifier: Modifier = Modifier) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val isAnimated = remember {
        try {
            android.provider.Settings.Global.getFloat(
                context.contentResolver,
                android.provider.Settings.Global.ANIMATOR_DURATION_SCALE,
                1.0f
            ) != 0.0f
        } catch (_: Throwable) {
            true
        }
    }

    val transition = rememberInfiniteTransition(label = "yuragi_anim")
    val timeMs by if (isAnimated) {
        transition.animateFloat(
            initialValue = 0f,
            targetValue = 370440f, // LCM of periods
            animationSpec = infiniteRepeatable(
                animation = tween(durationMillis = 370440, easing = LinearEasing)
            ),
            label = "time_ms"
        )
    } else {
        remember { mutableStateOf(0f) }
    }

    Box(
        modifier = modifier
            .testTag("mascot_yuragi")
            .size(Dimens.controlSizeSmall)
            .background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(Dimens.radiusCard)),
        contentAlignment = Alignment.Center
    ) {
        Canvas(modifier = Modifier.size(Dimens.controlSizeSmall)) {
            val scaleFactor = size.width / 92f
            val timeSec = timeMs / 1000.0

            val (stepTx, stepRotate) = if (isAnimated) {
                val stepPhase = (timeSec % MascotArt.YURAGI_CRAB_STEP_PERIOD_SEC) / MascotArt.YURAGI_CRAB_STEP_PERIOD_SEC
                val p = kotlin.math.sin(2.0 * kotlin.math.PI * stepPhase).toFloat()
                Pair(p * 4.0f, p * 3.0f)
            } else Pair(0f, 0f)

            withTransform({
                scale(scaleFactor, scaleFactor, pivot = Offset.Zero)
            }) {
                // Render Bubbles first (background)
                if (isAnimated) {
                    for (b in MascotArt.YURAGI_BUBBLES) {
                        val rawT = (timeSec - b.delaySeconds) % MascotArt.YURAGI_BUBBLE_PERIOD_SEC
                        val t = if (rawT < 0) rawT + MascotArt.YURAGI_BUBBLE_PERIOD_SEC else rawT
                        val phase = t / MascotArt.YURAGI_BUBBLE_PERIOD_SEC
                        if (phase >= 0.85) {
                            val relP = ((phase - 0.85) / 0.15).toFloat()
                            val (bTx, bTy, bScale, bAlpha, bRadius) = when {
                                relP < 0.133f -> {
                                    val subP = relP / 0.133f
                                    Tuple5(b.txPx * 0.2f * subP, -5.0f * subP, 0.2f + 0.2f * subP, 0.9f * subP, 3.2f)
                                }
                                relP < 0.467f -> {
                                    val subP = (relP - 0.133f) / 0.334f
                                    Tuple5(
                                        b.txPx * (0.2f + 0.5f * subP),
                                        -5.0f - 25.0f * subP,
                                        0.4f + (b.scale - 0.4f) * subP,
                                        0.9f - 0.3f * subP,
                                        3.2f + 4.8f * subP
                                    )
                                }
                                else -> {
                                    val subP = (relP - 0.467f) / 0.533f
                                    Tuple5(
                                        b.txPx * (0.7f + 0.3f * subP),
                                        -30.0f - 60.0f * subP,
                                        b.scale * (1.0f + 0.5f * subP),
                                        0.6f * (1.0f - subP),
                                        8.0f
                                    )
                                }
                            }

                            val bubbleBaseLeft = 38.0f + bTx
                            val bubbleBaseTop = 34.0f + bTy
                            val color = Color(android.graphics.Color.parseColor(MascotArt.COLOR_BUBBLE)).copy(alpha = bAlpha)

                            withTransform({
                                scale(bScale, bScale, pivot = Offset(bubbleBaseLeft + 8f, bubbleBaseTop + 8f))
                            }) {
                                drawRoundRect(
                                    color = color,
                                    topLeft = Offset(bubbleBaseLeft, bubbleBaseTop),
                                    size = Size(16f, 16f),
                                    cornerRadius = CornerRadius(bRadius, bRadius)
                                )
                            }
                        }
                    }
                }

                // Render Crab Body Grid
                withTransform({
                    translate(stepTx, 0f)
                    rotate(stepRotate, pivot = Offset(46f, 46f))
                }) {
                    for (cell in MascotArt.YURAGI_GRID) {
                        if (cell.type == MascotArt.YuragiCellType.NONE) continue

                        val col = cell.x + 2
                        val row = cell.y + 2
                        val baseLeft = col * 19.0f
                        val baseTop = row * 19.0f

                        val hexColor = when (cell.type) {
                            MascotArt.YuragiCellType.RED -> {
                                if (cell.isIncubator) {
                                    val phase = (timeSec % MascotArt.YURAGI_INCUBATE_PERIOD_SEC) / MascotArt.YURAGI_INCUBATE_PERIOD_SEC
                                    if (isAnimated && phase >= 0.5) MascotArt.COLOR_INCUBATE_INK else MascotArt.COLOR_RED
                                } else MascotArt.COLOR_RED
                            }
                            MascotArt.YuragiCellType.EYE -> {
                                val isBlinking = if (cell.isEyeLeft) MascotArt.isLeftEyeBlinking(timeSec) else MascotArt.isRightEyeBlinking(timeSec)
                                if (isAnimated && isBlinking) MascotArt.COLOR_EYE_BLACK else MascotArt.COLOR_EYE_WHITE
                            }
                            else -> MascotArt.COLOR_RED
                        }
                        val color = Color(android.graphics.Color.parseColor(hexColor))

                        val legTy = if (isAnimated && cell.isLeg) {
                            val tLeg = (timeSec - cell.legDelaySeconds) % MascotArt.YURAGI_LEG_TREMBLE_PERIOD_SEC
                            val normT = if (tLeg < 0) tLeg + MascotArt.YURAGI_LEG_TREMBLE_PERIOD_SEC else tLeg
                            val p = kotlin.math.sin(2.0 * kotlin.math.PI * normT / MascotArt.YURAGI_LEG_TREMBLE_PERIOD_SEC).toFloat()
                            -kotlin.math.abs(p) * 3.0f
                        } else 0f

                        // Claw animation
                        var clawScale = 1.0f
                        var clawRotate = 0.0f
                        var clawTy = 0.0f
                        var clawRadius = 0.0f
                        var pivotX = baseLeft + 8f
                        var pivotY = baseTop + 8f

                        if (isAnimated && cell.isClawLeft) {
                            pivotX = baseLeft + 16f
                            pivotY = baseTop + 16f
                            val phase = (timeSec % MascotArt.YURAGI_CLAW_LEFT_PERIOD_SEC) / MascotArt.YURAGI_CLAW_LEFT_PERIOD_SEC
                            if (phase in 0.85..0.95) {
                                val subP = ((phase - 0.85) / 0.10).toFloat()
                                clawScale = 1.3f
                                clawTy = -4.0f
                                clawRadius = 8.0f
                                clawRotate = when {
                                    subP < 0.2f -> -45.0f * (subP / 0.2f)
                                    subP < 0.4f -> -45.0f + 60.0f * ((subP - 0.2f) / 0.2f)
                                    subP < 0.6f -> 15.0f - 60.0f * ((subP - 0.4f) / 0.2f)
                                    subP < 0.8f -> -45.0f + 60.0f * ((subP - 0.6f) / 0.2f)
                                    else -> 15.0f - 15.0f * ((subP - 0.8f) / 0.2f)
                                }
                            }
                        } else if (isAnimated && cell.isClawRight) {
                            pivotX = baseLeft
                            pivotY = baseTop + 16f
                            val phase = (timeSec % MascotArt.YURAGI_CLAW_RIGHT_PERIOD_SEC) / MascotArt.YURAGI_CLAW_RIGHT_PERIOD_SEC
                            if (phase in 0.80..0.92) {
                                val subP = ((phase - 0.80) / 0.12).toFloat()
                                clawScale = 1.3f
                                clawTy = -4.0f
                                clawRadius = 8.0f
                                clawRotate = when {
                                    subP < 0.166f -> 45.0f * (subP / 0.166f)
                                    subP < 0.333f -> 45.0f - 60.0f * ((subP - 0.166f) / 0.167f)
                                    subP < 0.500f -> -15.0f + 60.0f * ((subP - 0.333f) / 0.167f)
                                    subP < 0.666f -> 45.0f - 60.0f * ((subP - 0.500f) / 0.166f)
                                    subP < 0.833f -> -15.0f + 60.0f * ((subP - 0.666f) / 0.167f)
                                    else -> 45.0f - 45.0f * ((subP - 0.833f) / 0.167f)
                                }
                            }
                        }

                        withTransform({
                            translate(0f, legTy + clawTy)
                            if (clawRotate != 0f || clawScale != 1.0f) {
                                rotate(clawRotate, pivot = Offset(pivotX, pivotY))
                                scale(clawScale, clawScale, pivot = Offset(pivotX, pivotY))
                            }
                        }) {
                            if (clawRadius > 0f) {
                                drawRoundRect(
                                    color = color,
                                    topLeft = Offset(baseLeft, baseTop),
                                    size = Size(16.0f, 16.0f),
                                    cornerRadius = CornerRadius(clawRadius, clawRadius)
                                )
                            } else {
                                drawRect(
                                    color = color,
                                    topLeft = Offset(baseLeft, baseTop),
                                    size = Size(16.0f, 16.0f)
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

private data class Tuple5<A, B, C, D, E>(val a: A, val b: B, val c: C, val d: D, val e: E)
