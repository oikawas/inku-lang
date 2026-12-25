package app.inku.mobile.ui

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import app.inku.mobile.ui.camera.CameraCaptureRequest
import app.inku.mobile.data.model.workColorSnapshot
import app.inku.mobile.data.model.cameraInputProvenance
import app.inku.mobile.llm.SupportedModels
import app.inku.mobile.llm.isLocalVisionModel
import app.inku.mobile.ui.home.CompactRunStatusBar
import app.inku.mobile.ui.home.DrawingCompletionBar
import app.inku.mobile.ui.home.DrawingWaitScreen
import app.inku.mobile.ui.home.LibraryHomeScreen
import app.inku.mobile.ui.home.QuickDrawSheet
import app.inku.mobile.ui.viewer.WorkViewerScreen
import androidx.compose.foundation.combinedClickable
import app.inku.mobile.ui.mascot.MascotArt
import app.inku.mobile.ui.theme.*
import app.inku.mobile.ui.icons.IconBeside
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.icons.InkuIconSlot
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.Easing
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.text.font.FontFamily
import android.content.Context
import android.content.Intent
import android.content.ClipData
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.net.Uri
import app.inku.mobile.ui.info.GenerationInfoExtrasCard
import app.inku.mobile.ui.info.GenerationInfoTab
import app.inku.mobile.ui.info.WorkInfoSheet
import app.inku.mobile.ui.info.extractWorkExtraMetrics
import app.inku.mobile.ui.refinement.CompositionFormSheet
import app.inku.mobile.ui.refinement.RefinementCandidateCompareDialog
import app.inku.mobile.ui.refinement.RefinementPlaceSheet
import app.inku.mobile.ui.refinement.RefinementTargetWorkCard
import app.inku.mobile.ui.refinement.WorkActionsBottomSheet
import app.inku.mobile.ui.refinement.WorkSketchBottomSheet
import app.inku.mobile.ui.phone.usableModelGroups
import app.inku.mobile.ui.settings.AboutInkuExtendedSections
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.settings.DrawDefaultsSettingsPanel
import app.inku.mobile.ui.settings.DrawingLogSettingsPanel
import app.inku.mobile.ui.studio.ImageDrawPanel
import android.provider.Settings
import android.util.LruCache
import android.view.OrientationEventListener
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.grid.items as gridItems
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.AssistChip
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.platform.testTag
import androidx.core.content.FileProvider
import app.inku.mobile.BuildConfig
import app.inku.mobile.data.db.ExportTemplateEntity
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.PlacementEditor
import app.inku.mobile.pipeline.PlacementSubmission
import app.inku.mobile.pipeline.moveNumbers
import app.inku.mobile.data.db.renderingCanvasAspect
import app.inku.mobile.data.DdlSource
import app.inku.mobile.data.strings
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.data.lineage.LineageGraphNode
import app.inku.mobile.data.lineage.LineageGraphResult
import app.inku.mobile.data.lineage.WorkLineageGenerations
import app.inku.mobile.data.refinement.ComparisonPlanner
import app.inku.mobile.data.refinement.RefinementElement
import app.inku.mobile.data.refinement.RefinementPlanner
import app.inku.mobile.data.refinement.PromptStage
import app.inku.mobile.data.refinement.SentPrompts
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.DerivationKindRegistry
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.pipeline.InstructionLanguages
import app.inku.mobile.pipeline.PluginDiagnostic
import app.inku.mobile.pipeline.RenderWarning
import app.inku.mobile.pipeline.RecomposeMode
import app.inku.mobile.pipeline.RecompositionInfo
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.pipeline.Sketches
import app.inku.mobile.pipeline.SketchMode
import app.inku.mobile.pipeline.ProviderAttempt
import app.inku.mobile.pipeline.HoleCompletionResult
import app.inku.mobile.ui.export.PngCaptureDate
import app.inku.mobile.ui.export.PngExportSize
import app.inku.mobile.ui.export.WatermarkContext
import app.inku.mobile.ui.export.WatermarkCore
import app.inku.mobile.ui.export.WatermarkSettings
import app.inku.mobile.ui.export.ensureShareCardFont
import app.inku.mobile.ui.export.toPngBytes
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.messageFor
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.stringsFor
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneExamplesStrings
import app.inku.mobile.ui.i18n.savedWorkParityStrings
import app.inku.mobile.ui.camera.CameraCaptureState
import app.inku.mobile.ui.camera.CameraFailure
import app.inku.mobile.ui.camera.CameraOriginalPhotoStore
import app.inku.mobile.ui.camera.cameraOriginalPhotoWords
import app.inku.mobile.render.NativeRenderBridge
import app.inku.mobile.render.RustArtworkRasterizer
import app.inku.mobile.render.AndroidDisplayRenderer
import app.inku.mobile.render.displayWindowInput
import app.inku.mobile.render.displayedWindowFraction
import java.io.ByteArrayOutputStream
import java.io.File
import java.time.ZoneId
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

private const val HISTORY_SWIPE_MIN_DISTANCE_PX = 96f
private const val HISTORY_SWIPE_AXIS_LOCK = 1.6f

/** How often the running row redraws its elapsed time. */
private const val RUN_STATUS_TICK_MS = 100L

/** How long zoom and pan stay still before the presentation detail is drawn. */
private const val DETAIL_SETTLE_MS = 120L

/** How long a copy or export note stays under the canvas. */
private const val CANVAS_MESSAGE_MS = 5_000L

/** The description field. The instrumented IME test needs to reach it by name. */
internal const val DESCRIPTION_INPUT_TAG = "description_input"

/**
  * What the main action says, in both the in-flow button and the IME bar.
  *
  * It was a `const` that instrumentation read directly. It is a lookup now
  * because the word is the reader's, and the instrumentation asks for the
  * language it set up with rather than for a fixed string.
  */
internal fun drawActionLabel(strings: InkuStrings): String = strings.paint

/**
 * What the double tap goes to when the artwork is already at or above its own
 * size, so that 1:1 would be a zoom *out* and the gesture would look broken.
 */
private const val PRESENTATION_FALLBACK_ZOOM = 2.0f
internal const val PRESENTATION_PREFS_NAME = "presentation_preferences"
internal const val DDL3D_VIEW_MODE_KEY = "ddl3d.viewMode"
private const val PRESENTATION_CAPTION_VISIBLE_KEY = "caption_visible"
private val SvgViewBoxRegex = Regex("""\bviewBox\s*=\s*["']\s*[-+]?[0-9.]+\s+[-+]?[0-9.]+\s+([-+]?[0-9.]+)\s+([-+]?[0-9.]+)\s*["']""")
private val SvgWidthRegex = Regex("""\bwidth\s*=\s*["']\s*([-+]?[0-9.]+)""")
private val SvgHeightRegex = Regex("""\bheight\s*=\s*["']\s*([-+]?[0-9.]+)""")

internal enum class DeviceRotation {
    Portrait,
    LandscapeLeft,
    ReversePortrait,
    LandscapeRight,
}

private val DeviceRotation.clockwiseDegrees: Int
    get() = when (this) {
        DeviceRotation.Portrait -> 0
        DeviceRotation.LandscapeLeft -> 90
        DeviceRotation.ReversePortrait -> 180
        DeviceRotation.LandscapeRight -> 270
    }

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
    private const val CANDIDATE_PX = 512
    val renderer = AndroidDisplayRenderer()

    fun frames(svg: String, size: IntSize, rotationDegrees: Int) = run {
        val scale = minOf(1f, MAX_RENDER_PX.toFloat() / maxOf(size.width, size.height).toFloat())
        val width = maxOf(1, (size.width * scale).toInt())
        val height = maxOf(1, (size.height * scale).toInt())
        renderer.whole(svg, width, height, rotationDegrees)
    }

    fun candidateFrames(svg: String) = renderer.whole(svg, CANDIDATE_PX, CANDIDATE_PX)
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

/** [legacy]: the screens before the phone's, which only the instrumented tests still open. */
@Composable
fun InkuApp(viewModel: InkuViewModel = androidx.lifecycle.viewmodel.compose.viewModel(), legacy: Boolean = false) {
    val state by viewModel.state.collectAsState()
    val compositionRanges = remember {
        CompositionRangeTable.load { app.inku.mobile.pipeline.NativePipelineBridge.compositionRanges() }
    }
    val historyGridState = rememberLazyGridState()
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
    val deviceRotation = rememberDeviceRotation(enabled = state.canvasPresentationMode)
    val screenStates = rememberSaveableStateHolder()

    // One back key, one destination per screen state. Android's back always means
    // "up one level"; before this it meant "leave the app" from everywhere except
    // a dialog, so the full screen and the four tabs were one-way doors.
    val backTarget: (() -> Unit)? = when {
        state.pendingImageUploadConfirm != null -> viewModel::cancelImageUploadNotice
        state.quickDrawWaitVisible -> viewModel::hideQuickDrawWait
        state.quickDrawSheetOpen -> viewModel::closeQuickDrawSheet
        state.canvasFitQuestion != null -> viewModel::cancelCanvasFit
        state.discardConfirm != null -> viewModel::cancelDiscard
        // The new-instructions window is modal over every screen; while it draws, back does nothing.
        state.ddlNew != null -> viewModel::closeDdlNew
        // 3D goes back to 2D before anything else is left (Web's Esc).
        state.canvas3d && (state.canvasPresentationMode || (state.tab == AppTab.Compose && state.selectedHistory != null)) -> ({ viewModel.setCanvas3d(false) })
        state.canvasPresentationMode -> viewModel::exitCanvasPresentationMode
        state.confirmDdlOverwrite -> viewModel::cancelDdlOverwrite
        state.ddlEditorOpen -> viewModel::closeDdlEditor
        state.modelSelectionOpen -> viewModel::cancelModelSelection
        state.catalogSelectionOpen -> viewModel::cancelCatalogSelection
        state.canvasSelectionOpen -> viewModel::closeTransientPanel
        state.workActionsTarget != null -> viewModel::closeWorkActions
        state.workSketchTarget != null -> viewModel::closeWorkSketch
        state.compositionFormTarget != null -> viewModel::closeCompositionFormSheet
        state.workPlaceTarget != null -> viewModel::closeWorkPlaceSheet
        state.tab == AppTab.Settings && state.settingsPane != SettingsPane.Home ->
            ({ viewModel.setSettingsPane(SettingsPane.Home) })
        state.tab == AppTab.Settings -> viewModel::closeSettings
        // Up one level from 推敲 is the lineage it was opened on, not 制作.
        state.tab == AppTab.Lineage && state.refinementOpen -> viewModel::requestCloseRefinement
        // The map closes after 推敲 and before the work's context, and only while
        // it is on screen; what opens over it (a card's details, the colophon, a
        // menu) is a window of its own and takes the key first (Web's Esc, Build 1592).
        state.tab == AppTab.Lineage && state.lineageOverviewOpen && !state.lineageGraph?.nodes.isNullOrEmpty() ->
            viewModel::closeLineageOverview
        state.tab == AppTab.History && state.historySelectionMode -> ({ viewModel.setHistorySelectionMode(false) })
        // The trash is a view of Works; back returns to the works themselves
        // before leaving the tab, and the tab is not found in the trash next time.
        state.tab == AppTab.History && state.historyTrashView -> ({ viewModel.setHistoryTrashView(false) })
        state.workContextId != null && state.tab != AppTab.History -> viewModel::closeWorkContext
        state.tab != AppTab.History -> viewModel::openHome
        // The library screen is the root. Back leaves the app from here.
        else -> null
    }
    if (legacy) BackHandler(enabled = backTarget != null) { backTarget?.invoke() }

    val haptics = androidx.compose.ui.platform.LocalHapticFeedback.current
    LaunchedEffect(state.quickDrawHapticSerial) {
        if (state.quickDrawHapticSerial > 0) {
            haptics.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.LongPress)
        }
    }
    val darkTheme = resolveDarkTheme(state.uiTheme, isSystemInDarkTheme())
    val colorScheme = remember(darkTheme) { inkuColorScheme(darkTheme) }
    val extendedColors = remember(darkTheme) { inkuExtendedColors(darkTheme) }
    val phonePages by viewModel.phone.navigation.state.collectAsState()
    val phoneShowsPicture = !legacy && phonePages.path.lastOrNull()?.onBlack == true
    val hostView = androidx.compose.ui.platform.LocalView.current
    if (!hostView.isInEditMode) {
        SideEffect {
            val window = (hostView.context as? Activity)?.window ?: return@SideEffect
            val lightBars = !darkTheme && !state.canvasPresentationMode && !phoneShowsPicture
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
        LocalPlacement provides rememberPlacementPreview(state, viewModel),
        LocalDdlRangePreview provides viewModel::previewDdlRange,
    ) {
    val typography = remember(state.uiTextScale) { inkuTypography(state.uiTextScale) }
    MaterialTheme(colorScheme = colorScheme, typography = typography) {
        if (!legacy) {
            app.inku.mobile.ui.phone.PhoneRoot(state, viewModel)
            return@MaterialTheme
        }
        Scaffold(
            containerColor = MaterialTheme.colorScheme.background,
        ) { padding ->
            val contentPadding = if (state.canvasPresentationMode) PaddingValues(0.dp) else padding
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(contentPadding)
                    // `contentPadding` already holds the navigation bar, so
                    // without this `imePadding` adds the keyboard on top of an
                    // inset the keyboard covers -- a bar's worth of dead space
                    // between the content and the keys.
                    .consumeWindowInsets(contentPadding)
                    .imePadding()
                    .background(MaterialTheme.colorScheme.background),
            ) {
                // A full screen over a run that is waiting for an answer gives
                // way to the studio, which keeps the answer beside the work.
                if (state.quickDrawWaitVisible) {
                    DrawingWaitScreen(state, viewModel, modifier = Modifier.fillMaxSize())
                } else if (state.canvasPresentationMode && (state.presentationHistory != null || composeScreenLayout(state).presentationOnly)) {
                    WorkViewerScreen(state, viewModel, deviceRotation = deviceRotation, modifier = Modifier.fillMaxSize())
                } else {
                    screenStates.SaveableStateProvider("${state.tab}:${state.workContextId.orEmpty()}") {
                        when (state.tab) {
                            AppTab.Compose -> ComposeScreen(state, viewModel)
                            AppTab.History -> {
                                val history by viewModel.historyItems.collectAsState()
                                HistoryScreen(state, history, viewModel, historyGridState)
                            }
                            AppTab.Lineage -> LineageScreen(state, viewModel)
                            AppTab.Settings -> SettingsPanel(state, viewModel, modifier = Modifier.fillMaxSize().padding(Dimens.spaceL))
                        }
                    }
                }
                if (state.confirmDdlOverwrite) {
                    DdlOverwriteDialog(state, viewModel)
                }
                if (state.ddlEditorOpen) {
                    DdlEditorDialog(state, viewModel)
                }
                state.ddlNew?.let { draft -> DdlEditorDialog(state, viewModel, draft) }
                state.canvasFitQuestion?.let { CanvasFitDialog(it, viewModel) }
                if (state.quickDrawSheetOpen) {
            QuickDrawSheet(state, viewModel)
        }
        if (state.modelSelectionOpen) {
                    ModelSelectionDialog(state, viewModel)
                }
                if (state.catalogSelectionOpen) {
                    ColorCatalogSelectionDialog(state, viewModel)
                }
                if (state.canvasSelectionOpen) {
                    CanvasAspectSelectionDialog(state, viewModel)
                }
                state.workActionsTarget?.let { WorkActionsDialog(it, state, viewModel) }
                if (state.toolChangeOpen) ToolChangeDialog(state, viewModel, S)
                // After the dialogs it may be asked from, so it is drawn over them.
                state.discardConfirm?.let { DiscardConfirmDialog(it, viewModel) }
                state.workSketchTarget?.let { WorkSketchDialog(it, state, viewModel) }
                state.compositionFormTarget?.let { CompositionFormSheet(it, state, viewModel) }
                state.workPlaceTarget?.let { RefinementPlaceSheet(it, state, viewModel) }
                if (state.canvasSearchOpen) {
                    val history by viewModel.historyItems.collectAsState()
                    val byId = remember(history) { history.associateBy { it.id } }
                    CanvasWorkSearchDialog(
                        query = state.canvasSearchQuery, busy = state.canvasSearchBusy,
                        failed = state.canvasSearchFailed,
                        items = state.canvasSearchResultIds.mapNotNull(byId::get), language = state.uiLanguage,
                        onQuery = viewModel::setCanvasSearchQuery,
                        onSelect = viewModel::selectCanvasSearchResult,
                        onDismiss = viewModel::closeCanvasSearch,
                    )
                }
                if (state.replayOpen) {
                    state.replayComparison?.let { comparison ->
                        ReplayComparisonDialog(
                            originalSvg = comparison.originalSvg, replayedSvg = comparison.replayedSvg,
                            recordedVersion = comparison.recordedVersion, currentVersion = comparison.currentVersion,
                            renderWarnings = remember(comparison.result.renderMetadataJson) {
                                runCatching { RenderWarning.listFrom(JSONObject(comparison.result.renderMetadataJson)) }
                                    .getOrDefault(emptyList())
                            },
                            provisionalSeed = if (comparison.provisionalSeed) "0" else null,
                            saving = state.replaySaving, saved = state.replaySavedHistoryId != null,
                            error = state.replayError, language = state.uiLanguage,
                            onSave = viewModel::saveReplayComparison, onDismiss = viewModel::closeReplayComparison,
                        )
                    } ?: AlertDialog(
                        onDismissRequest = viewModel::closeReplayComparison,
                        title = { Text(savedWorkParityStrings(state.uiLanguage).replayTitle) },
                        text = { Text(state.replayError ?: S.working) },
                        confirmButton = { TextButton(onClick = viewModel::closeReplayComparison) { Text(S.close) } },
                    )
                }
                if (state.pendingImageUploadConfirm != null) {
                    val isEn = state.uiLanguage.isEnglish
                    AlertDialog(
                        onDismissRequest = viewModel::cancelImageUploadNotice,
                        title = {
                            Text(S.imageUploadNoticeTitle)
                        },
                        text = {
                            Text(S.imageUploadNoticeBody)
                        },
                        confirmButton = {
                            TextButton(onClick = viewModel::confirmImageUploadNotice) {
                                Text(S.continueAction)
                            }
                        },
                        dismissButton = {
                            TextButton(onClick = viewModel::cancelImageUploadNotice) {
                                Text(S.cancel)
                            }
                        },
                    )
                }
            }
        }
    }
    }
}

@Composable
private fun DiscardConfirmDialog(confirm: DiscardConfirm, viewModel: InkuViewModel) {
    AlertDialog(
        onDismissRequest = viewModel::cancelDiscard,
        title = { Text(if (confirm is DiscardConfirm.Candidates) S.discardCandidatesTitle else S.discardInstructionsTitle) },
        text = { Text(if (confirm is DiscardConfirm.Candidates) S.discardCandidatesBody(confirm.count) else S.discardInstructionsBody) },
        confirmButton = { TextButton(onClick = viewModel::confirmDiscard) { Text(S.discard) } },
        dismissButton = { TextButton(onClick = viewModel::cancelDiscard) { Text(S.cancel) } },
    )
}

@Composable
private fun CanvasFitDialog(question: app.inku.mobile.data.model.CanvasFitQuestion, viewModel: InkuViewModel) {
    val aspect = CanvasAspects.find(question.paperId)
    AlertDialog(
        onDismissRequest = viewModel::cancelCanvasFit,
        text = { Text(S.canvasFitMessage(question.basis.label, "${CanvasAspects.labelFor(question.paperId)} ${aspect?.ratioLabel.orEmpty()}")) },
        confirmButton = { TextButton(onClick = { viewModel.answerCanvasFit(true) }) { Text(S.canvasFitRun) } },
        dismissButton = {
            Column(horizontalAlignment = Alignment.End) {
                TextButton(onClick = { viewModel.answerCanvasFit(false) }) { Text(S.canvasFitStretch) }
                TextButton(onClick = viewModel::cancelCanvasFit) { Text(S.cancel) }
            }
        },
    )
}

@Composable
private fun DdlOverwriteDialog(state: InkuUiState, viewModel: InkuViewModel) {
    val preview = LocalPlacement.current
    val submission = preview.submission(state)
    AlertDialog(
        onDismissRequest = viewModel::cancelDdlOverwrite,
        title = { Text(S.ddlOverwriteTitle) },
        text = {
            Column {
                Text(S.ddlOverwriteBody)
                preview.Notice(state)
            }
        },
        confirmButton = {
            TextButton(onClick = viewModel::confirmDdlOverwriteRegenerate) {
                Text(S.ddlOverwriteRedraw)
            }
        },
        dismissButton = {
            Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                TextButton(onClick = viewModel::cancelDdlOverwrite) {
                    Text(S.cancel)
                }
                TextButton(enabled = submission != null, onClick = {
                    submission?.let(viewModel::confirmDdlOverwriteRenderEdited)
                }) {
                    Text(S.drawFromDdl)
                }
            }
        },
    )
}

@Composable
internal fun WorkPlacementActions(item: HistoryItemEntity, state: InkuUiState, viewModel: InkuViewModel) {
    val useDraft = state.usesPlacementDraft(item)
    val live = LocalPlacement.current
    val ja = S.code == "ja"
    val strings = S
    val paper = if (useDraft) live.paper else remember(item.id) { PlacementPaperState() }
    var saved by remember(item.id, useDraft, state.selectedModelId) { mutableStateOf<PlacementEditor?>(null) }
    var failure by remember(item.id) { mutableStateOf<String?>(null) }
    LaunchedEffect(item.id, useDraft, state.selectedModelId) {
        if (useDraft) return@LaunchedEffect
        val source = item.normalizedDdl?.takeIf(DdlSource::hasBody) ?: return@LaunchedEffect
        try {
            saved = viewModel.placementEditor(source, false, null, item)
        } catch (cancelled: kotlinx.coroutines.CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = placementFailureText(error, strings)
        }
    }
    (if (useDraft) live.failure else failure)?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    val editor = (if (useDraft) live.editor else saved) ?: return
    if (editor.marks.isEmpty()) return
    Text(placementText("placement", ja), style = MaterialTheme.typography.titleSmall)
    if (paper.error) Text(placementText("error", ja), color = MaterialTheme.colorScheme.error)
    PlacementControls(editor, item, canvasAspectRatio(item.canvasAspect ?: state.selectedCanvasAspect), ja, selectedModelLabel(state),
        paper, paper.selected, !state.isRunning, select = { paper.selected = it.index },
        apply = { answer ->
            paper.error = answer == null
            if (answer != null) viewModel.editPlacement(item, editor.source, answer, null)
        },
        reposition = { indices ->
            viewModel.editPlacement(item, editor.source, null, PlacementSubmission(editor.source,
                state.placementDraft.takeIf { useDraft }, indices, editor.pending))
        }, menu = true)
}

/** All saved-work entrances share this menu and the same immutable target. */
@Composable
private fun WorkActionsDialog(item: HistoryItemEntity, state: InkuUiState, viewModel: InkuViewModel) {
    var confirmTrash by remember(item.id) { mutableStateOf(false) }
    WorkActionsBottomSheet(
        item = item,
        state = state,
        viewModel = viewModel,
        onRequestTrash = { confirmTrash = true },
    )
    if (confirmTrash) ConfirmDialog(
        message = S.confirmTrash(1),
        onConfirm = { confirmTrash = false; viewModel.closeWorkActions(); viewModel.trashWork(item) },
        onDismiss = { confirmTrash = false },
    )
}

@Composable
private fun WorkSketchDialog(item: HistoryItemEntity, state: InkuUiState, viewModel: InkuViewModel) {
    WorkSketchBottomSheet(item = item, state = state, viewModel = viewModel)
}

/**
 * The instructions window. With [draft] it is the 指示書から新規作成 window (Web
 * `DdlEditorDialog` mode `new`, Swift `NewDdlAuthoringSheet`): its text, its
 * imports and its readings are the draft's, and nothing of the studio's
 * instructions, work, run or range preview is read or written.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DdlEditorDialog(state: InkuUiState, viewModel: InkuViewModel, draft: DdlNewDraft? = null) {
    val newMode = draft != null
    val initialSource = draft?.text ?: state.ddl
    // A new work has no saved work: no saved instructions, no artwork, no language of its own.
    val work = if (newMode) null else state.selectedHistory
    val editorState = androidx.compose.foundation.text.input.rememberTextFieldState(
        initialSource, initialSelection = TextRange(initialSource.length),
    )
    val table = LocalCompositionRangeTable.current
    val session = remember(table) { DdlRangeEditorSession(table) }
    val synchronization = remember { DdlEditorSynchronization(initialSource) }
    var focused by remember { mutableStateOf(false) }
    var rangeStatus by remember { mutableStateOf(DdlEditorRangeStatus()) }
    val editorValue = TextFieldValue(editorState.text.toString(), editorState.selection, editorState.composition)
    var pluginCalls by remember { mutableStateOf(emptyList<PluginEditorCall>()) }
    var pluginEntries by remember { mutableStateOf(emptyList<org.json.JSONObject>()) }
    val uiLanguageCode = LocalUiLanguage.current.code
    val pluginLanguage = remember(editorValue.text, work?.normalizedDdl, work?.instructionLangResolved, uiLanguageCode) {
        InstructionLanguages.ofDdl(editorValue.text, work?.normalizedDdl,
            work?.instructionLangResolved, uiLanguageCode)
    }
    // While typing, the last results stay until the new ones arrive (before,
    // every keystroke cleared the error lines and the `{` buttons). They are
    // cleared at once only when the work or the run they were read for changes.
    // The new window reads as a new work with its own imports; the studio's work and run are not its keys.
    // A plugin package added, deleted or switched reads the words again in either window.
    val pluginContext = if (newMode) listOf(pluginLanguage, true, state.bundledPluginsEnabled, state.pluginPackagesRevision, draft?.importedPlugins)
    else listOf(pluginLanguage, state.selectedHistory?.id, state.lineageDetached, state.bundledPluginsEnabled,
        state.pluginPackagesRevision, state.pipelineView?.executionId, state.pipelineView?.sequence)
    var pluginContextShown by remember { mutableStateOf<List<Any?>?>(null) }
    LaunchedEffect(editorValue.text, pluginContext) {
        if (pluginContextShown != pluginContext) {
            pluginCalls = emptyList()
            pluginEntries = emptyList()
        }
        kotlinx.coroutines.delay(250)
        // Read inside the guard: an answer missing a field shows nothing rather
        // than ending the app from this effect.
        val parsed = runCatching {
            val output = viewModel.pluginEditorAnalysis(editorValue.text, pluginLanguage, newDraft = newMode)
            if (output?.optString("schema") != "inku.plugin-calls.v1" || output.has("error")) return@runCatching null
            val calls = output.optJSONArray("calls") ?: org.json.JSONArray()
            val readCalls = (0 until calls.length()).mapNotNull { calls.optJSONObject(it) }.map {
                val candidates = it.optJSONArray("candidates") ?: org.json.JSONArray()
                PluginEditorCall(it.getInt("start_utf16"), it.getInt("end_utf16"), it.optString("text"), it.optString("status"), it.optString("suggestion").takeIf(String::isNotEmpty),
                    (0 until candidates.length()).map { index -> candidates.getString(index) })
            }
            val entries = output.optJSONArray("entries") ?: org.json.JSONArray()
            readCalls to (0 until entries.length()).mapNotNull { entries.optJSONObject(it) }
        }.getOrElse { error ->
            if (error is kotlinx.coroutines.CancellationException) throw error
            null
        }
        pluginCalls = parsed?.first.orEmpty()
        pluginEntries = parsed?.second.orEmpty()
        pluginContextShown = pluginContext
    }
    val editorContext = if (newMode) listOf<Any?>(true)
    else listOf(state.selectedHistory?.id, state.lineageDetached,
        state.pipelineView?.executionId, state.pipelineView?.sequence)
    val paper = remember(editorContext) { PlacementPaperState() }
    val typing = WindowInsets.isImeVisible && focused
    var controlsHeight by remember(editorContext) { mutableIntStateOf(0) }
    val editorFocus = LocalFocusManager.current
    var newRecord by remember(editorContext) { mutableStateOf<String?>(null) }
    val placementRecord = if (newMode) newRecord else state.placementDraft
    var movedRecord by remember(editorContext, placementRecord, editorValue.text) { mutableStateOf<String?>(null) }
    fun draftRecord(value: String?) {
        if (newMode) newRecord = value else viewModel.setPlacementDraft(value)
    }
    val placementStrings = S
    val placementKey = listOf(editorContext, pluginContext, state.selectedCanvasAspect, state.selectedModelId,
        state.selectedCatalogId, state.selectedStage2ModelId, placementRecord, editorValue.text, state.isDrawing)
    var placementFailure by remember(placementKey) { mutableStateOf<String?>(null) }
    var placement by remember(placementKey) { mutableStateOf<PlacementEditor?>(null) }
    LaunchedEffect(placementKey) {
        if (!DdlSource.hasBody(editorValue.text) || state.isDrawing) return@LaunchedEffect
        kotlinx.coroutines.delay(140)
        placement = try {
            viewModel.placementEditor(editorValue.text, newMode, placementRecord)
        } catch (error: kotlinx.coroutines.CancellationException) {
            throw error
        } catch (error: Exception) {
            placementFailure = placementFailureText(error, placementStrings)
            null
        }
    }
    val selectedMark = placement?.marks?.firstOrNull { editorValue.selection.start in it.start until it.end }
    session.onMove = { source, index, opened ->
        val answer = runCatching { placement.moveNumbers(source, index, opened) }
            .onFailure { placementFailure = placementFailureText(it, placementStrings) }.getOrNull()
        answer?.optJSONObject("placement_record")?.let { movedRecord = it.toString(); draftRecord(movedRecord) }
        answer?.optString("source")
    }
    var vocabularyOpen by remember { mutableStateOf(false) }
    var vocabularyQuery by remember { mutableStateOf("") }
    val lang = LocalUiLanguage.current
    val opening = LocalPlacement.current.editor.takeUnless { newMode }
    val presentation = rememberDdlPresentation(editorValue.text, placement ?: opening, editorContext,
        lang.code == "ja", editorValue.composition != null)
    val vocabularyTokens = rememberDdlVocabularyTokens(lang)
    val allVocabularyWords = remember(vocabularyTokens) { vocabularyTokens.map { it.word } }
    val detectedWords = remember(editorValue.text, vocabularyTokens) {
        val drawn = withoutDdlTitleLines(editorValue.text)
        vocabularyTokens.filter { drawn.contains(it.word) }
    }
    val selectedWord = remember(editorValue.selection, editorValue.text, vocabularyTokens) {
        selectedVocabularyToken(editorValue, vocabularyTokens)
    }
    val filteredGroups = remember(vocabularyQuery, lang) {
        val query = vocabularyQuery.trim()
        val groups = saijikiGroups(lang)
        if (query.isBlank()) {
            groups
        } else {
            groups.mapNotNull { group ->
                val words = group.words.filter { word ->
                    word.contains(query, ignoreCase = true) ||
                        group.label.contains(query, ignoreCase = true) ||
                        group.en.contains(query, ignoreCase = true)
                }
                if (words.isEmpty()) null else group.copy(words = words)
            }
        }
    }
    fun syncEditor(leaving: Boolean = false) {
        val raw = editorState.text.toString()
        placement?.takeIf { it.source == raw }?.let { checked ->
            val update = session.update(DdlEditorSnapshot(raw, editorState.selection,
                editorState.composition, focused && !leaving, !viewModel.state.value.isDrawing), checked)
            if (update.names.isNotEmpty()) editorState.edit { update.applyTo(this) }
            rangeStatus = update.status
        }
        val source = editorState.text.toString()
        synchronization.publish(source, !viewModel.state.value.isDrawing)
            ?.let(if (newMode) viewModel::setDdlNewText else viewModel::setDdl)
    }
    fun submitPlacement(indices: List<Int>? = null) {
        val checked = placement ?: return
        syncEditor(leaving = true)
        if (checked.source != editorState.text.toString() || rangeStatus.invalid) return
        val submission = PlacementSubmission(checked.source, movedRecord ?: placementRecord, indices, checked.pending)
        if (newMode) viewModel.drawNewDdl(submission) else viewModel.drawFromDdl(submission)
    }
    LaunchedEffect(editorState, session, focused, state.isDrawing, placement) {
        androidx.compose.runtime.snapshotFlow {
            DdlEditorSnapshot(editorState.text.toString(), editorState.selection, editorState.composition, focused, !state.isDrawing)
        }.collect { syncEditor() }
    }
    LaunchedEffect(if (newMode) draft?.text else state.ddl, editorState.composition) {
        val outside = if (newMode) (viewModel.state.value.ddlNew?.text ?: return@LaunchedEffect) else viewModel.state.value.ddl
        synchronization.external(outside, editorState.composition != null)?.let { source ->
            session.reset()
            editorState.edit {
                val nextSelection = TextRange(selection.start.coerceAtMost(source.length), selection.end.coerceAtMost(source.length))
                replace(0, length, source)
                selection = nextSelection
            }
        }
    }
    fun closeEditor(askToDiscard: Boolean = true) {
        syncEditor(leaving = true)
        // The new window asks nothing: キャンセル lets its draft go (Swift, Web).
        if (newMode) viewModel.closeDdlNew() else viewModel.closeDdlEditor(askToDiscard)
    }
    val context = LocalContext.current
    val importScope = rememberCoroutineScope()
    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        importScope.launch {
            val text = runCatching { readDdlImportText(context, uri) }.getOrNull()
            if (text == null) {
                viewModel.ddlImportFailed()
                return@launch
            }
            if (!viewModel.importDdlFile(text)) return@launch
            val imported = viewModel.state.value.ddlNew?.text ?: return@launch
            session.reset()
            draftRecord(null)
            synchronization.adopt(imported)
            editorState.edit {
                replace(0, length, imported)
                selection = TextRange(imported.length)
            }
        }
    }
    fun insertVocabulary(word: String) {
        if (viewModel.state.value.isDrawing) return
        val current = TextFieldValue(editorState.text.toString(), editorState.selection)
        val inserted = insertWordAtSelection(current, word)
        val change = DdlSourceChange.between(current.text, inserted.text)
        editorState.edit {
            if (change != null) replace(change.start, change.end, change.replacement)
            selection = inserted.selection
        }
    }
    fun selectVocabulary(word: String) {
        val current = TextFieldValue(editorState.text.toString(), editorState.selection)
        val selected = selectNextWordOccurrence(current, word)
        editorState.edit { selection = selected.selection }
    }
    Dialog(
        onDismissRequest = ::closeEditor,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .imePadding()
                .padding(Dimens.spaceL),
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
            tonalElevation = Dimens.spaceM,
        ) {
            Column(
                modifier = Modifier.fillMaxSize().padding(Dimens.spaceM),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                if (draft != null) {
                    DdlNewWindowHead(state, viewModel, draft, drawEnabled = !state.ddlNewBlocked() &&
                        DdlSource.hasBody(editorValue.text) && !rangeStatus.invalid && placement != null,
                        onImport = { importLauncher.launch(arrayOf("application/json", "text/*", "application/octet-stream")) },
                        onCancel = { closeEditor() },
                        onDraw = {
                            // Keep the window open until the fit question is answered and the drawing ends.
                            submitPlacement()
                        })
                } else Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                ) {
                    Text(S.ddlEdit, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.weight(1f))
                    val savedDdl = state.selectedHistory?.normalizedDdl
                    val canDiscardEdits = !state.isDrawing && savedDdl != null && (placementRecord != null || editorValue.text != savedDdl)
                    if (savedDdl != null) {
                        TextButton(
                            onClick = {
                                session.reset()
                                draftRecord(null)
                                synchronization.adopt(savedDdl)
                                editorState.edit {
                                    replace(0, length, savedDdl)
                                    selection = TextRange(savedDdl.length)
                                }
                                viewModel.setDdl(savedDdl)
                            },
                            enabled = canDiscardEdits,
                        ) {
                            IconBeside("btn-discard") { Text(S.discardEdits) }
                        }
                    }
                    TextButton(onClick = ::closeEditor) {
                        Text(S.close)
                    }
                    TextButton(
                        onClick = {
                            // Keep the editor open until the fit question is answered.
                            submitPlacement()
                        },
                        modifier = Modifier.testTag("placement-draw"),
                        enabled = !state.isDrawing && !rangeStatus.invalid && placement != null && DdlSource.hasBody(state.ddl),
                    ) {
                        // The name the note above uses for it, rather than the
                        // tab's (「描画」, and "Work" in English).
                        IconBeside("btn-replay-ddl") { Text(S.drawFromDdl) }
                    }
                }
                if (!typing || selectedWord != null) DdlSelectedVocabularyHeader(selectedWord)
                if (typing && rangeStatus.active == null && !rangeStatus.invalid) {
                    // Leave room for the lines around the caret when no frame needs a preview.
                } else if (newMode) {
                    // Web `DdlRangePreview` without an artwork, Swift DdlEditorDialogLayout.swift:106.
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            Modifier.size(Dimens.ddlEditorPreviewSize)
                                .border(Dimens.hairline, MaterialTheme.colorScheme.outline, RoundedCornerShape(Dimens.radiusCard))
                                .padding(Dimens.spaceXs),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(S.ddlEditorNoArtwork, style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
                        }
                        Text(
                            text = when {
                                rangeStatus.invalid -> S.rangeInvalid
                                rangeStatus.active != null -> S.rangeEditNote
                                else -> S.ddlRangeCursorHint
                            },
                            modifier = Modifier.weight(1f),
                            style = MaterialTheme.typography.labelSmall,
                            color = if (rangeStatus.invalid) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else state.selectedHistory?.let { item ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        ArtworkPreview(
                            item,
                            rangeBounds = rangeStatus.bounds,
                            fitArtwork = true,
                            modifier = Modifier.size(Dimens.ddlEditorPreviewSize),
                        )
                        Text(
                            text = when {
                                rangeStatus.invalid -> S.rangeInvalid
                                rangeStatus.active != null -> S.rangeEditNote
                                else -> S.ddlRangeCursorHint
                            },
                            modifier = Modifier.weight(1f),
                            style = MaterialTheme.typography.labelSmall,
                            color = if (rangeStatus.invalid) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } ?: if (rangeStatus.active != null || rangeStatus.invalid) {
                    Text(
                        if (rangeStatus.invalid) S.rangeInvalid else S.rangeEditNote,
                        modifier = Modifier.fillMaxWidth(),
                        style = MaterialTheme.typography.labelSmall,
                        color = if (rangeStatus.invalid) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else Unit
                if (presentation == null && placementFailure == null && !state.isDrawing &&
                    initialSource.isNotBlank() && editorValue.text == initialSource && !focused && DdlSource.hasBody(initialSource)) {
                    Box(Modifier.fillMaxWidth().weight(1f), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
                } else DdlRangeEditor(
                    state = editorState,
                    focused = focused,
                    onFocusChanged = { focused = it },
                    modifier = Modifier.fillMaxWidth().weight(1f),
                    readOnly = state.isDrawing,
                    tokens = vocabularyTokens,
                    presentation = presentation ?: DdlPresentation(editorValue.text, emptyList(), emptyList()),
                    onBadge = { index ->
                        placement?.marks?.find { it.index == index }?.let { mark ->
                            editorState.edit { selection = TextRange(mark.start + 1) }
                        }
                    },
                    selectedPlacement = selectedMark,
                    pluginCalls = pluginCalls,
                    onWordTap = {
                        val current = TextFieldValue(editorState.text.toString(), editorState.selection)
                        val selected = selectVocabularyAtOffset(current, current.selection.start, allVocabularyWords)
                        if (current.selection != selected.selection) editorState.edit { selection = selected.selection }
                    },
                )
                placementFailure?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                if (placement == null && typing && placementFailure == null && controlsHeight > 0) {
                    Spacer(Modifier.height(with(LocalDensity.current) { controlsHeight.toDp() }))
                }
                placement?.let { editor ->
                    Column(Modifier.onSizeChanged { controlsHeight = it.height }) {
                        PlacementControls(editor, work?.takeUnless { state.lineageDetached },
                            canvasAspectRatio(work?.canvasAspect ?: state.selectedCanvasAspect), lang.code == "ja",
                            selectedModelLabel(state), paper, selectedMark?.index, !state.isDrawing && !rangeStatus.invalid && editorState.composition == null,
                            select = { mark ->
                                editorFocus.clearFocus()
                                editorState.edit { selection = TextRange(mark.start + 1) }
                            },
                            apply = { answer ->
                                placementFailure = if (answer == null) placementText("error", lang.code == "ja") else null
                                answer?.optJSONObject("placement_record")?.let { draftRecord(it.toString()) }
                                (answer?.opt("source") as? String)?.let { next ->
                                    session.reset()
                                    editorState.edit {
                                        val cursor = selection.start.coerceAtMost(next.length)
                                        replace(0, length, next)
                                        selection = TextRange(cursor)
                                    }
                                    syncEditor()
                                }
                            },
                            reposition = { submitPlacement(it) },
                        )
                    }
                }
                pluginCalls.filter { it.status != "resolved" }.forEach { call ->
                    Text("${call.text}: ${S.pluginEditorReason(call.status, call.suggestion, call.candidates)}",
                        color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.labelSmall)
                }
                if (focused && editorState.selection.collapsed && editorState.composition == null) {
                    val cursor = editorState.selection.start.coerceIn(0, editorValue.text.length)
                    val before = editorValue.text.substring(0, cursor)
                    val open = maxOf(before.lastIndexOf('｛'), before.lastIndexOf('{'))
                    if (open >= 0 && before.substring(open + 1).none { it in "｝}\n\r" }) {
                        val query = before.substring(open + 1)
                        val field = if (pluginLanguage == "en") "written_en" else "written_ja"
                        val matches = pluginEntries.filter { entry -> pluginCompletionMatches(entry, query) }
                        if (matches.isNotEmpty()) WrapRow {
                            matches.forEach { entry ->
                                val written = entry.optString(field)
                                SecondarySmallButton(written, onClick = {
                                    editorState.edit {
                                        val end = pluginCompletionEnd(asCharSequence().toString(), cursor)
                                        replace(open, end, written); selection = TextRange(open + written.length)
                                    }
                                }, enabled = !state.isDrawing)
                            }
                        }
                    }
                }
                DdlVocabularyBar(
                    open = vocabularyOpen,
                    query = vocabularyQuery,
                    groups = filteredGroups,
                    detectedWords = detectedWords,
                    selectedWord = selectedWord,
                    ddlLanguage = InstructionLanguages.ofDdl(editorValue.text,
                        work?.normalizedDdl, work?.instructionLangResolved, lang.code),
                    tokenForWord = { word -> vocabularyTokens.firstOrNull { it.word == word } },
                    onToggle = { vocabularyOpen = !vocabularyOpen },
                    onQueryChange = { vocabularyQuery = it },
                    onInsert = ::insertVocabulary,
                    onSelectDetected = ::selectVocabulary,
                )
            }
        }
    }
}

/**
 * The head of the new-instructions window: its title and subtitle, the file
 * button with what it read, and キャンセル・描画する. While the drawing runs,
 * the run's progress and its stop take the buttons' place (Web
 * DdlEditorDialog.svelte:197-211, Swift DdlAuthoringEditorSheet.swift:126-133).
 */
@Composable
private fun DdlNewWindowHead(
    state: InkuUiState,
    viewModel: InkuViewModel,
    draft: DdlNewDraft,
    drawEnabled: Boolean,
    onImport: () -> Unit,
    onCancel: () -> Unit,
    onDraw: () -> Unit,
) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
        Text(S.ddlNewDialogTitle, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
        Text(S.ddlNewDialogSubtitle, style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        ) {
            TextButton(onClick = onImport, enabled = !state.isRunning) { Text(S.ddlImportFile) }
            Column(Modifier.weight(1f)) {
                draft.importNotice?.let {
                    Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                draft.importError?.let {
                    Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.error)
                }
            }
        }
        draft.drawError?.let {
            Text(it, modifier = Modifier.fillMaxWidth(), style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.error)
        }
        if (state.isDrawing) {
            RunStatusRow(state, viewModel)
        } else {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs, Alignment.End),
            ) {
                TextButton(onClick = onCancel) { Text(S.cancel) }
                TextButton(onClick = onDraw, enabled = drawEnabled) {
                    IconBeside("btn-paint") { Text(S.paint) }
                }
            }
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

@Composable
internal fun DdlSelectedVocabularyHeader(selectedWord: DdlVocabularyToken?) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Text(
            S.selected,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        if (selectedWord != null) {
            DdlVocabularyPill(token = selectedWord, selected = true, onClick = {})
            Text(
                S.candidateTapToReplace,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        } else {
            Text(
                S.tapSaijikiWord,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

private fun insertWordAtSelection(value: TextFieldValue, word: String): TextFieldValue {
    val start = minOf(value.selection.start, value.selection.end).coerceIn(0, value.text.length)
    val end = maxOf(value.selection.start, value.selection.end).coerceIn(0, value.text.length)
    val prefix = value.text.substring(0, start)
    val suffix = value.text.substring(end)
    val leading = if (prefix.isBlank() || prefix.endsWith(" ") || prefix.endsWith("\n")) "" else " "
    val trailing = if (suffix.isBlank() || suffix.startsWith(" ") || suffix.startsWith("\n")) "" else " "
    val inserted = leading + word + trailing
    val nextText = prefix + inserted + suffix
    val cursor = (prefix.length + inserted.length).coerceIn(0, nextText.length)
    return TextFieldValue(nextText, selection = TextRange(cursor))
}

private fun selectNextWordOccurrence(value: TextFieldValue, word: String): TextFieldValue {
    if (word.isBlank() || value.text.isBlank()) return value
    val from = maxOf(value.selection.end, 0).coerceAtMost(value.text.length)
    val next = value.text.indexOf(word, startIndex = from).takeIf { it >= 0 }
        ?: value.text.indexOf(word).takeIf { it >= 0 }
        ?: return value
    return value.copy(selection = TextRange(next, next + word.length))
}

private fun selectVocabularyAtOffset(value: TextFieldValue, offset: Int, words: List<String>): TextFieldValue {
    if (value.text.isBlank()) return value
    val caret = offset.coerceIn(0, value.text.length)
    val match = words.firstNotNullOfOrNull { word ->
        if (word.isBlank()) return@firstNotNullOfOrNull null
        var start = value.text.indexOf(word)
        while (start >= 0) {
            val end = start + word.length
            if (caret in start..end) return@firstNotNullOfOrNull start to end
            start = value.text.indexOf(word, startIndex = end)
        }
        null
    } ?: return value
    return value.copy(selection = TextRange(match.first, match.second))
}

private fun selectedVocabularyToken(value: TextFieldValue, tokens: List<DdlVocabularyToken>): DdlVocabularyToken? {
    if (value.selection.collapsed) return null
    val start = minOf(value.selection.start, value.selection.end).coerceIn(0, value.text.length)
    val end = maxOf(value.selection.start, value.selection.end).coerceIn(0, value.text.length)
    val selected = value.text.substring(start, end)
    return tokens.firstOrNull { it.word == selected }
}

@Composable
private fun DdlVocabularyBar(
    open: Boolean,
    query: String,
    groups: List<SaijikiGroup>,
    detectedWords: List<DdlVocabularyToken>,
    selectedWord: DdlVocabularyToken?,
    ddlLanguage: String,
    tokenForWord: (String) -> DdlVocabularyToken?,
    onToggle: () -> Unit,
    onQueryChange: (String) -> Unit,
    onInsert: (String) -> Unit,
    onSelectDetected: (String) -> Unit,
) {
    val uiLanguage = LocalUiLanguage.current
    var activePreview by remember(uiLanguage, ddlLanguage) { mutableStateOf<SaijikiPreview?>(null) }
    val generatedPreviews by rememberSaijikiPreviewEntries()
    fun selectPreview(group: SaijikiGroup, word: String) {
        activePreview = previewForSaijikiWord(group, word, uiLanguage, ddlLanguage, generatedPreviews)
    }
    val alternativeTokens = remember(selectedWord) {
        selectedWord?.let { selected ->
            selected.group.words
                .filter { it != selected.word }
                .mapNotNull(tokenForWord)
        }.orEmpty()
    }
    val prioritizedDetectedWords = remember(detectedWords, selectedWord, alternativeTokens) {
        if (selectedWord == null) {
            detectedWords
        } else {
            (alternativeTokens + detectedWords)
                .distinctBy { it.word }
                .filter { it.word != selectedWord.word }
        }
    }
    val prioritizedGroups = remember(groups, selectedWord, uiLanguage) {
        saijikiGroupBundles(groups, uiLanguage, selectedWord?.group?.key)
    }
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            MiniPill(if (open) S.materialsClose else S.materials, selected = open, onClick = onToggle)
            if (selectedWord != null) {
                DdlVocabularyPill(token = selectedWord, selected = true, onClick = {
                    selectPreview(selectedWord.group, selectedWord.word)
                    onSelectDetected(selectedWord.word)
                })
                Text(S.replaceSuffix, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            } else {
                Text(
                    S.tapWordToSelect,
                    modifier = Modifier.weight(1f),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (prioritizedDetectedWords.isNotEmpty()) {
            WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
                prioritizedDetectedWords.take(12).forEach { token ->
                    DdlVocabularyPill(token = token, selected = token.word == selectedWord?.word, onClick = {
                        selectPreview(token.group, token.word)
                        onSelectDetected(token.word)
                    })
                }
            }
        }
        if (open) {
            Surface(
                color = MaterialTheme.colorScheme.surfaceVariant,
                shape = RoundedCornerShape(Dimens.radiusCard),
                modifier = Modifier.fillMaxWidth().heightIn(max = Dimens.vocabularyBarMaxHeight),
            ) {
                Column(
                    modifier = Modifier.padding(Dimens.spaceM).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    DenseSingleLineInput(
                        value = query,
                        onValueChange = onQueryChange,
                        placeholder = S.search,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    prioritizedGroups.forEach { bundle ->
                        Text(bundle.label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        bundle.groups.forEach { group ->
                            Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                                SaijikiCategoryHeading(
                                    group.key,
                                    if (selectedWord?.group?.label == group.label) S.groupAlternatives(group.label) else group.label,
                                )
                                WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
                                    group.words.forEach { word ->
                                        val token = tokenForWord(word)
                                        if (token != null) {
                                            DdlVocabularyPill(token = token, onClick = {
                                                selectPreview(group, word)
                                                onInsert(word)
                                            })
                                        } else {
                                            MiniPill(word, onClick = {
                                                selectPreview(group, word)
                                                onInsert(word)
                                            })
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if (open || activePreview != null) SaijikiPreviewCard(activePreview, uiLanguage)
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

@Composable
private fun ModelSelectionDialog(state: InkuUiState, viewModel: InkuViewModel) {
    AlertDialog(
        onDismissRequest = viewModel::cancelModelSelection,
        title = { Text(S.modelSelection) },
        text = {
            Column(
                modifier = Modifier.fillMaxWidth().heightIn(max = Dimens.modelDialogMaxHeight).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
            ) {
                WebStyleModelStageEditor(
                    title = S.drawingModel,
                    sub = S.stagesShared,
                    state = state,
                    selectedModelId = state.selectedModelId,
                    onSelectModel = viewModel::setSelectedModel,
                )
            }
        },
        confirmButton = {
            TextButton(onClick = viewModel::confirmModelSelection) {
                Text("OK")
            }
        },
        dismissButton = {
            TextButton(onClick = viewModel::cancelModelSelection) {
                Text(S.cancel)
            }
        },
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ColorCatalogSelectionDialog(state: InkuUiState, viewModel: InkuViewModel) {
    val autoSelected = state.selectedCatalogId == CatalogSelection.AUTO_ID
    val current = ColorCatalogs.get(state.selectedCatalogId)
    val isEn = LocalUiLanguage.current.isEnglish
    ModalBottomSheet(onDismissRequest = viewModel::cancelCatalogSelection) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceXl),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Text(
                    S.colorCatalog,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = viewModel::cancelCatalogSelection) { Text(S.cancel) }
                TextButton(onClick = viewModel::confirmCatalogSelection) { Text(S.confirm) }
            }
            Surface(
                modifier = Modifier.fillMaxWidth().clickable { viewModel.setCatalog(CatalogSelection.AUTO_ID) },
                shape = RoundedCornerShape(Dimens.radiusCard),
                color = if (autoSelected) LocalInkuColors.current.activeRowTint else MaterialTheme.colorScheme.surface,
                border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
            ) {
                Row(
                    modifier = Modifier.padding(Dimens.spaceM),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(S.colorCatalogAuto, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                        Text(S.colorCatalogAutoDescription, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    if (autoSelected) Text("✓", color = MaterialTheme.colorScheme.secondary)
                }
            }
            ColorCatalogs.all.forEach { catalog ->
                val active = catalog.id == state.selectedCatalogId
                Surface(
                    modifier = Modifier.fillMaxWidth().clickable { viewModel.setCatalog(catalog.id) },
                    shape = RoundedCornerShape(Dimens.radiusCard),
                    color = if (active) LocalInkuColors.current.activeRowTint else MaterialTheme.colorScheme.surface,
                    border = BorderStroke(
                        Dimens.hairline,
                        if (active) MaterialTheme.colorScheme.primary else LocalInkuColors.current.cardHairline,
                    ),
                ) {
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
                        verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(catalog.name, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                                Text(
                                    if (isEn) catalog.sub else catalog.subJa,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            if (active) Text("✓", color = MaterialTheme.colorScheme.secondary)
                        }
                        SwatchStrip(catalog.swatches)
                        if (catalog.paletteNamesJa.isNotEmpty()) {
                            Text(
                                catalog.paletteNamesJa.joinToString(S.paletteNameSeparator),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
            if (autoSelected) {
                SettingsSectionHeader(S.colorCatalogAuto.uppercase(), S.catalogDetail)
                Text(S.colorCatalogAutoDescription, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            } else {
                SettingsSectionHeader(current.name.uppercase(), S.catalogDetail)
                current.map.entries.forEachIndexed { index, (name, code) ->
                    val jaName = current.paletteNamesJa.getOrNull(index)
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                        Box(
                            modifier = Modifier
                                .size(Dimens.swatchSize)
                                .background(parseColor(code), RoundedCornerShape(100))
                                .border(Dimens.hairline, MaterialTheme.colorScheme.outline, RoundedCornerShape(100)),
                        )
                        Text(
                            if (jaName != null && !isEn) "$jaName ($name)" else name,
                            modifier = Modifier.weight(1f),
                            style = MaterialTheme.typography.bodySmall,
                        )
                        Text(code, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
        }
    }
}

@Composable
private fun CanvasAspectSelectionDialog(state: InkuUiState, viewModel: InkuViewModel) {
    AlertDialog(
        onDismissRequest = viewModel::closeTransientPanel,
        title = { Text(S.canvas) },
        text = {
            Column(
                modifier = Modifier.fillMaxWidth().height(Dimens.aspectDialogHeight).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                CanvasAspects.all.forEach { aspect ->
                    val active = aspect.id == state.selectedCanvasAspect
                    Surface(
                        modifier = Modifier.fillMaxWidth().clickable {
                            viewModel.setCanvasAspect(aspect.id)
                            viewModel.closeTransientPanel()
                        },
                        shape = RoundedCornerShape(Dimens.radiusCard),
                        color = if (active) LocalInkuColors.current.activeRowTint else MaterialTheme.colorScheme.surface,
                    ) {
                        Row(
                            modifier = Modifier.padding(Dimens.spaceM),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(Dimens.controlSizeSmall)
                                    .border(Dimens.hairline, MaterialTheme.colorScheme.onSurfaceVariant, RoundedCornerShape(100))
                                    .aspectRatio(aspect.ratioW.toFloat() / aspect.ratioH.toFloat()),
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(aspect.label, style = MaterialTheme.typography.bodySmall)
                                Text(aspect.ratioLabel, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            if (active) Text("✓", color = MaterialTheme.colorScheme.secondary)
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = viewModel::closeTransientPanel) { Text(S.close) }
        },
    )
}

@Composable
private fun WebStyleModelStageEditor(
    title: String,
    sub: String,
    state: InkuUiState,
    selectedModelId: String,
    onSelectModel: (String) -> Unit,
) {
    val providers = modelProviderGroupsFor(state)
    // A service picked from the menu that offers no model cannot select one,
    // so the pick is remembered here; otherwise the menu closed with nothing
    // changed and no reason given. It gives way once a model is selected.
    var pickedProviderId by remember(title, selectedModelId) { mutableStateOf<String?>(null) }
    val selectedProviderId = pickedProviderId ?: providerOfModelId(selectedModelId, state)
    // The fallback stays the host's first group (the on-device models), as before Sign in with ChatGPT went first.
    val selectedProvider = providers.firstOrNull { it.providerId == selectedProviderId }
        ?: providers.firstOrNull { !app.inku.mobile.data.SignInServices.isSignIn(it.providerId) } ?: providers.firstOrNull()
    val strings = S
    val models = modelOptionsForProvider(state, selectedProviderId, strings)
    var providerMenuOpen by remember(title, selectedProviderId) { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        SettingsSectionHeader(title.uppercase(), sub)
        CompactLabel(S.providerLabel)
        Box(modifier = Modifier.fillMaxWidth()) {
            Surface(
                modifier = Modifier.fillMaxWidth().clickable { providerMenuOpen = true },
                shape = RoundedCornerShape(Dimens.radiusCard),
                color = MaterialTheme.colorScheme.surface,
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().border(Dimens.hairline, MaterialTheme.colorScheme.outline, RoundedCornerShape(Dimens.radiusCard)).padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    Text(selectedProvider?.let { providerGroupLabel(it, state.uiLanguage) } ?: selectedProviderId, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text("▼", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            DropdownMenu(
                expanded = providerMenuOpen,
                onDismissRequest = { providerMenuOpen = false },
                modifier = Modifier.fillMaxWidth(0.84f),
            ) {
                providers.forEach { provider ->
                    DropdownMenuItem(
                        text = {
                            Column {
                                Text(providerGroupLabel(provider, state.uiLanguage), style = MaterialTheme.typography.bodySmall)
                                Text(provider.providerId, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                        },
                        onClick = {
                            providerMenuOpen = false
                            val first = modelOptionsForProvider(state, provider.providerId, strings).firstOrNull()
                            if (first != null) onSelectModel(first.qualifiedId) else pickedProviderId = provider.providerId
                        },
                    )
                }
            }
        }
        CompactLabel(S.model)
        if (models.isEmpty()) {
            Text(S.noPublishedModelsLong, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                models.forEach { option ->
                    Surface(
                        modifier = Modifier.fillMaxWidth().clickable { onSelectModel(option.qualifiedId) }
                            .testTag("DrawingModelOption:${option.qualifiedId}"),
                        shape = RoundedCornerShape(Dimens.radiusCard),
                        color = if (option.qualifiedId == selectedModelId) LocalInkuColors.current.activeRowTint else MaterialTheme.colorScheme.surface,
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                        ) {
                            Text(if (option.qualifiedId == selectedModelId) "✓" else "", modifier = Modifier.width(Dimens.spaceL), color = MaterialTheme.colorScheme.secondary)
                            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                                Row(verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                                    Box(Modifier.weight(1f)) {
                                        ModelLabelWithSupportMark(
                                            option.label,
                                            SupportedModels.isSupported(option.qualifiedId.substringBefore(':'), option.qualifiedId),
                                        )
                                    }
                                    if (selectedProviderId != "local-litert-lm") {
                                        ModelRecommendationStars(catalogModelFor(state, selectedProviderId, option.rawId), "llm")
                                    }
                                }
                                if (option.notes != null) {
                                    Text(option.notes, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                                if (selectedProviderId != "local-litert-lm") ModelCatalogDetails(catalogModelFor(state, selectedProviderId, option.rawId), S)
                            }
                        }
                    }
                }
            }
        }
    }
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

/**
 * The model a drawing defaults tab draws with (author 2026-11-27: "core ＋使えなければ未設定"):
 * the tab's own choice, or else the core's default. Null when that model is
 * not one this device can choose for the tab's purpose; the row then reads
 * "Not set" and a drawing from an image stops before it starts.
 */
internal fun resolvedDrawDefaultModel(
    state: InkuUiState,
    purpose: app.inku.mobile.ui.settings.DrawDefaultPurpose,
): String? {
    val chosen = state.drawDefaults.forPurpose(purpose).modelId.ifBlank { coreDrawDefaultModel(state, purpose).orEmpty() }
    return chosen.takeIf { it.isNotBlank() && it in drawDefaultChoiceIds(state, if (purpose.isImageBased) "vision" else "llm") }
}

/** The drawing defaults' model row: the resolved model's name, or "Not set". */
@Composable
internal fun drawDefaultModelName(state: InkuUiState, purpose: app.inku.mobile.ui.settings.DrawDefaultPurpose): String {
    val resolved = remember(state.drawDefaults, state.selectedModelId, state.providerSettings, state.modelAssets,
        state.modelCatalog, state.modelPurposes, state.chatGptPlan, purpose) { resolvedDrawDefaultModel(state, purpose) }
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
    val groups = remember(state.providerSettings, state.modelAssets, state.modelCatalog, state.modelPurposes,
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
private fun SaijikiPanel(state: InkuUiState, viewModel: InkuViewModel) {
    val uiLanguage = LocalUiLanguage.current
    val ddlLanguage = InstructionLanguages.ofDdl(state.ddl, state.selectedHistory?.normalizedDdl,
        state.selectedHistory?.instructionLangResolved, uiLanguage.code)
    var activePreview by remember(uiLanguage, ddlLanguage) { mutableStateOf<SaijikiPreview?>(null) }
    val generatedPreviews by rememberSaijikiPreviewEntries()
    Surface(
        color = MaterialTheme.colorScheme.surfaceVariant,
        shape = RoundedCornerShape(Dimens.radiusCard),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(Dimens.spaceL), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
            Text("${S.saijiki} v5", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Medium)
            Text(S.saijikiTapNote, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            saijikiGroups(uiLanguage).forEach { group ->
                Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                    SaijikiCategoryHeading(group.key, "${group.label} / ${group.en}")
                    WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
                        group.words.forEach { word ->
                            MiniPill(word, onClick = {
                                activePreview = previewForSaijikiWord(group, word, uiLanguage, ddlLanguage, generatedPreviews)
                                viewModel.insertDdlWord(word)
                            })
                        }
                    }
                }
            }
            SaijikiPreviewCard(activePreview, uiLanguage)
        }
    }
}

@Composable
private fun rememberDeviceRotation(enabled: Boolean): DeviceRotation {
    val context = LocalContext.current
    var rotation by remember { mutableStateOf(DeviceRotation.Portrait) }
    DisposableEffect(context, enabled) {
        if (!enabled) {
            rotation = DeviceRotation.Portrait
            return@DisposableEffect onDispose { }
        }
        val listener = object : OrientationEventListener(context.applicationContext) {
            override fun onOrientationChanged(orientation: Int) {
                if (orientation == ORIENTATION_UNKNOWN) return
                rotation = when {
                    orientation >= 315 || orientation < 45 -> DeviceRotation.Portrait
                    orientation < 135 -> DeviceRotation.LandscapeLeft
                    orientation < 225 -> DeviceRotation.ReversePortrait
                    else -> DeviceRotation.LandscapeRight
                }
            }
        }
        if (listener.canDetectOrientation()) {
            listener.enable()
        }
        onDispose { listener.disable() }
    }
    return rotation
}

@Composable
private fun BottomNavigationBar(
    selected: AppTab?,
    viewModel: InkuViewModel,
) {
    Surface(
        modifier = Modifier
            .navigationBarsPadding()
            .border(Dimens.hairline, LocalInkuColors.current.bottomNavDivider),
        color = MaterialTheme.colorScheme.surface.copy(alpha = 0.62f),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = Dimens.bottomNavHeight)
                .padding(horizontal = Dimens.spaceM),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        ) {
            BottomNavigationDestination.entries.forEach { destination ->
                val label = when (destination) {
                    BottomNavigationDestination.Write -> S.studioTitle
                    BottomNavigationDestination.Camera -> S.camera
                    BottomNavigationDestination.History -> S.worksTitle
                    BottomNavigationDestination.Settings -> S.settings
                }
                NavButton(
                    destination = destination,
                    label = label,
                    selected = destination == BottomNavigationDestination.Write && selected == AppTab.Compose ||
                        destination == BottomNavigationDestination.History && selected == AppTab.History ||
                        destination == BottomNavigationDestination.Settings && selected == AppTab.Settings,
                    onClick = {
                        when (destination) {
                            BottomNavigationDestination.Write -> viewModel.openStudio()
                            BottomNavigationDestination.Camera -> viewModel.requestCameraCaptureDirect()
                            BottomNavigationDestination.History -> viewModel.setTab(AppTab.History)
                            BottomNavigationDestination.Settings -> viewModel.setTab(AppTab.Settings)
                        }
                    },
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

private enum class BottomNavigationDestination {
    Write,
    Camera,
    History,
    Settings,
}

/**
 * The Inku icon of each bottom-navigation destination: all four are icons, none
 * drawn by hand. The camera is extra-v5 `btn-camera`, the phone apps' own icon.
 */
private fun bottomNavigationIcon(destination: BottomNavigationDestination): String = when (destination) {
    BottomNavigationDestination.Write -> "tab-describe"
    BottomNavigationDestination.Camera -> "btn-camera"
    BottomNavigationDestination.History -> "lib-thumbs"
    BottomNavigationDestination.Settings -> "rail-settings"
}

@Composable
private fun StudioHeader(
    title: String,
    viewModel: InkuViewModel,
    showTools: Boolean = false,
    onBack: (() -> Unit)? = null,
    selectedWork: HistoryItemEntity? = null,
    isRunning: Boolean = false,
    ddlNewVisible: Boolean = false,
    ddlNewEnabled: Boolean = true,
) {
    var toolsOpen by remember { mutableStateOf(false) }
    val strings = S
    val isEn = LocalUiLanguage.current.isEnglish
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = Dimens.studioHeaderMinHeight),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
            if (onBack != null) {
                TextButton(onClick = onBack) { Text(S.back) }
            } else {
                Box(Modifier.size(Dimens.studioHeaderDot).background(MaterialTheme.colorScheme.primary, RoundedCornerShape(100)))
            }
            Text(title, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
            if (selectedWork != null) {
                MiniPill(
                    text = S.seriesTitle,
                    onClick = { if (!isRunning) viewModel.openWorkLineage(selectedWork) },
                )
            }
            if (showTools) {
                Box {
                    TextButton(
                        onClick = { toolsOpen = !toolsOpen },
                        modifier = Modifier.semantics {
                            stateDescription = if (toolsOpen) strings.stateExpanded else strings.stateCollapsed
                        },
                    ) {
                        Text(S.productionTools, maxLines = 1)
                        Spacer(Modifier.width(Dimens.spaceXs))
                        Text(if (toolsOpen) "⌃" else "⌄", style = MaterialTheme.typography.titleSmall)
                    }
                    DropdownMenu(expanded = toolsOpen, onDismissRequest = { toolsOpen = false }) {
                        DropdownMenuItem(text = { Text(S.description) }, leadingIcon = { InkuIcon("tab-describe") }, onClick = {
                            toolsOpen = false
                            viewModel.setComposeMode(ComposeMode.Write)
                            viewModel.finishDescriptionEditing()
                        })
                        DropdownMenuItem(text = { Text(S.imageTab) }, leadingIcon = { InkuIcon("tab-image") }, onClick = {
                            toolsOpen = false
                            viewModel.setComposeMode(ComposeMode.Image)
                            viewModel.finishDescriptionEditing()
                        })
                        DropdownMenuItem(text = { Text(S.instructionEditAction) }, leadingIcon = { InkuIcon("btn-ddl-editor") }, onClick = {
                            toolsOpen = false
                            viewModel.openDdlEditor()
                        })
                        if (ddlNewVisible) {
                            InkuTooltip(S.tooltipDdlNew) {
                                DropdownMenuItem(text = { Text(S.ddlNewButton) }, leadingIcon = { InkuIcon("btn-ddl-new") }, onClick = {
                                    toolsOpen = false
                                    viewModel.openDdlNew()
                                }, enabled = ddlNewEnabled)
                            }
                        }
                        DropdownMenuItem(text = { Text(S.batch) }, leadingIcon = { InkuIcon("tab-batch") }, onClick = {
                            toolsOpen = false
                            viewModel.setComposeMode(ComposeMode.Batch)
                        })
                        DropdownMenuItem(text = { Text(S.newWork) }, leadingIcon = { InkuIcon("btn-new") }, onClick = {
                            toolsOpen = false
                            viewModel.clearPrompt()
                            viewModel.setComposeMode(ComposeMode.Write)
                        })
                        DropdownMenuItem(text = { Text(S.demo) }, leadingIcon = { InkuIcon("set-demo") }, onClick = {
                            toolsOpen = false
                            viewModel.setTab(AppTab.Settings)
                            viewModel.setSettingsPane(SettingsPane.Demo)
                        })
                    }
                }
            }
    }
}

@Composable
private fun StudioInputTabs(
    selectedMode: ComposeMode,
    enabled: Boolean,
    onSelect: (ComposeMode) -> Unit,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .border(Dimens.hairline, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(Dimens.radiusCard))
            .padding(Dimens.spaceXs),
    ) {
        listOf(
            ComposeMode.Write to S.description,
            ComposeMode.Image to S.imageTab,
            ComposeMode.Batch to S.batch,
        ).forEach { (mode, label) ->
            val icon = when (mode) {
                ComposeMode.Write -> "tab-describe"
                ComposeMode.Image -> "tab-image"
                ComposeMode.Batch -> "tab-batch"
            }
            val isSelected = selectedMode == mode
            Box(
                modifier = Modifier
                    .weight(1f)
                    .background(
                        if (isSelected) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent,
                        RoundedCornerShape(Dimens.radiusCard),
                    )
                    .semantics { selected = isSelected }
                    .clickable(enabled = enabled, role = Role.Tab) { onSelect(mode) }
                    .padding(vertical = Dimens.spaceM),
                contentAlignment = Alignment.Center,
            ) {
                val color = if (isSelected) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant
                IconBeside(icon, tint = color) {
                    Text(
                        label,
                        style = MaterialTheme.typography.labelMedium,
                        color = color,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

private fun canvasLabel(state: InkuUiState): String {
    return canvasLabelFor(state.selectedCanvasAspect)
}

private fun canvasLabelFor(id: String): String {
    return CanvasAspects.labelFor(id)
}

private fun shortCanvasLabel(state: InkuUiState): String {
    val label = canvasLabel(state)
    return when {
        label.length <= 10 -> label
        label.contains(" ") -> label.split(" ").filter { it.isNotBlank() }.joinToString(" ") { it.take(1) }.take(10)
        else -> label.take(9) + "…"
    }
}

/** Writing and looking at the result share one persistent workspace, as on Web. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ComposeScreen(state: InkuUiState, viewModel: InkuViewModel) {
    val layout = composeScreenLayout(state)
    if (layout.presentationOnly) {
        CanvasHeroCard(state, viewModel, modifier = Modifier.fillMaxSize())
        return
    }
    val scrollState = rememberScrollState()
    val focusManager = LocalFocusManager.current
    val keyboardController = LocalSoftwareKeyboardController.current
    val editingWork = state.descriptionEditing && state.composeMode == ComposeMode.Write
    // Whether a batch line has the focus. The batch run button sits under the
    // editor, which the keyboard covers, so while the keyboard is up it is
    // pinned above it the way 「描画する」 is for the description.
    var batchEditorFocused by remember { mutableStateOf(false) }
    val imeVisible = WindowInsets.isImeVisible
    val hasWork = state.selectedHistory != null
    val showEditor = layout.showEditor
    // Back from 「この作品を推敲」 returns to the work's result, one level up,
    // instead of leaving the app: the screen-wide handler in InkuApp cannot see
    // this local state. What that handler does own -- the DDL overwrite
    // question -- keeps the key.
    BackHandler(enabled = editingWork && hasWork && !state.confirmDdlOverwrite) {
        if (state.workContextId != null) viewModel.closeWorkContext() else viewModel.finishDescriptionEditing()
    }
    // Closing the keyboard (its own key, or the first back) leaves the field
    // focused, and the bottom bar stays away while it is; the next back then
    // left the app. Only the change from shown to hidden lets go of the focus,
    // so a field that is focused before the keyboard rises keeps it.
    var imeWasVisible by remember { mutableStateOf(imeVisible) }
    LaunchedEffect(imeVisible) {
        if (imeWasVisible && !imeVisible && state.descriptionFocused) focusManager.clearFocus()
        imeWasVisible = imeVisible
    }
    val writeImeBar = state.descriptionFocused && state.composeMode == ComposeMode.Write && !state.isDrawing
    val batchImeBar = batchEditorFocused && imeVisible && state.composeMode == ComposeMode.Batch && !state.isDrawing
    // The pinned bar lies over the bottom of the scroll. Room of the same
    // height at the end lets the field it follows scroll clear of it.
    var imeBarHeightPx by remember { mutableIntStateOf(0) }
    // Where the top of the scrolling area is on screen, and where the
    // description is. Both are measured in window coordinates: the field's
    // position inside its own parent says nothing about how far down the scroll
    // it sits, so the two have to be compared in the one frame they share.
    var viewportTop by remember { mutableStateOf(0f) }
    var descriptionTop by remember { mutableStateOf(0f) }
    LaunchedEffect(state.isDrawing, state.selectedHistory?.id) {
        if (!state.isDrawing && state.selectedHistory != null) {
            if (state.descriptionEditing && state.workContextId != null && state.selectedHistory.id != state.workContextId) {
                viewModel.finishDescriptionEditing()
            }
            focusManager.clearFocus(force = true)
            keyboardController?.hide()
            scrollState.animateScrollTo(0)
        }
    }
    // Focus pulls the description to the top of what is left of the screen.
    // Otherwise the keyboard takes the lower half and the field keeps a sliver.
    LaunchedEffect(state.descriptionFocused) {
        if (state.descriptionFocused) {
            val delta = (descriptionTop - viewportTop).toInt()
            scrollState.animateScrollTo((scrollState.value + delta).coerceAtLeast(0))
        }
    }
    DescriptionWorkspace(
        showArtwork = hasWork,
        artwork = { height ->
            // Controls may scroll within the work's own pane; the description
            // scroll cannot push the work away. IME space belongs to the work
            // and input, so secondary controls wait until the keyboard closes.
            CanvasHeroCard(
                state,
                viewModel,
                modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                showControls = !imeVisible,
                maxPreviewHeight = if (imeVisible) height else
                    (height - Dimens.buttonHeightSmall * 2).coerceAtLeast(Dimens.controlSizeSmall),
            )
        },
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .onGloballyPositioned { viewportTop = it.positionInWindow().y },
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(scrollState)
                    .padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                StudioHeader(
                    if (editingWork) S.descriptionEditAction else S.studioTitle,
                    viewModel,
                    showTools = true,
                    onBack = if (state.workContextId != null) viewModel::closeWorkContext else viewModel::openHome,
                    selectedWork = state.selectedHistory,
                    isRunning = state.isRunning,
                    ddlNewVisible = state.ddlNewAvailable(),
                    ddlNewEnabled = !state.ddlNewBlocked(),
                )
                ChatGptDrawingStatus(state, viewModel)
                RunStatusRow(state, viewModel)
                // The author answers the run while its safe performance stays visible.
                if (layout.showPipelineStatus) PipelineStatusSection(state, viewModel)
                if (editingWork) {
                    state.selectedHistory?.let { item ->
                        Text(S.editingWorkLabel(item.renderHashShort), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    DrawPanel(state, viewModel, onDescriptionFocusChanged = viewModel::setDescriptionFocused, onDescriptionPositioned = { descriptionTop = it })
                }
                state.selectedHistory?.let { item ->
                    val inTrash = item.trashed
                    if (inTrash) Text(S.trashedWorkNote, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.error)
                    Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), modifier = Modifier.fillMaxWidth()) {
                        PrimarySmallButton(S.reviseWork, onClick = { viewModel.openWorkActions(item) }, enabled = !inTrash && !state.isRunning, modifier = Modifier.weight(1f), icon = "btn-refine")
                        SecondarySmallButton(S.newWork, onClick = viewModel::clearPrompt, enabled = !state.isDrawing, icon = "btn-new")
                    }
                }
                if (showEditor && !editingWork) {
                    StudioInputTabs(
                        selectedMode = state.composeMode,
                        enabled = !state.isDrawing,
                        onSelect = viewModel::setComposeMode,
                    )
                    if (!hasWork) Text(S.studioSubtitle, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    when (state.composeMode) {
                        ComposeMode.Write -> DrawPanel(
                            state,
                            viewModel,
                            onDescriptionFocusChanged = viewModel::setDescriptionFocused,
                            onDescriptionPositioned = { descriptionTop = it },
                        )
                        ComposeMode.Image -> ImageDrawPanel(state, viewModel)
                        ComposeMode.Batch -> {
                            DrawSettingsRow(state, viewModel)
                            BatchPanel(state, viewModel, onEditorFocusChanged = { batchEditorFocused = it })
                        }
                    }
                }
                if (writeImeBar || batchImeBar) {
                    Spacer(Modifier.height(with(LocalDensity.current) { imeBarHeightPx.toDp() }))
                }
            }
            val barModifier = Modifier.align(Alignment.BottomCenter).onSizeChanged { imeBarHeightPx = it.height }
            if (writeImeBar) {
                ImeActionBar(
                    idleText = drawActionLabel(S),
                    icon = "btn-paint",
                    state = state,
                    onClick = viewModel::draw,
                    modifier = barModifier,
                )
            } else if (batchImeBar) {
                ImeActionBar(
                    idleText = S.batchDrawButton,
                    icon = "btn-paint",
                    state = state,
                    onClick = viewModel::runBatch,
                    modifier = barModifier,
                )
            }
        }
    }
}

@Composable
private fun rememberCameraOriginalPhoto(path: String?, maxEdge: Int): ImageBitmap? {
    val context = LocalContext.current
    val image by produceState<ImageBitmap?>(initialValue = null, path, maxEdge) {
        value = withContext(Dispatchers.IO) {
            runCatching {
                val file = path?.let(::File) ?: return@runCatching null
                if (!CameraOriginalPhotoStore(context.filesDir).isOwnedPhoto(file)) return@runCatching null
                ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, info, _ ->
                    val width = info.size.width
                    val height = info.size.height
                    val longEdge = maxOf(width, height)
                    if (longEdge > maxEdge) {
                        decoder.setTargetSize(
                            maxOf(1, (width.toLong() * maxEdge / longEdge).toInt()),
                            maxOf(1, (height.toLong() * maxEdge / longEdge).toInt()),
                        )
                    }
                    decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                }.asImageBitmap()
            }.getOrNull()
        }
    }
    return image
}

@Composable
private fun CameraOriginalPhotoThumbnail(path: String?, isEnglish: Boolean) {
    if (path.isNullOrBlank()) return
    val photo = rememberCameraOriginalPhoto(path, maxEdge = 256) ?: return
    val words = cameraOriginalPhotoWords(!isEnglish)
    var expanded by remember(path) { mutableStateOf(false) }
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(words.label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Surface(
            modifier = Modifier
                .size(Dimens.originalPhotoThumbSize)
                .semantics { contentDescription = words.enlarge; role = Role.Button }
                .clickable { expanded = true },
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(Dimens.hairline, MaterialTheme.colorScheme.outlineVariant),
        ) {
            Image(
                bitmap = photo,
                contentDescription = null,
                modifier = Modifier.fillMaxSize(),
                contentScale = ContentScale.Fit,
            )
        }
    }
    if (expanded) {
        val largePhoto = rememberCameraOriginalPhoto(path, maxEdge = 1400)
        Dialog(onDismissRequest = { expanded = false }) {
            Surface(shape = RoundedCornerShape(Dimens.radiusCard), color = MaterialTheme.colorScheme.surface) {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(Dimens.spaceL),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    Text(words.label, style = MaterialTheme.typography.titleMedium)
                    Image(
                        bitmap = largePhoto ?: photo,
                        contentDescription = words.label,
                        modifier = Modifier.fillMaxWidth().height(Dimens.originalPhotoPreviewHeight),
                        contentScale = ContentScale.Fit,
                    )
                    TextButton(onClick = { expanded = false }, modifier = Modifier.align(Alignment.End)) {
                        Text(words.close)
                    }
                }
            }
        }
    }
}

/**
 * The main action, pinned above the keyboard.
 *
 * The screen is one vertical scroll and the root carries `imePadding()`, so
 * opening the keyboard lifts the bottom of the scroll without bringing anything
 * with it: measured on the device, the description had ~300px of empty space
 * under it and neither 「描画する」 nor the bottom bar was on screen. This bar is
 * outside the scroll, so it stays where the thumb already is.
 *
 * The IME action key is deliberately left alone. In Japanese input the return
 * key commits the conversion, and a draw bound to it would start drawing when
 * the author meant to accept 「ゆらぎ」.
 */
@Composable
private fun ImeActionBar(
    idleText: String,
    state: InkuUiState,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: String? = null,
) {
    if (state.isDrawing) return
    Surface(
        modifier = modifier.fillMaxWidth(),
        color = MaterialTheme.colorScheme.surface,
        tonalElevation = Dimens.spaceXs,
        shadowElevation = Dimens.spaceM,
    ) {
        Box(modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM)) {
            DrawingActionButton(
                idleText = idleText,
                state = state,
                onClick = onClick,
                icon = icon,
            )
        }
    }
}

/**
 * The one "something is running" line, which web keeps in `RunStatus.svelte`.
 *
 * web renders that component from every running operation -- single draw, batch,
 * demo, DDL editor, lineage -- and the mascot lives inside it, so the animation
 * always means the same thing. The port had lifted the mascot out and placed it
 * unconditionally at the top of the compose screen, where it span with nothing
 * around it to say why. Here it is a state display again: mascot, model, the
 * model call a drawing waits on, elapsed, stop; and when nothing runs, the row
 * is not composed at all.
 */
@Composable
internal fun RunStatusRow(state: InkuUiState, viewModel: InkuViewModel) {
    if (!state.isRunning) return
    val attempt by viewModel.providerAttempt.collectAsState()
    val reportedProgress by viewModel.runProgress.collectAsState()
    val showJournal = state.isDrawing || (state.refinementBusy && state.refinementSubview == RefinementSubview.Model)
    val journal = reportedProgress.takeIf { showJournal }
    // A drawing's own row; refinement candidates are made several at once.
    val attemptText = if (showJournal) providerAttemptText(attempt, S) else ""
    val parityStrings = savedWorkParityStrings(state.uiLanguage)
    // Web `runningStageLabel`: the stages after Stage 1 say what is being asked.
    val stageLabel = if (!state.isDrawing) null else when (attempt?.action) {
        "read_composition" -> parityStrings.readingComposition
        "choose_laws" -> parityStrings.choosingLaws
        "choose_colors" -> parityStrings.choosingColors
        else -> null
    }
    val retryColor = MaterialTheme.colorScheme.primary
    val startedAt = remember(state.isDrawing, state.refinementBusy) { System.currentTimeMillis() }
    var elapsedMs by remember(startedAt) { mutableStateOf(0L) }
    LaunchedEffect(startedAt) {
        while (true) {
            elapsedMs = System.currentTimeMillis() - startedAt
            delay(RUN_STATUS_TICK_MS)
        }
    }
    val batchStartedAt = state.batchStartedAt.takeIf { state.isDrawing && state.batchCurrent > 0 }
    val progress = if (batchStartedAt == null && state.batchTotal > 1) "${state.batchCurrent} / ${state.batchTotal}   " else ""
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
    if (batchStartedAt != null) {
        Text(
            S.batchRowOfTotal(state.batchCurrent, state.batchTotal) + "　" +
                S.batchElapsed(batchElapsedTime(System.currentTimeMillis() - batchStartedAt, S)),
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurface,
            maxLines = 1, softWrap = false,
        )
    }
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(Dimens.hairline, MaterialTheme.colorScheme.outline),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            MascotWidget(mascotKind = state.mascotKind)
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                if (journal != null) {
                    Text(state.refinementRunningModel.takeIf { state.refinementBusy && state.refinementSubview == RefinementSubview.Model }
                        ?: selectedModelLabel(state), style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    journal.finished.forEach { item ->
                        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Text("✓ " + finishedText(item, S), modifier = Modifier.weight(1f),
                                style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1, overflow = TextOverflow.Ellipsis)
                            journal.stageTokens[item.action]?.let { usage ->
                                Text(S.runStatusStageTokens(tokenCount(usage.input), tokenCount(usage.output)),
                                    style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1, softWrap = false)
                            }
                        }
                    }
                    Text("… " + currentWork(journal.current, state.message?.takeIf { it.isNotBlank() } ?: S.drawing, attempt, S),
                        style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    val elapsed = S.runStatusElapsed(String.format(java.util.Locale.US, "%.1f", elapsedMs / 1000.0))
                    val received = journal.receivedBytes?.let { S.runStatusReceived((it / 1024).toString()) }
                    Text(listOf(attemptText, elapsed, received.orEmpty()).filter { it.isNotEmpty() }.joinToString("　"),
                        style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1, softWrap = false)
                    val input = tokenCount(journal.total.input)
                    val output = tokenCount(journal.total.output)
                    Text(if (journal.total.unreportedSends > 0) S.runStatusPartialTokens(input, output) else S.runStatusTotalTokens(input, output),
                        modifier = Modifier.fillMaxWidth(), textAlign = TextAlign.End,
                        style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1, softWrap = false)
                } else {
                Text(
                    stageLabel ?: state.message?.takeIf { it.isNotBlank() } ?: S.drawing,
                    style = MaterialTheme.typography.labelMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    selectedModelLabel(state),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    buildAnnotatedString {
                        append(progress)
                        if (attemptText.isNotEmpty()) {
                            // A retry is drawn apart, as web's `run-progress`.
                            if (attempt?.isRetry == true) {
                                withStyle(SpanStyle(color = retryColor)) { append(attemptText) }
                            } else {
                                append(attemptText)
                            }
                            append("   ")
                        }
                        append(formatDuration(elapsedMs))
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                }
            }
            MiniPill(
                text = S.stop,
                onClick = when {
                    state.refinementBusy -> viewModel::abortRefinementCandidates
                    else -> viewModel::stopDrawing
                },
            )
        }
    }
    }
}

/**
 * What the running row says about the model call it waits on (web
 * `providerAttemptText`). A second request with check feedback is distinct
 * from a retry after a failed or timed-out call.
 */
internal fun providerAttemptText(attempt: ProviderAttempt?, strings: InkuStrings): String = when {
    attempt == null -> ""
    attempt.askedAgain -> strings.runStatusAskingAgain(attempt.attempt, attempt.maxAttempts)
    attempt.isRetry -> strings.runStatusRetrying(attempt.attempt, attempt.maxAttempts)
    else -> strings.runStatusAwaitingReply(attempt.attempt, attempt.maxAttempts)
}

/**
 * Everything that decides the drawing that has not happened yet.
 *
 * One entry per setting, and one place for all of them. The model used to be
 * openable from three separate rows; the colour catalog from two; the canvas
 * aspect sat beside the star and the hash, which belong to the work already on
 * screen rather than to the next one. The model, the colour catalog and the
 * canvas are small buttons always shown under the description; they used to
 * fold behind a 「描画設定」 row (the author, 2026-09-30).
 */
@Composable
private fun DrawSettingsRow(state: InkuUiState, viewModel: InkuViewModel) {
    val local = app.inku.mobile.llm.isLocalVisionModel(state.selectedModelId)
    val route = if (local) DrawRoute.Stages else state.drawRoute
    val strings = S
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        Text(strings.nextDrawConditions, style = MaterialTheme.typography.titleSmall)
        DrawConditionChoice(strings.conditionModel, shortModelLabel(state), strings.conditionChange, viewModel::openModelSelection, icon = "drawing-model")
        DrawConditionChoice(strings.conditionCatalog, shortCatalogLabel(state), strings.conditionChange, viewModel::openCatalogSelection, icon = "color-catalog")
        CompactLabel(strings.drawRouteHeading, icon = "draw-route")
        Row(Modifier.fillMaxWidth().border(Dimens.hairline, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(Dimens.radiusCard)).padding(Dimens.spaceXs)) {
            listOf(DrawRoute.ReadAndDraw to strings.drawRouteWords, DrawRoute.Stages to strings.drawRoutePlan).forEach { (option, name) ->
                val enabled = !state.isDrawing && (option != DrawRoute.ReadAndDraw || !local)
                Box(Modifier.weight(1f).background(if (route == option) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent, RoundedCornerShape(Dimens.radiusCard))
                    .semantics { selected = route == option }.clickable(enabled = enabled, role = Role.RadioButton) { viewModel.setDrawRoute(option) }
                    .padding(Dimens.spaceM), contentAlignment = Alignment.Center) {
                    val color = if (enabled) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant
                    IconBeside(if (option == DrawRoute.ReadAndDraw) "route-in-words" else "route-with-plan", tint = color) {
                        Text(name, style = MaterialTheme.typography.labelMedium, color = color)
                    }
                }
            }
        }
        if (local) Text(strings.drawRouteLocalUnavailable, style = MaterialTheme.typography.bodySmall)
        CompactLabel(strings.drawSteps, icon = "label-steps")
        WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs) {
            DrawSwitchChip(strings.drawSketch, icon = "sketch", on = state.sketchMode == SketchMode.On, enabled = !state.isDrawing,
                onClick = { viewModel.setSketchMode(if (state.sketchMode == SketchMode.On) SketchMode.Off else SketchMode.On) })
            val composed = route == DrawRoute.Stages || state.descriptionComposition
            DrawSwitchChip(strings.drawCompositionSwitch, icon = "composition", on = composed, locked = route == DrawRoute.Stages, enabled = !state.isDrawing,
                onClick = { viewModel.setDescriptionComposition(!state.descriptionComposition) })
        }
        CompactLabel(strings.drawFlowLabel, icon = "label-flow")
        WrapRow(horizontal = Dimens.spaceXs, vertical = Dimens.spaceXs) {
            drawFlow(route, state.sketchMode == SketchMode.On, state.descriptionComposition, strings).forEachIndexed { index, step ->
                if (index > 0) Text("›", color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelSmall)
                Text(step.label, color = when (step.kind) {
                    DrawFlowKind.End -> MaterialTheme.colorScheme.onSurfaceVariant
                    DrawFlowKind.Switch -> MaterialTheme.colorScheme.primary
                    DrawFlowKind.Fixed -> MaterialTheme.colorScheme.onSurface
                }, style = MaterialTheme.typography.labelSmall)
            }
        }
        CompactLabel(strings.drawOptions)
        DrawSwitchChip(strings.wildToggle, icon = "lift-stroke-limit", on = state.renderWild,
            enabled = !state.isDrawing, onClick = { viewModel.setRenderWild(!state.renderWild) })
        DrawConditionChoice(strings.conditionCanvas, shortCanvasLabel(state), strings.conditionChange, viewModel::openCanvasSelection, icon = "canvas")
    }
}

@Composable
private fun DrawConditionChoice(heading: String, value: String, change: String, onChange: () -> Unit, icon: String? = null) {
    Column {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            CompactLabel(heading, icon = icon)
            Spacer(Modifier.weight(1f))
            TextButton(onClick = onChange) { IconBeside("btn-change") { Text(change) } }
        }
        Text(value, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun DrawSwitchChip(label: String, on: Boolean, enabled: Boolean, locked: Boolean = false, icon: String? = null, onClick: () -> Unit) {
    val accent = MaterialTheme.colorScheme.primary
    val mark = if (on) accent else MaterialTheme.colorScheme.onSurfaceVariant
    Row(Modifier.border(Dimens.hairline, if (on) accent else MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(100))
        .background(if (on) MaterialTheme.colorScheme.primaryContainer else Color.Transparent, RoundedCornerShape(100))
        .semantics { selected = on }
        .clickable(enabled = enabled && !locked, role = Role.Switch, onClick = onClick)
        .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
        Canvas(Modifier.size(Dimens.spaceL)) {
            val w = size.width
            val stroke = w * 0.10f
            if (locked) {
                drawRoundRect(mark, topLeft = Offset(w * .2f, w * .45f), size = Size(w * .6f, w * .4f), cornerRadius = CornerRadius(w * .08f), style = Stroke(stroke))
                drawArc(mark, 180f, 180f, false, topLeft = Offset(w * .3f, w * .1f), size = Size(w * .4f, w * .6f), style = Stroke(stroke))
            } else if (on) {
                val path = Path().apply { moveTo(w * .18f, w * .52f); lineTo(w * .42f, w * .75f); lineTo(w * .82f, w * .25f) }
                drawPath(path, mark, style = Stroke(stroke))
            } else drawCircle(mark, radius = w * .32f, style = Stroke(stroke))
        }
        // The ○ / ✓ / lock before it is the switch's state; the icon names what it switches.
        if (icon != null) InkuIcon(icon)
        Text(label, style = MaterialTheme.typography.labelMedium)
    }
}

@Composable
private fun CanvasHeroCard(
    state: InkuUiState,
    viewModel: InkuViewModel,
    modifier: Modifier = Modifier.fillMaxWidth(),
    showControls: Boolean = true,
    maxPreviewHeight: Dp = Dimens.heroPreviewMaxHeight,
    canvasAspectOverride: String? = null,
    deviceRotation: DeviceRotation = DeviceRotation.Portrait,
) {
    val item = if (state.canvasPresentationMode) state.presentationHistory ?: state.selectedHistory else state.selectedHistory
    if (item != null && app.inku.mobile.ui.viewer.workViewerCanvasRatio(item.canvasAspect) == null) {
        app.inku.mobile.ui.viewer.InvalidWorkCanvasMessage(modifier)
        return
    }
    val canvasAspectId = canvasAspectOverride
        ?: item?.renderingCanvasAspect ?: state.selectedCanvasAspect
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val savedWorkContext by produceState<JSONObject?>(null, item?.id) {
        value = null
        value = item?.id?.let { viewModel.savedWorkContext(it) }
    }
    val scope = rememberCoroutineScope()
    // Read here: the messages below are written from click handlers and
    // coroutines, which cannot read the composition local themselves.
    val strings = S
    val presentationPreferences = remember(context) {
        context.applicationContext.getSharedPreferences(PRESENTATION_PREFS_NAME, Context.MODE_PRIVATE)
    }
    var canvasMessage by remember { mutableStateOf<String?>(null) }
    var workPackExportId by remember { mutableStateOf<String?>(null) }
    val workPackExportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        val workId = workPackExportId
        workPackExportId = null
        if (uri != null && workId != null) {
            scope.launch {
                canvasMessage = try {
                    val bytes = viewModel.exportWorkPack(workId)
                    withContext(Dispatchers.IO) {
                        requireNotNull(context.contentResolver.openOutputStream(uri, "w")).use { it.write(bytes) }
                    }
                    strings.exportDone("work pack", "")
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (error: Exception) {
                    messageFor(error, strings, strings.exportFailed("work pack"))
                }
            }
        }
    }
    var exportSheetOpen by remember { mutableStateOf(false) }
    var workInfoOpen by remember { mutableStateOf(false) }
    var generationInfoOpen by remember { mutableStateOf(false) }
    var pngExporting by remember { mutableStateOf(false) }
    // The experimental 3D view (Web's `viewMode`): offered only for a work, and
    // only when the build carries a registered viewer.
    val ddl3dRegistered = remember(context) { ddl3dRegistration(context) }
    val ddl3dController = remember(presentationPreferences) {
        app.inku.mobile.ui.ddl3d.Ddl3DController(
            app.inku.mobile.ui.ddl3d.MainThreadDdl3DTimer,
            modeStore = object : app.inku.mobile.ui.ddl3d.Ddl3DModeStore {
                override fun read(): String? = presentationPreferences.getString(DDL3D_VIEW_MODE_KEY, null)

                override fun write(mode: String) {
                    presentationPreferences.edit().putString(DDL3D_VIEW_MODE_KEY, mode).apply()
                }
            },
        )
    }
    val ddl3dOffered = ddl3dRegistered != null && item != null && showControls
    val show3d = ddl3dOffered && state.canvas3d
    var sentPrompts by remember(item?.id) { mutableStateOf<SentPrompts?>(null) }
    LaunchedEffect(item?.id, state.renderTab) {
        if (item != null && state.renderTab == RenderTab.Prompt) {
            sentPrompts = try { viewModel.sentPrompts(item.id) } catch (_: Exception) { SentPrompts.Unavailable }
        }
    }
    // The note under the canvas answers one action -- a copy, an export -- and
    // used to stay until the next one, beside whatever work came after. It
    // clears itself now; a PNG still being made keeps its progress line.
    LaunchedEffect(canvasMessage, pngExporting) {
        if (canvasMessage != null && !pngExporting) {
            delay(CANVAS_MESSAGE_MS)
            canvasMessage = null
        }
    }
    var instructionCaptionVisible by remember(state.canvasPresentationMode, state.presentationHistory != null) {
        mutableStateOf(if (state.presentationHistory != null) false else presentationPreferences.getBoolean(PRESENTATION_CAPTION_VISIBLE_KEY, true))
    }
    var presentationChromeVisible by remember(state.canvasPresentationMode) { mutableStateOf(true) }
    // Keyed on the SVG's hash, not the SVG: a re-emitted row brings an equal
    // but new string, and comparing multi-MB strings ran on every recomposition.
    // String caches its hash, so each new string is hashed once.
    val svgKey = item?.displaySvg?.hashCode()
    var previewStatus by remember(item?.id, item?.renderHash, svgKey, state.canvasPresentationMode) { mutableStateOf(ArtworkPreviewStatus()) }
    val presentation = state.canvasPresentationMode
    val historyItems by viewModel.historyItems.collectAsState()
    val canvasBoundsModifier = if (presentation && state.displaySafeMarginsEnabled) {
        modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
    } else {
        modifier
    }
    BoxWithConstraints(modifier = canvasBoundsModifier) {
        val screenWidth = maxWidth
        val screenHeight = maxHeight
        val ratio = remember(item?.id, svgKey, canvasAspectId) {
            item?.displaySvg?.let(::svgAspectRatio) ?: canvasAspectRatio(canvasAspectId)
        }
        val previewHeight = if (presentation) maxHeight else (maxWidth / ratio).coerceAtMost(maxPreviewHeight)
        val presentationArtworkRotation = presentationArtworkRotationDegrees(ratio, deviceRotation, presentation)
        val presentationRatio = if (presentationArtworkRotation.swapsAxes()) 1f / ratio else ratio
        val presentationBoundsRatio = if (maxHeight > 0.dp) maxWidth / maxHeight else 1f
        val presentationCanvasWidth: Dp
        val presentationCanvasHeight: Dp
        if (presentationRatio >= presentationBoundsRatio) {
            presentationCanvasWidth = maxWidth
            presentationCanvasHeight = maxWidth / presentationRatio
        } else {
            presentationCanvasHeight = maxHeight
            presentationCanvasWidth = maxHeight * presentationRatio
        }
        val canvasAreaColor = LocalInkuColors.current.serverCanvasArea
        val presentationBackground = remember(item?.id, svgKey, presentation, canvasAreaColor) {
            if (presentation && item != null) presentationBackgroundForSvg(item.displaySvg) else canvasAreaColor
        }
        // Where the double tap goes: the work at its own size. The fitted canvas
        // is `presentationCanvasWidth` across, and the work's own width is in its
        // SVG, so the ratio of the two is the 1:1 factor. A work already at or
        // above its size would be *shrunk* by 1:1, so that case magnifies instead
        // -- a double tap that appears to do nothing reads as a broken gesture.
        val fittedWidthPx = with(LocalDensity.current) { presentationCanvasWidth.toPx() }
        val intrinsicWidthPx = remember(item?.id, svgKey) { item?.displaySvg?.let(::svgIntrinsicWidth) }
        val oneToOneZoom = remember(intrinsicWidthPx, fittedWidthPx) {
            val natural = if (intrinsicWidthPx != null && fittedWidthPx > 0f) intrinsicWidthPx / fittedWidthPx else 0f
            if (natural > CANVAS_FIT_ZOOM + CANVAS_ZOOM_EPSILON) natural else PRESENTATION_FALLBACK_ZOOM
        }
        val instructionCaptionText = item?.originalInput?.trim().orEmpty()
        val canShowInstructionCaption = instructionCaptionText.isNotBlank()
        val presentationIds = state.presentationSequence.takeIf { state.presentationHistory != null && it.isNotEmpty() }
        val historyIndex = item?.let { selected ->
            presentationIds?.indexOf(selected.id) ?: historyItems.indexOfFirst { it.id == selected.id }
        } ?: -1
        val historyTotal = presentationIds?.size ?: historyItems.size
        val canGoLatest = historyIndex > 0
        val canGoNewer = historyIndex > 0
        val canGoOlder = historyIndex >= 0 && historyIndex < historyTotal - 1
        val historyCounter = if (historyIndex >= 0 && historyTotal > 0) "${historyIndex + 1} / $historyTotal" else ""
        Column(modifier = if (presentation) Modifier.fillMaxSize() else Modifier, verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
            // The strip above the canvas says what the work on screen *is*: its
            // star, its hash, where it sits in the lineage, and the way into the
            // full screen. The zoom and the canvas aspect used to be here too --
            // one is a property of the view, the other of the next drawing.
            if (!presentation && showControls) {
                Column(modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        item?.let {
                            MiniPill(
                                text = S.libraryStarred,
                                icon = if (it.starred) "btn-star-filled" else "btn-star",
                                iconOnly = true,
                                selected = it.starred,
                                modifier = Modifier.semantics { selected = it.starred },
                                onClick = { viewModel.toggleStar(it) },
                            )
                            if (it.renderHash != null) {
                                ProvenanceTooltipTarget(
                                    tooltipText = S.provenanceHash,
                                    contentLabel = "F${it.renderHashShort}",
                                    onContentClick = {
                                        clipboard.setText(AnnotatedString(it.renderHashShort))
                                        canvasMessage = strings.hashCopied
                                    },
                                )
                            }
                            // The route moved to the strip below, as on Web (author, 2026-12-07).
                            run {
                                val reason = onpuBlockedReason(state, it, strings)
                                val tooltip = reason ?: if (state.onpuPlaying) strings.tooltipCanvasListenStop else strings.tooltipCanvasListen
                                InkuTooltip(tooltip) {
                                    MiniPill(
                                        text = if (state.onpuPlaying || state.onpuPreparing) strings.canvasListenStop else strings.canvasListen,
                                        selected = state.onpuPlaying,
                                        enabled = reason == null,
                                        modifier = Modifier.semantics { contentDescription = tooltip },
                                        onClick = { viewModel.toggleOnpu(it) },
                                    )
                                }
                            }
                            if (ddl3dOffered) {
                                MiniPill(
                                    text = if (state.canvas3d) "2D" else "3D",
                                    selected = state.canvas3d,
                                    modifier = Modifier.semantics { contentDescription = strings.ddl3dMode },
                                    onClick = { viewModel.setCanvas3d(!state.canvas3d) },
                                )
                            }
                            Spacer(Modifier.weight(1f))
                            TextButton(onClick = viewModel::enterCanvasPresentationMode) { IconBeside("btn-presentation") { Text(S.fullScreen) } }
                        }
                        if (item == null) {
                            val reason = onpuBlockedReason(state, null, strings) ?: strings.tooltipCanvasListenUnsaved
                            InkuTooltip(reason) {
                                MiniPill(strings.canvasListen, enabled = false, onClick = { viewModel.toggleOnpu(null) },
                                    modifier = Modifier.semantics { contentDescription = reason })
                            }
                        }
                    }
                    // How the work on screen was drawn, between the first row and
                    // the canvas, where Web puts it (I-730, 2026-12-07).
                    item?.let { WorkConditionStrip(it, savedWorkContext, modelName = { ref -> modelShortLabelFor(state, ref) }) }
                }
            }
            Surface(
                modifier = (if (presentation) Modifier.fillMaxSize() else Modifier.fillMaxWidth().height(previewHeight))
                    .border(Dimens.hairline, LocalInkuColors.current.heroCardHairline),
                color = if (presentation) presentationBackground else LocalInkuColors.current.serverCanvasArea,
                shape = RoundedCornerShape(0.dp),
                tonalElevation = Dimens.hairline,
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        // Right goes back through the works in both modes, which
                        // is the direction of Android's own back gesture. The
                        // full screen used to be bound the other way round, so
                        // the same finger movement meant opposite things
                        // depending on which of the two canvases was on screen.
                        // In 3D a finger turns the model, so the swipe and the
                        // taps of the 2D canvas step aside.
                        .historySwipeNavigation(
                            enabled = presentation && !show3d && state.canvasZoom <= CANVAS_FIT_ZOOM + CANVAS_ZOOM_EPSILON,
                            gestureKey = item?.id,
                            deviceRotation = deviceRotation,
                            onSwipeRight = viewModel::selectPreviousHistory,
                            onSwipeLeft = viewModel::selectNextHistory,
                        )
                        .pointerInput(item?.id, state.canvasPresentationMode, oneToOneZoom, show3d) {
                            if (show3d) return@pointerInput
                            detectTapGestures(
                                onTap = { if (presentation) presentationChromeVisible = !presentationChromeVisible },
                                onDoubleTap = {
                                    if (state.canvasPresentationMode) {
                                        viewModel.toggleCanvasZoom(oneToOneZoom)
                                    } else {
                                        viewModel.enterCanvasPresentationMode()
                                    }
                                },
                            )
                        },
                ) {
                    val canvasModifier = if (presentation) {
                        Modifier
                            .align(Alignment.Center)
                            .width(presentationCanvasWidth)
                            .height(presentationCanvasHeight)
                    } else {
                        Modifier.fillMaxSize()
                    }
                    // The image and its marks share the same swipe receiver.
                    Box(modifier = if (show3d) Modifier.fillMaxSize() else canvasModifier.historySwipeNavigation(
                        enabled = !presentation && item != null,
                        gestureKey = item?.id,
                        deviceRotation = DeviceRotation.Portrait,
                        onSwipeRight = viewModel::selectPreviousHistory,
                        onSwipeLeft = viewModel::selectNextHistory,
                        deferToMarks = true,
                    )) {
                        if (item == null) {
                            CanvasPlaceholderPreview(modifier = Modifier.fillMaxSize())
                        } else if (show3d && ddl3dRegistered != null) {
                            Ddl3DCanvas(
                                item = item,
                                registered = ddl3dRegistered,
                                controller = ddl3dController,
                                english = state.uiLanguage.isEnglish,
                                onReturn = { viewModel.setCanvas3d(false) },
                                onMessage = { canvasMessage = it },
                                modifier = Modifier.fillMaxSize(),
                                pictureRatio = ratio.takeIf { presentationArtworkRotation == 0 },
                                zoom = if (presentation) state.canvasZoom else 1f,
                                panX = if (presentation) state.canvasPanX else 0f,
                                panY = if (presentation) state.canvasPanY else 0f,
                                clearTopInset = presentation,
                            )
                        } else {
                            ArtworkPreview(
                                item,
                                rangeBounds = state.ddlRangePreview?.takeIf { it.source == state.ddl }?.bounds,
                                presentationMode = presentation,
                                presentationBackground = presentationBackground,
                                rotationDegrees = presentationArtworkRotation,
                                zoom = if (presentation) state.canvasZoom else 1f,
                                panX = if (presentation) state.canvasPanX else 0f,
                                panY = if (presentation) state.canvasPanY else 0f,
                                viewportSize = with(LocalDensity.current) { IntSize(screenWidth.roundToPx(), screenHeight.roundToPx()) },
                                onStatus = { previewStatus = it },
                                modifier = Modifier
                                    .fillMaxSize()
                                    // Magnification belongs to the full screen and
                                    // to nothing else (ruling 2026-08-08): the
                                    // small canvas in the middle of a scrolling
                                    // form is not where one looks closely, and a
                                    // pinch there fought the scroll for the
                                    // gesture. Reversed, the pinch is wired where
                                    // the work fills the screen, and the ordinary
                                    // canvas carries no transform at all.
                                    .then(
                                        if (presentation) {
                                            Modifier.pointerInput(item.id) {
                                                detectTransformGestures { _, pan, zoom, _ ->
                                                    if (zoom != 1f) viewModel.scaleCanvasZoom(zoom)
                                                    if (pan != Offset.Zero) viewModel.panCanvas(pan.x, pan.y)
                                                }
                                            }
                                        } else {
                                            Modifier
                                        },
                                    )
                                    .then(
                                        if (presentation) {
                                            Modifier.graphicsLayer(
                                                scaleX = state.canvasZoom,
                                                scaleY = state.canvasZoom,
                                                translationX = state.canvasPanX,
                                                translationY = state.canvasPanY,
                                            )
                                        } else {
                                            Modifier
                                        },
                                    )
                            )
                            val preview = LocalPlacement.current
                            val paper = preview.paper
                            if (!presentation && paper.visible.value) preview.editor?.let { editor ->
                                PlacementOverlay(editor, paper, paper.selected, !state.isRunning,
                                    select = { paper.selected = it.index },
                                    apply = { answer ->
                                        paper.error = answer == null
                                        answer?.let { viewModel.applyPlacementAnswer(editor.source, it) }
                                    })
                            }
                        }
                    }
                    if (presentation && !show3d) ArtworkDisplayStatus(previewStatus, Modifier.align(Alignment.Center))
                    if (presentation && state.demoWaitingSeconds != null) {
                        Surface(
                            modifier = Modifier
                                .align(Alignment.BottomEnd)
                                .padding(end = Dimens.radiusCard, bottom = Dimens.heroOverlayBottomInset),
                            shape = RoundedCornerShape(100),
                            color = HeroOverlayScrim,
                            border = BorderStroke(Dimens.hairline, HeroOverlayHairline),
                        ) {
                            Text(
                                S.remainingSeconds(state.demoWaitingSeconds ?: 0),
                                modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                                style = MaterialTheme.typography.labelLarge,
                                color = HeroOverlayInk,
                            )
                        }
                    }
                    if (presentation && presentationChromeVisible && instructionCaptionVisible && canShowInstructionCaption) {
                        PresentationCaption(
                            text = instructionCaptionText,
                            rotation = deviceRotation,
                            modifier = presentationCaptionPlacement(screenWidth),
                        )
                    }
                    if (presentation && presentationChromeVisible) {
                        PresentationControls(
                            modifier = Modifier
                                .align(Alignment.BottomCenter)
                                .padding(start = Dimens.spaceL, end = Dimens.spaceL, bottom = Dimens.spaceL),
                            counter = historyCounter,
                            // In 3D the zoom is the viewer's own, and resetting it
                            // returns to the front view matched to the 2D canvas.
                            zoomPercent = if (show3d) (ddl3dController.displayZoom * 100).toInt() else (state.canvasZoom * 100).toInt(),
                            onResetZoom = if (show3d) ddl3dController::reset else viewModel::resetCanvasZoom,
                            ddl3dLabel = if (ddl3dOffered) (if (state.canvas3d) "2D" else "3D") else null,
                            onToggle3d = { viewModel.setCanvas3d(!state.canvas3d) },
                            starred = item?.starred == true,
                            canGoOlder = canGoOlder,
                            canGoLatest = canGoLatest,
                            canGoNewer = canGoNewer,
                            canToggleStar = item != null,
                            captionEnabled = canShowInstructionCaption,
                            captionVisible = instructionCaptionVisible,
                            onGoOlder = viewModel::selectNextHistory,
                            onGoLatest = viewModel::selectLatestHistory,
                            onGoNewer = viewModel::selectPreviousHistory,
                            onToggleStar = { item?.let(viewModel::toggleStar) },
                            onEdit = viewModel::editPresentedHistory,
                            canEdit = item != null && item.trashed != true && !state.isRunning,
                            canOpenLineage = item != null && !state.isRunning,
                            lineageHistoryId = item?.id,
                            viewModel = viewModel,
                            onOpenLineage = { item?.let(viewModel::openWorkLineage) },
                            onToggleCaption = {
                                if (canShowInstructionCaption) {
                                    val nextVisible = !instructionCaptionVisible
                                    instructionCaptionVisible = nextVisible
                                    presentationPreferences.edit()
                                        .putBoolean(PRESENTATION_CAPTION_VISIBLE_KEY, nextVisible)
                                        .apply()
                                }
                            },
                            onClose = viewModel::exitCanvasPresentationMode,
                            onExport = item?.let { { exportSheetOpen = true } },
                            onGenerationInfo = item?.takeIf { state.refinementPreviewId == null }?.let { { generationInfoOpen = true } },
                        )
                        // What the export says (preparing, done, failed); under
                        // the canvas, where it goes otherwise, there is nothing
                        // in the full screen.
                        (canvasMessage ?: strings.exportPreparing("PNG").takeIf { pngExporting })?.let { message ->
                            Surface(
                                modifier = Modifier.align(Alignment.TopCenter).padding(Dimens.spaceL),
                                shape = RoundedCornerShape(100),
                                color = PresentationControlsSurface,
                            ) {
                                Text(message, modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                                    color = PresentationControlLabelMuted, style = MaterialTheme.typography.labelSmall)
                            }
                        }
                    }
                }
            }
            // Under the canvas: on the left the ways of looking at the same work,
            // on the right the one way out of the app. Getting a file used to be
            // two dropdown menus in this row and a third place in the settings.
            if (!presentation && showControls) item?.let {
                WrapRow(
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    RenderTab.entries.forEach { tab ->
                        MiniPill(
                            text = when (tab) {
                                RenderTab.Artwork -> S.renderTabArtwork
                                RenderTab.Prompt -> "Prompt"
                                RenderTab.Json -> "JSON"
                            },
                            // Web's canvas tabs: only the work has an icon; Prompt and JSON stay words.
                            icon = if (tab == RenderTab.Artwork) "tab-work" else null,
                            selected = state.renderTab == tab,
                            onClick = { viewModel.setRenderTab(tab) },
                        )
                    }
                    MiniPill(text = S.seriesTitle, icon = "btn-lineage-vertical", onClick = { item?.let(viewModel::openWorkLineage) })
                    if (state.refinementPreviewId == null) {
                        MiniPill(
                            text = S.workInfo,
                            onClick = { workInfoOpen = true },
                        )
                        MiniPill(text = S.generationInfoTitle, onClick = { generationInfoOpen = true })
                    }
                    MiniPill(text = S.exportButton, icon = "btn-export", onClick = { exportSheetOpen = true })
                    // The search over saved works (SPEC 2026-10-17). Its button
                    // was added to `CanvasPanel`, which nothing draws.
                    MiniPill(text = S.search, modifier = Modifier.testTag("CanvasWorkSearchEntry"), onClick = viewModel::openCanvasSearch)
                }
            }
        }
    }
    if (showControls && exportSheetOpen) item?.let {
        ExportSheet(
            item = it,
            templates = state.exportTemplates,
            onExportWorkPack = {
                workPackExportId = it.id
                exportSheetOpen = false
                workPackExportLauncher.launch("inku-works.inkupack")
            },
            onDismiss = { exportSheetOpen = false },
            onEditTemplates = {
                exportSheetOpen = false
                if (presentation) viewModel.exitCanvasPresentationMode()
                viewModel.setTab(AppTab.Settings)
                viewModel.setSettingsPane(SettingsPane.Export)
            },
            onExportDdl = {
                exportSheetOpen = false
                scope.launch {
                    canvasMessage = runCatching {
                        shareHistoryDdl(context, it, viewModel.ddlExportJson(it))
                        strings.exportDone("DDL", it.renderHashShort)
                    }.getOrElse { error -> messageFor(error, strings, strings.exportFailed("DDL")) }
                }
            },
            onExportSvg = { profile ->
                exportSheetOpen = false
                canvasMessage = strings.exportPreparing("SVG")
                scope.launch {
                    canvasMessage = runCatching {
                        shareHistorySvg(context, it, profile, viewModel.exportSvg(it, profile), state.watermarkSettings)
                        strings.exportDone("SVG", it.renderHashShort)
                    }.getOrElse { error -> messageFor(error, strings, strings.exportFailed("SVG")) }
                }
            },
            onExportPng = { heightPx ->
                exportSheetOpen = false
                pngExporting = true
                canvasMessage = strings.exportPreparing("PNG")
                scope.launch {
                    canvasMessage = runCatching {
                        shareHistoryPng(context, it, heightPx, state.watermarkSettings)
                        strings.exportDone("PNG", it.renderHashShort)
                    }.getOrElse { error -> messageFor(error, strings, strings.exportFailed("PNG")) }
                    pngExporting = false
                }
            },
            onExportShareCard = {
                exportSheetOpen = false
                pngExporting = true
                canvasMessage = strings.exportPreparing("PNG")
                scope.launch {
                    canvasMessage = runCatching {
                        app.inku.mobile.ui.export.shareWorkCardPng(context, it, state.watermarkSettings)
                        strings.exportDone("PNG", it.renderHashShort)
                    }.getOrElse { error -> messageFor(error, strings, strings.exportFailed("PNG")) }
                    pngExporting = false
                }
            },
        )
    }
    if (showControls && workInfoOpen && state.refinementPreviewId == null) item?.let {
        WorkInfoSheet(
            item = it,
            viewModel = viewModel,
            onOpenGenerationInfo = { generationInfoOpen = true },
            onDismiss = { workInfoOpen = false },
        )
    }
    if (showControls && generationInfoOpen && state.refinementPreviewId == null) item?.let {
        GenerationInfoSheet(item = it, viewModel = viewModel, onDismiss = { generationInfoOpen = false })
    }
    if (!presentation && showControls && pngExporting) {
        Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), verticalAlignment = Alignment.CenterVertically) {
            CircularProgressIndicator(modifier = Modifier.size(Dimens.spaceL), strokeWidth = Dimens.spaceXs)
            Text(canvasMessage ?: strings.exportPreparing("PNG"), color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelSmall)
        }
    } else if (!presentation && showControls) {
        canvasMessage?.let { Text(it, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelSmall) }
    }
    if (!presentation && showControls) item?.let {
        // Only the open tab's text is built, once per work: before, the JSON
        // text (two parses and a pretty print) was built and thrown away on
        // every recomposition of the default Artwork tab.
        when (state.renderTab) {
            RenderTab.Artwork -> null
            RenderTab.Prompt -> remember(sentPrompts, it.id, savedWorkContext, state.uiLanguage) {
                sentPrompts?.let { prompts ->
                    renderSentPrompts(prompts, savedWorkParityStrings(state.uiLanguage), catalogReadingPromptsExpected(it, savedWorkContext))
                } ?: savedWorkParityStrings(state.uiLanguage).sentPromptLoading
            }
            RenderTab.Json -> remember(it.id, it.renderMetadataJson, it.scoreJson) { renderJsonText(it) }
        }?.let { text ->
            CopyableRenderTextView(
                text,
                Modifier.fillMaxWidth().height(Dimens.renderTextViewHeight),
                ddl = it.normalizedDdl.takeIf { state.renderTab == RenderTab.Prompt },
                rangePreview = { bounds -> RangeArtworkPreview(it, bounds) },
            )
        }
    }
}

/**
 * The one way a work leaves the app.
 *
 * Three destinations used to be spread over two dropdown menus hanging off the
 * canvas card and a third pane in the settings, so "get a file out of this"
 * had no single place to look. A bottom sheet is where Android puts a list of
 * destinations, and it has room to say what each one is for -- the SVG profiles
 * needed a help popover to explain themselves inside a dropdown.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ExportSheet(
    item: HistoryItemEntity,
    templates: List<ExportTemplateEntity>,
    onExportWorkPack: () -> Unit,
    onDismiss: () -> Unit,
    onEditTemplates: () -> Unit,
    onExportDdl: () -> Unit,
    onExportSvg: (String) -> Unit,
    onExportPng: (Int) -> Unit,
    onExportShareCard: (() -> Unit)? = null,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceL),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Text(S.exportOf(item.renderHashShort), style = MaterialTheme.typography.titleMedium)
            TextButton(onClick = onExportWorkPack) { Text(S.savedWorkExportWorkPack) }
            if (onExportShareCard != null) {
                SvgExportOption(
                    title = S.shareCardTitle,
                    sub = S.shareCardSubtitle,
                    onClick = onExportShareCard,
                )
            }
            CompactLabel("DDL")
            SvgExportOption(title = S.ddlExportWithPlugins, sub = S.ddlExportWithPluginsNote, onClick = onExportDdl)
            CompactLabel("SVG")
            SvgExportOption(title = S.svgDisplay, sub = S.svgDisplayNote, onClick = { onExportSvg("display") })
            SvgExportOption(title = S.svgEditable, sub = S.svgEditableNote, onClick = { onExportSvg("editable") })
            SvgExportOption(title = S.svgGeneric, sub = S.svgPortableNote, onClick = { onExportSvg("compat") })
            SvgExportOption(title = S.svgLive, sub = S.svgLiveNote, onClick = { onExportSvg("live") })
            CompactLabel("PNG")
            templates.forEach { template ->
                SvgExportOption(
                    title = template.name,
                    sub = exportTemplateDescription(template.description, template.heightPx),
                    onClick = { onExportPng(template.heightPx) },
                )
            }
            SecondarySmallButton(text = S.templateEdit, onClick = onEditTemplates)
        }
    }
}

@Composable
private fun SvgExportOption(title: String, sub: String, onClick: () -> Unit) {
    Surface(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = MaterialTheme.colorScheme.surfaceVariant,
    ) {
        Column(
            modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        ) {
            Text(title, style = MaterialTheme.typography.labelMedium)
            Text(sub, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

// `SvgExportHelp` and its row lived here: a popover inside the SVG dropdown
// that explained what the three profiles were for. The bottom sheet says the
// same thing on the destination itself, so the explanation no longer needs a
// place to be opened from.

@Composable
private fun exportTemplateDescription(description: String, heightPx: Int): String {
    // The builtin rows are seeded with a blank description on purpose: theirs is
    // derived from the height, so it is composed here in the reader's language
    // instead of being frozen into the table at first launch.
    return description.ifBlank { LocalStrings.current.exportTemplateBuiltinDescription(heightPx) }
}

/**
 * The description and the action that draws it.
 *
 * The settings that used to head this panel -- the model, the colour catalog,
 * 写生 -- moved to [DrawSettingsRow] above, which is now the only place any
 * of them is opened from. What is left is the writing itself: the field, the
 * draw, and 解釈 (the DDL) under it.
 */
@Composable
private fun cameraStatusText(state: CameraCaptureState): String? = when (state) {
    CameraCaptureState.Idle -> null
    CameraCaptureState.Capturing -> S.cameraCapturing
    is CameraCaptureState.ReadyToEdit -> S.cameraReadyToEdit
    is CameraCaptureState.Failed -> when (state.reason) {
        CameraFailure.CaptureUnavailable -> S.cameraCaptureUnavailable
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DrawPanel(
    state: InkuUiState,
    viewModel: InkuViewModel,
    modifier: Modifier = Modifier,
    onDescriptionFocusChanged: (Boolean) -> Unit = {},
    onDescriptionPositioned: (Float) -> Unit = {},
) {
    if (state.selectedHistory?.trashed == true) {
        Text(state.prompt, style = MaterialTheme.typography.bodyLarge)
        return
    }
    var interpretationOpen by remember { mutableStateOf(false) }
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(S.description, style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
            TextButton(onClick = viewModel::clearPrompt, enabled = !state.isDrawing) { Text(S.newWork) }
        }
        Text(S.descriptionHint, style = MaterialTheme.typography.bodySmall)
        if (state.descriptionLocked && !state.historyAuthorityLoading) {
            Text(S.pipelineDdlAuthority, style = MaterialTheme.typography.bodySmall)
            TextButton(onClick = viewModel::startDescriptionVariation, enabled = !state.historyAuthorityLoading && !state.isDrawing) {
                Text(S.pipelineNewDescription)
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            verticalAlignment = Alignment.Top,
        ) {
            DenseMultilineInput(
                value = state.prompt,
                onValueChange = viewModel::setPrompt,
                modifier = Modifier
                    .weight(1f)
                    .testTag(DESCRIPTION_INPUT_TAG)
                    .onGloballyPositioned { onDescriptionPositioned(it.positionInWindow().y) },
                minLines = 3,
                maxLines = 8,
                enabled = !state.descriptionLocked && !state.isDrawing,
                onFocusChanged = onDescriptionFocusChanged,
            )
            CameraOriginalPhotoThumbnail(state.cameraSourcePhotoPath, state.uiLanguage.isEnglish)
        }
        Text(S.descriptionCommentHint, style = MaterialTheme.typography.bodySmall)
        cameraStatusText(state.cameraCaptureState)?.let { cameraStatus ->
            Text(
                cameraStatus,
                modifier = Modifier.semantics { contentDescription = cameraStatus },
                color = MaterialTheme.colorScheme.primary,
                style = MaterialTheme.typography.labelSmall,
            )
        }
        DrawSettingsRow(state, viewModel)
        // While the keyboard is up the same button is pinned above it, and two
        // 「描画する」 on one screen is a question about which one draws.
        if (!state.descriptionFocused) {
            DrawingActionButton(
                idleText = drawActionLabel(S),
                state = state,
                onClick = viewModel::draw,
                icon = "btn-paint",
            )
        }
        // 解釈 is the half of this screen one reaches for after the drawing, so
        // it is what the simple display mode leaves out. Before this stage the
        // mode's only effect was hiding the mascot and a duplicated chip row,
        // and both of those are gone.
        UiModeContainer(
            uiMode = state.uiMode,
            simpleContent = {},
            fullContent = {
                Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                    TextButton(onClick = { interpretationOpen = !interpretationOpen }) {
                        Text(if (interpretationOpen) S.interpretationHide else S.interpretationToggle)
                    }
                    if (interpretationOpen) {
                    // Web `DdlViewer` (`flex-wrap`, the label's `margin-right:auto`) and
                    // Swift's phone `WrappingHStack`: the heading on the left and its
                    // actions at the right end of one line, or, when the line is too
                    // narrow for both, the actions together on the next line, still at
                    // the right end, and no word cut short.
                    FlowRow(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                        itemVerticalAlignment = Alignment.CenterVertically,
                    ) {
                        DdlHeading(
                            InstructionLanguages.ofDdl(
                                ddl = state.ddl,
                                savedDdl = state.selectedHistory?.normalizedDdl,
                                savedLang = state.selectedHistory?.instructionLangResolved,
                                uiLang = state.uiLanguage.code,
                            ),
                        )
                        // A weighted item is placed on a line by its minimum intrinsic
                        // width, which for these words is one character. Taking the
                        // maximum one keeps the actions off a line they would not fit
                        // whole; the weight then gives them the rest of their line.
                        DdlActionRow(
                            state,
                            viewModel,
                            Modifier.weight(1f).width(IntrinsicSize.Max),
                        )
                    }
                    if (state.saijikiOpen) {
                        SaijikiPanel(state, viewModel)
                    }
                    val preview = LocalPlacement.current
                    DdlPreviewBox(
                        placement = preview.editor,
                        state = state,
                        viewModel = viewModel,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    preview.Notice(state)
                    if (preview.editor?.marks?.any { !it.row.isNull("overlay") } == true) {
                        var show by preview.paper.visible
                        FilterChip(show, { show = !show }, { Text(placementText("show", S.code == "ja")) })
                    }
                    DrawingActionButton(
                        idleText = S.drawFromDdlButton,
                        icon = "btn-replay-ddl",
                        state = state,
                        onClick = {
                            preview.submission(state)?.let(viewModel::drawFromDdl)
                        },
                        tonal = true,
                        enabled = DdlSource.hasBody(state.ddl) && preview.editor != null,
                    )
                    }
                }
            },
        )
    }
}

@Composable
private fun BatchPanel(
    state: InkuUiState,
    viewModel: InkuViewModel,
    modifier: Modifier = Modifier,
    onEditorFocusChanged: (Boolean) -> Unit = {},
) {
    val nonEmpty = remember(state.batchText) { batchDrawableLines(state.batchText).size }
    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        CompactLabel(S.batch)
        NumberedBatchTextField(
            value = state.batchText,
            onValueChange = viewModel::setBatchText,
            enabled = !state.isDrawing,
            // `hasFocus` is true while any line has it, so moving between
            // lines does not drop the pinned button.
            modifier = Modifier.fillMaxWidth().onFocusChanged { onEditorFocusChanged(it.hasFocus) },
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Text(
                S.ofOneHundred(nonEmpty),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        val parityText = savedWorkParityStrings(state.uiLanguage)
        CompactLabel(parityText.batchRetryLimit)
        WrapRow(horizontal = Dimens.spaceXs, vertical = Dimens.spaceXs) {
            (0..5).forEach { retryLimit ->
                ChipButton(
                    text = retryLimit.toString(),
                    selected = state.batchRetryLimit == retryLimit,
                    enabled = !state.isDrawing,
                    onClick = { viewModel.setBatchRetryLimit(retryLimit) },
                )
            }
        }
        if (state.batchRetryRound > 0) {
            Text(parityText.batchRetryRound(state.batchRetryRound), style = MaterialTheme.typography.labelSmall)
        }
        if (!state.isDrawing) {
            if (state.batchPromptHistory.isNotEmpty()) {
                CompactLabel(S.batchHistory)
                WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
                    state.batchPromptHistory.forEach { prompt ->
                        // Two batches that open with the same line looked the
                        // same; the line count tells most of them apart.
                        val lines = remember(prompt) { batchDrawableLines(prompt).map { it.input } }
                        MiniPill(
                            text = S.batchHistoryPill(lines.firstOrNull()?.take(22) ?: S.history, lines.size),
                            onClick = { viewModel.restoreBatchPrompt(prompt) },
                        )
                    }
                }
            }
        }
        if (state.isDrawing && state.batchTotal > 0) {
            BatchProgressPanel(state)
        } else {
            DrawingActionButton(
                idleText = S.batchDrawButton,
                icon = "btn-paint",
                state = state,
                onClick = viewModel::runBatch,
            )
        }
        if (state.batchFailures.isNotEmpty() && !state.isDrawing) {
            BatchFailureSummary(state)
            SecondarySmallButton(
                text = parityText.batchRetry,
                onClick = viewModel::retryFailedBatch,
                enabled = state.batchCanRetry,
            )
        }
        if (!state.isDrawing) state.message?.let { Text(it, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.bodySmall) }
        MetaPanel(state)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun NumberedBatchTextField(
    value: String,
    onValueChange: (String) -> Unit,
    enabled: Boolean,
    modifier: Modifier = Modifier,
) {
    val lines = remember(value) { splitBatchEditorLines(value) }
    val lineCount = maxOf(lines.size, 1)
    val scrollState = rememberScrollState()
    val bringIntoViewRequester = remember { BringIntoViewRequester() }
    val scope = rememberCoroutineScope()
    val textStyle = MaterialTheme.typography.bodySmall.copy(
        color = MaterialTheme.colorScheme.onSurface,
        lineHeight = TypeScale.denseLineHeight * LocalUiTextScale.current,
    )

    Surface(
        modifier = modifier
            .height(Dimens.batchEditorHeight)
            .bringIntoViewRequester(bringIntoViewRequester),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = LocalInkuColors.current.inputWellSurface,
        border = BorderStroke(Dimens.hairline, MaterialTheme.colorScheme.outline),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .clipToBounds()
                .verticalScroll(scrollState)
                .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        ) {
            lines.forEachIndexed { index, line ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    verticalAlignment = Alignment.Top,
                ) {
                    Text(
                        (index + 1).toString(),
                        style = textStyle,
                        textAlign = TextAlign.End,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.width(Dimens.batchLineNumberWidth),
                    )
                    BasicTextField(
                        value = line,
                        onValueChange = { edited ->
                            onValueChange(replaceBatchEditorLine(lines, index, edited))
                        },
                        enabled = enabled,
                        textStyle = textStyle,
                        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                        modifier = Modifier
                            .weight(1f)
                            .heightIn(min = Dimens.batchLineHeight)
                            .onFocusChanged { focusState ->
                                if (focusState.isFocused) {
                                    scope.launchImeBringIntoViewGuard(bringIntoViewRequester)
                                }
                            },
                    )
                    if (enabled && line.isEmpty()) {
                        TextButton(
                            onClick = { onValueChange(removeBatchEditorLine(lines, index)) },
                        ) {
                            Text(S.delete)
                        }
                    }
                }
            }
            if (lineCount < 6) {
                Spacer(Modifier.height(Dimens.batchLineHeight * (6 - lineCount)))
            }
        }
    }
}

internal fun splitBatchEditorLines(value: String): List<String> {
    return normalizeBatchText(value).split('\n')
}

internal fun replaceBatchEditorLine(lines: List<String>, index: Int, edited: String): String {
    val replacement = splitBatchEditorLines(edited)
    val next = lines.toMutableList()
    next.removeAt(index)
    next.addAll(index, replacement)
    return next.joinToString("\n")
}

internal fun removeBatchEditorLine(lines: List<String>, index: Int): String {
    if (lines.size <= 1) return lines.singleOrNull().orEmpty()
    val next = lines.toMutableList()
    next.removeAt(index)
    return next.joinToString("\n")
}

@Composable
private fun BatchProgressPanel(state: InkuUiState) {
    Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(Dimens.radiusCard), modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(Dimens.spaceL), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
            state.batchLatestHashShort?.let {
                Text(S.latestOf(it), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
            }
            state.batchActiveLine?.let { line ->
                Text(S.lineNumber(line), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.secondary)
            }
            RenderTextView(
                state.batchActiveDdl ?: S.awaitingInterpretation,
                modifier = Modifier.fillMaxWidth().height(Dimens.batchProgressHeight),
            )
        }
    }
}

@Composable
private fun BatchFailureSummary(state: InkuUiState) {
    Surface(color = LocalInkuColors.current.failureSummaryWash, shape = RoundedCornerShape(Dimens.radiusCard), modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(Dimens.spaceL), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
            Text(S.batchTally(state.batchSuccess, state.batchFailures.size, state.batchTotal), style = MaterialTheme.typography.titleSmall)
            Text(S.failedLines, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            state.batchFailures.forEach { failure ->
                Text(
                    S.batchFailureLine(failure.line, failure.input, failure.message),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
private fun DemoPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    // No scroll of its own. The panel lives inside DemoSettingsPanel's scroll,
    // and a vertical scroll measured inside another is given an unbounded
    // height and throws: opening 設定 > デモ closed the app every time.
    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        CanvasHeroCard(
            state,
            viewModel,
            showControls = false,
            maxPreviewHeight = Dimens.demoPreviewMaxHeight,
            canvasAspectOverride = DemoCanvasAspectId,
        )

        CompactLabel(S.producedInstructions)
        Surface(
            color = MaterialTheme.colorScheme.surface,
            shape = RoundedCornerShape(Dimens.radiusCard),
            border = BorderStroke(Dimens.hairline, MaterialTheme.colorScheme.outline),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text(
                state.demoGeneratedPrompt.ifBlank { "—" },
                modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceL),
                style = MaterialTheme.typography.bodyMedium,
                lineHeight = TypeScale.proseLineHeight * LocalUiTextScale.current,
                color = if (state.demoGeneratedPrompt.isBlank()) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
            )
        }

        DrawingActionButton(
            idleText = S.demoStartButton,
            icon = "btn-paint",
            state = state,
            onClick = viewModel::startDemo,
        )

        if (state.demoGeneratedDdl != null) {
            CompactLabel(S.producedInterpretation)
            RenderTextView(
                state.demoGeneratedDdl,
                modifier = Modifier.fillMaxWidth().height(Dimens.demoPanelHeight),
            )
        }
        MetaPanel(
            state,
            catalogIdOverride = state.demoCurrentCatalogId ?: state.selectedHistory?.colorCatalogId,
            canvasAspectOverride = DemoCanvasAspectId,
        )
    }
}

internal fun historyGridStarIcon(starred: Boolean): String = if (starred) "btn-star-filled" else "btn-star"

@Composable
private fun HistoryScreen(
    state: InkuUiState,
    history: List<HistoryListItem>,
    viewModel: InkuViewModel,
    gridState: LazyGridState,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val strings = S
    var pendingPack by remember { mutableStateOf<app.inku.mobile.data.workpack.WorkPack?>(null) }
    var packPlan by remember { mutableStateOf<JSONObject?>(null) }
    var packError by remember { mutableStateOf<String?>(null) }
    var packBusy by remember { mutableStateOf(false) }
    var pendingBulkPackIds by remember { mutableStateOf<Set<String>>(emptySet()) }
    fun stageWorkPackUri(uri: android.net.Uri) {
        scope.launch {
            packBusy = true
            try {
                val pack = withContext(Dispatchers.IO) {
                    requireNotNull(context.contentResolver.openInputStream(uri)).use {
                        app.inku.mobile.data.workpack.WorkPackReader.read(it, context.cacheDir)
                    }
                }
                try {
                    packPlan = viewModel.previewWorkPack(pack)
                    pendingPack = pack
                } catch (error: Throwable) {
                    pack.close()
                    throw error
                }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                packError = messageFor(error, strings, strings.operationFailed)
            } finally { packBusy = false }
        }
    }
    val packPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) stageWorkPackUri(uri)
    }
    val bulkPackSaver = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        val ids = pendingBulkPackIds
        pendingBulkPackIds = emptySet()
        if (uri != null && ids.isNotEmpty()) {
            scope.launch {
                packBusy = true
                try {
                    val bytes = viewModel.exportWorkPackMany(ids)
                    withContext(Dispatchers.IO) {
                        requireNotNull(context.contentResolver.openOutputStream(uri, "w")).use { it.write(bytes) }
                    }
                    viewModel.setHistorySelectionMode(false)
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (error: Exception) {
                    packError = messageFor(error, strings, strings.exportFailed("work pack"))
                } finally { packBusy = false }
            }
        }
    }
    val appInstance = context.applicationContext as? app.inku.mobile.InkuApplication
    val incomingPackUri by (appInstance?.pendingWorkPackUri?.collectAsState() ?: remember { mutableStateOf(null) })
    LaunchedEffect(incomingPackUri) {
        val uri = incomingPackUri ?: return@LaunchedEffect
        appInstance?.pendingWorkPackUri?.value = null
        stageWorkPackUri(uri)
    }
    DisposableEffect(pendingPack) {
        val staged = pendingPack
        onDispose { staged?.close() }
    }
    val trashed by viewModel.trashedItems.collectAsState()
    val currentPlan = packPlan
    val currentPack = pendingPack
    if (currentPlan != null && currentPack != null) {
        AlertDialog(
            onDismissRequest = { if (!packBusy) { pendingPack = null; packPlan = null } },
            title = { Text(S.historyWorkPackPreview) },
            text = {
                // A trashed work is skipped too, but is not "already present": it is counted apart (2026-12-11).
                val inTrash = currentPlan.optInt("skipped_trashed")
                Column {
                    Text(S.historyWorkPackCounts(currentPlan.getJSONArray("works").length(), currentPlan.getInt("skipped") - inTrash,
                        currentPack.refinementCount(currentPlan), currentPlan.getJSONObject("node_roots").length(),
                        currentPlan.getJSONArray("edges").length()))
                    if (inTrash > 0) Text(S.historyWorkPackTrashed(inTrash))
                }
            },
            confirmButton = {
                TextButton(enabled = !packBusy, onClick = {
                    scope.launch {
                        packBusy = true
                        try {
                            viewModel.importWorkPack(currentPack)
                            pendingPack = null
                            packPlan = null
                        } catch (cancelled: CancellationException) {
                            throw cancelled
                        } catch (error: Exception) {
                            packError = messageFor(error, strings, strings.operationFailed)
                        } finally { packBusy = false }
                    }
                }) { Text(S.historyWorkPackAccept) }
            },
            dismissButton = { TextButton(enabled = !packBusy, onClick = { pendingPack = null; packPlan = null }) { Text(S.cancel) } },
        )
    }
    packError?.let { error ->
        AlertDialog(onDismissRequest = { packError = null }, title = { Text(S.historyWorkPackImport) },
            text = { Text(error) }, confirmButton = { TextButton(onClick = { packError = null }) { Text(S.close) } })
    }
    LibraryHomeScreen(
        state = state,
        history = history,
        trashed = trashed,
        viewModel = viewModel,
        gridState = gridState,
        onImportWorkPack = { packPicker.launch(arrayOf("*/*")) },
        workPackBusy = packBusy,
        onExportSelectedWorkPack = { ids ->
            if (ids.isNotEmpty()) {
                pendingBulkPackIds = ids
                bulkPackSaver.launch("inku-works-${ids.size}.inkupack")
            }
        },
        onExportSelectedContactSheet = { ids ->
            if (ids.isNotEmpty()) {
                scope.launch {
                    packBusy = true
                    try {
                        val items = viewModel.loadContactSheetItems(ids)
                        if (items.isNotEmpty()) {
                            app.inku.mobile.ui.export.shareContactSheetPng(context, items, state.watermarkSettings)
                        }
                    } catch (cancelled: CancellationException) {
                        throw cancelled
                    } catch (error: Exception) {
                        packError = messageFor(error, strings, strings.exportFailed("PNG"))
                    } finally { packBusy = false }
                }
            }
        },
    )
}

@Composable
private fun HistoryGridScrollbar(gridState: LazyGridState, modifier: Modifier = Modifier) {
    val layout = gridState.layoutInfo
    val total = layout.totalItemsCount
    val visible = layout.visibleItemsInfo.size
    if (visible == 0 || total <= visible) return

    val first = layout.visibleItemsInfo.firstOrNull()
    val itemFraction = if (first == null || first.size.height == 0) 0f else {
        gridState.firstVisibleItemScrollOffset.toFloat() / first.size.height
    }
    val maxFirst = (total - visible).coerceAtLeast(1)
    val progress = if (!gridState.canScrollForward) 1f else {
        ((gridState.firstVisibleItemIndex + itemFraction) / maxFirst).coerceIn(0f, 1f)
    }
    val currentProgress by rememberUpdatedState(progress)
    val density = LocalDensity.current
    val minimumThumbPx = with(density) { Dimens.touchTarget.toPx() }
    val worksScrollbarLabel = S.worksScrollbarDescription
    val railColor = MaterialTheme.colorScheme.outline.copy(alpha = 0.42f)
    val thumbColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.95f)
    val scope = rememberCoroutineScope()
    var trackHeightPx by remember { mutableStateOf(0) }
    val thumbHeightPx = (trackHeightPx * visible.toFloat() / total).coerceAtLeast(minimumThumbPx)
        .coerceAtMost(trackHeightPx.toFloat())
    val thumbTravelPx = (trackHeightPx - thumbHeightPx).coerceAtLeast(0f)
    val scrollToFraction: (Float) -> Unit = { fraction ->
        val target = if (fraction >= 0.99f) total - 1 else (fraction.coerceIn(0f, 1f) * maxFirst).roundToInt()
        scope.launch { gridState.scrollToItem(target) }
    }
    val currentScrollToFraction by rememberUpdatedState(scrollToFraction)
    val currentThumbHeightPx by rememberUpdatedState(thumbHeightPx)
    val currentThumbTravelPx by rememberUpdatedState(thumbTravelPx)
    Box(
        modifier = modifier
            .fillMaxHeight()
            .width(Dimens.touchTarget)
            .padding(vertical = Dimens.spaceM)
            .onSizeChanged { trackHeightPx = it.height }
            .semantics {
                contentDescription = worksScrollbarLabel
                progressBarRangeInfo = ProgressBarRangeInfo(progress, 0f..1f)
                setProgress { value -> scrollToFraction(value); true }
            }
            .pointerInput(total) {
                val touchSlop = viewConfiguration.touchSlop
                awaitPointerEventScope {
                    while (true) {
                        val down = awaitPointerEvent(PointerEventPass.Initial).changes
                            .firstOrNull { it.pressed && !it.previousPressed } ?: continue
                        val start = down.position
                        val thumbTop = currentProgress * currentThumbTravelPx
                        val grabOffset = if (start.y in thumbTop..(thumbTop + currentThumbHeightPx)) {
                            start.y - thumbTop
                        } else {
                            currentThumbHeightPx / 2f
                        }
                        var dragging = false
                        while (true) {
                            val change = awaitPointerEvent(PointerEventPass.Initial).changes
                                .firstOrNull { it.id == down.id } ?: break
                            if (!change.pressed) {
                                if (!dragging && currentThumbTravelPx > 0f) {
                                    currentScrollToFraction((change.position.y - currentThumbHeightPx / 2f) / currentThumbTravelPx)
                                }
                                break
                            }
                            if (dragging || abs(change.position.y - start.y) > touchSlop) {
                                dragging = true
                                if (currentThumbTravelPx > 0f) {
                                    currentScrollToFraction((change.position.y - grabOffset) / currentThumbTravelPx)
                                }
                                change.consume()
                            }
                        }
                    }
                }
            },
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val railX = size.width - Dimens.scrollRailInset.toPx()
            val railHalf = Dimens.scrollRailWidth.toPx() / 2f
            val thumbHalf = Dimens.scrollThumbWidth.toPx() / 2f
            drawRoundRect(
                color = railColor,
                topLeft = Offset(railX - railHalf, 0f),
                size = Size(railHalf * 2f, size.height),
                cornerRadius = CornerRadius(railHalf),
            )
            drawRoundRect(
                color = thumbColor,
                topLeft = Offset(railX - thumbHalf, progress * thumbTravelPx),
                size = Size(thumbHalf * 2f, thumbHeightPx),
                cornerRadius = CornerRadius(thumbHalf),
            )
        }
    }
}

@Composable
private fun HistoryHeader(
    state: InkuUiState,
    sourceCount: Int,
    filteredCount: Int,
    trashedCount: Int,
    viewModel: InkuViewModel,
    onImportWorkPack: () -> Unit,
    workPackBusy: Boolean,
) {
    var searchOpen by remember { mutableStateOf(state.historySearchQuery.isNotBlank()) }
    // The search icon opens the field ready to type; before, a second tap on
    // the field itself was needed to bring up the keyboard.
    val searchFocus = remember { FocusRequester() }
    var focusSearch by remember { mutableStateOf(false) }
    val searchLabel = S.searchPlaceholderLong
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs), modifier = Modifier.fillMaxWidth()) {
        StudioHeader(S.worksTitle, viewModel)
        WorkNotice(state.workNotice, viewModel)
        if (state.historyTrashView) {
            // The trash lists every work in it; search and the star filter are
            // the works' own.
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                Spacer(Modifier.weight(1f))
                ChipButton(
                    S.trashView(trashedCount),
                    selected = true,
                    modifier = Modifier.testTag(TRASH_VIEW_TAG),
                    onClick = { viewModel.setHistoryTrashView(false) },
                )
            }
            return@Column
        }
        TextButton(onClick = onImportWorkPack, enabled = !workPackBusy) { IconBeside("lib-import-pack") { Text(S.historyWorkPackImport) } }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), modifier = Modifier.fillMaxWidth()) {
            Text(S.filteredOfTotal(filteredCount, sourceCount), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            TextButton(
                onClick = {
                    searchOpen = !searchOpen
                    focusSearch = searchOpen
                },
                modifier = Modifier.size(Dimens.touchTarget).semantics { contentDescription = searchLabel },
            ) { Text("⌕", style = MaterialTheme.typography.titleLarge) }
            ChipButton(S.starredOnly, selected = state.historyStarredOnly, icon = if (state.historyStarredOnly) "btn-star-filled" else "btn-star", onClick = viewModel::toggleHistoryStarredFilter)
        }
        Row(modifier = Modifier.fillMaxWidth()) {
            Spacer(Modifier.weight(1f))
            ChipButton(
                S.trashView(trashedCount),
                modifier = Modifier.testTag(TRASH_VIEW_TAG),
                onClick = { viewModel.setHistoryTrashView(true) },
            )
        }
        if (searchOpen || state.historySearchQuery.isNotBlank()) {
            ImeAwareOutlinedTextField(
                value = state.historySearchQuery,
                onValueChange = viewModel::setHistorySearchQuery,
                label = S.searchPlaceholderLong,
                modifier = Modifier.fillMaxWidth().focusRequester(searchFocus),
                singleLine = true,
            )
            LaunchedEffect(focusSearch) {
                if (focusSearch) {
                    searchFocus.requestFocus()
                    focusSearch = false
                }
            }
        }
    }
}

/** So that an instrumented test can count the cards rather than the labels. */
internal const val LINEAGE_NODE_TAG = "lineage_node"
internal const val LINEAGE_TRASHED_TAG = "lineage_trashed"
internal const val TRASH_ENTRY_TAG = "trash_entry"
internal const val TRASH_VIEW_TAG = "trash_view"
internal const val TRASH_RESTORE_TAG = "trash_restore"
internal const val TRASH_DELETE_TAG = "trash_delete"
internal const val LINEAGE_STAR_TAG = "lineage_star"
internal const val WORK_LINEAGE_ENTRY_TAG = "work_lineage_entry"
internal const val LINEAGE_MENU_TAG = "lineage_menu"
internal const val LINEAGE_GRAPH_TAG = "lineage_graph"

/** Tags for the refinement, so a test counts candidates rather than labels. */
internal const val LAYOUT_REFINE_ENTRY_TAG = "layout_refine_entry"
internal const val COLOR_REFINE_ENTRY_TAG = "color_refine_entry"
internal const val DDL_ENTRY_TAG = "ddl_entry"
internal const val REFINE_CANDIDATE_TAG = "refine_candidate"
internal const val REFINE_SAVE_TAG = "refine_save"
internal const val REFINE_STOP_TAG = "refine_stop"
internal const val REFINE_GENERATE_TAG = "refine_generate"

/** The model comparison entry on a lineage card, beside 描画要素 (SPEC `:618`). */
internal const val MODEL_ENTRY_TAG = "model_entry"

/** Tags for the sub-view chips and the model selection grid. */
internal fun refinementSubviewTag(subview: RefinementSubview): String = "refine_subview_${subview.id}"
internal fun modelChoiceTag(modelId: String): String = "model_choice_$modelId"

/** The models over the camera preview. */
internal const val CAMERA_MODEL_OVERLAY_TAG = "camera_model_overlay"

/**
 * 作品の系譜 -- the port of web's `LineagePanel.svelte`, cut to what contract
 * 2/5 asks for: the ancestors and two generations of descendants of the work on
 * screen, each with its thumbnail, its generation and its state, each edge with
 * its Japanese label, and the button that starts a new root.
 *
 * The remaining tools web puts on its cards -- trash, note, the colophon and
 * promotion of a `lineage_only` node -- are not here. Some belong to other
 * contracts and some need producers this client does not have.
 */
@Composable
internal fun LineageScreen(state: InkuUiState, viewModel: InkuViewModel) {
    val graph = state.lineageGraph
    Column(
        modifier = Modifier.fillMaxSize().padding(horizontal = Dimens.spaceXl, vertical = Dimens.spaceM),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        StudioHeader(if (state.refinementOpen) S.reviseWork else S.workLineage, viewModel,
            onBack = { if (state.refinementOpen) viewModel.requestCloseRefinement() else if (state.workContextId != null) viewModel.closeWorkContext() else viewModel.openStudio() })
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Spacer(Modifier.weight(1f))
            // web puts the same button in the same place, at the right of the
            // panel header (LineagePanel.svelte:788). The wording is web's.
            ChipButton(S.makeNewOrigin, icon = "btn-new-root", onClick = viewModel::detachLineage)
        }
        WorkNotice(state.workNotice, viewModel)
        // A redraw with or without 写生 and a drawing from the DDL editor run
        // while the lineage stays on screen; without this row the screen showed
        // neither their progress, a way to stop them, nor why one failed.
        // Refinement candidates report in their own panel.
        if (state.isDrawing) {
            RunStatusRow(state, viewModel)
        } else if (!state.refinementOpen) {
            state.message?.takeIf { it.isNotBlank() }?.let { message ->
                Text(message, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelSmall)
            }
        }
        when {
            state.refinementOpen -> RefinementPanel(state, viewModel)
            state.lineageLoading && graph == null ->
                Text(S.lineageLoading, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            graph == null || graph.nodes.isEmpty() ->
                Text(S.lineageEmpty, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            else -> LineageColumns(graph, viewModel, overviewOpen = state.lineageOverviewOpen)
        }
    }
}

/**
 * 推敲 -- the port of web's 推敲 tab, cut to the one entry SPEC `:618` puts on a
 * lineage card (S.refinementElements). The comparison sub-views beside it there belong to
 * other contracts.
 *
 * The radio selects one of the two active elements at a time.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun RefinementPanel(state: InkuUiState, viewModel: InkuViewModel) {
    val parent = state.refinementParent
    val parityStrings = savedWorkParityStrings(LocalUiLanguage.current)
    val busy = state.refinementBusy || state.refinementCandidates.any { it.saveState == RefinementSaveState.Saving }
    var compareCandidate by remember { mutableStateOf<RefinementCandidate?>(null) }
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Text(when (state.refinementSubview) {
                RefinementSubview.ColorArrangement -> parityStrings.colorArrangementAction
                RefinementSubview.Ground -> parityStrings.groundAction
                else -> LocalStrings.current.comparisonKindDescription(state.refinementSubview.id)
            }, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Medium, modifier = Modifier.weight(1f))
            ChipButton(S.close, enabled = !busy, onClick = viewModel::requestCloseRefinement)
        }

        parent?.let { RefinementTargetWorkCard(item = it) }

        // 調整・モデル (SPEC :616). Two faces of one screen.
        WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
            RefinementSubview.entries.forEach { subview ->
                ChipButton(
                    text = when (subview) {
                        RefinementSubview.ColorArrangement -> parityStrings.colorArrangementAction
                        RefinementSubview.Ground -> parityStrings.groundAction
                        else -> LocalStrings.current.comparisonKindLabel(subview.id)
                    },
                    selected = state.refinementSubview == subview,
                    enabled = !busy,
                    modifier = Modifier.testTag(refinementSubviewTag(subview)),
                    onClick = { viewModel.setRefinementSubview(subview) },
                )
            }
        }

        Text(
            when (state.refinementSubview) {
                RefinementSubview.Adjust -> S.refineOneKindOnly
                RefinementSubview.Model -> S.comparisonModelChoiceBlocked
                RefinementSubview.ColorArrangement -> parityStrings.colorArrangementAction
                RefinementSubview.Ground -> parityStrings.groundAction
            } + (parent?.let {
                S.parentSuffix(it.renderHashShort, it.colorCatalogId?.let { id -> ColorCatalogs.currentDisplayCatalog(id)?.name ?: id } ?: "—")
            } ?: ""),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        state.groundCurrentLabel?.takeIf { state.refinementSubview == RefinementSubview.Ground }?.let {
            Text(parityStrings.currentGround(it), style = MaterialTheme.typography.bodySmall)
        }
        WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs) {
            Text(parityStrings.wild, style = MaterialTheme.typography.labelMedium)
            listOf(null to parityStrings.inherit, true to parityStrings.on, false to parityStrings.off).forEach { (value, label) ->
                ChipButton(label, selected = state.refinementWildOverride == value, enabled = !busy,
                    onClick = { viewModel.setRefinementWildOverride(value) })
            }
        }

        when (state.refinementSubview) {
            RefinementSubview.Adjust -> RefinementAdjustControls(state, viewModel)
            RefinementSubview.Model -> ModelInspectionControls(state, viewModel)
            RefinementSubview.ColorArrangement, RefinementSubview.Ground -> Unit
        }

        WrapRow(
            horizontal = Dimens.spaceM,
            vertical = Dimens.spaceM,
        ) {
            // Layout offers one or four candidates. The colour
            // change draws every other catalogue, so it has no count.
            if (state.refinementSubview == RefinementSubview.Adjust && state.refinementElement != RefinementElement.Color) {
                listOf(1, 4).forEach { count ->
                    ChipButton(
                        text = S.optionCount(count),
                        selected = state.refinementCount == count,
                        enabled = !busy,
                        onClick = { viewModel.setRefinementCount(count) },
                    )
                }
            }
            ChipButton(
                text = if (state.refinementBusy) S.working else S.makeCandidates,
                modifier = Modifier.testTag(REFINE_GENERATE_TAG),
                enabled = !busy && !(state.refinementSubview == RefinementSubview.ColorArrangement && state.colorArrangementExhausted),
                onClick = viewModel::generateRefinementCandidates,
            )
        }

        if (state.refinementSubview == RefinementSubview.ColorArrangement && state.colorArrangementExhausted) {
            Text(parityStrings.noMoreArrangements, style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        if (state.refinementBusy && state.refinementSubview == RefinementSubview.Model) {
            RunStatusRow(state, viewModel)
        }
        RefinementProgressLanes(
            lanes = refinementProgressLanes(
                candidateCount = state.refinementPlannedCount,
                completedCount = state.refinementCandidates.size - state.refinementRoundStartCount,
                busy = state.refinementBusy,
            ),
            selectedMascotKind = state.mascotKind,
        )

        // 「開始3秒後から共通デザインの停止ボタンでAPI要求を中断できる」.
        if (state.refinementCanAbort) {
            ChipButton(S.stop, modifier = Modifier.testTag(REFINE_STOP_TAG), onClick = viewModel::abortRefinementCandidates)
        }

        state.refinementStatus?.let {
            Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
        }

        val selectedUnsaved = state.refinementCandidates.any { it.selected && it.saveState == RefinementSaveState.Unsaved }
        if (selectedUnsaved) ChipButton(parityStrings.saveSelected, enabled = !busy,
            modifier = Modifier.testTag("RefinementSaveSelected"), onClick = viewModel::saveSelectedRefinementCandidates)

        // 「2列（1案のみ全幅1列）でダイアログ内に収めて表示」.
        val columns = if (state.refinementCandidates.size <= 1) 1 else 2
        state.refinementCandidates.chunked(columns).forEach { row ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                row.forEach { candidate ->
                    RefinementCandidateCard(
                        candidate = candidate,
                        shownOnCanvas = state.refinementPreviewId == candidate.id,
                        onSave = { viewModel.saveRefinementCandidate(candidate.id) },
                        onPreview = {
                            viewModel.previewRefinementCandidate(candidate.id)
                            compareCandidate = candidate
                        },
                        onToggleSelected = if (state.refinementCandidates.size > 1) {
                            { viewModel.toggleRefinementCandidateSelection(candidate.id) }
                        } else null,
                        enabled = !busy,
                        modifier = Modifier.weight(1f),
                    )
                }
                repeat(columns - row.size) { Spacer(modifier = Modifier.weight(1f)) }
            }
        }
    }
    compareCandidate?.let { cand ->
        RefinementCandidateCompareDialog(
            parent = parent,
            candidate = cand,
            onSave = { if (!busy) viewModel.saveRefinementCandidate(cand.id) },
            onDismiss = { compareCandidate = null },
        )
    }
}

internal enum class RefinementProgressLaneState {
    Done,
    Running,
    Waiting,
}

/**
 * The generator is sequential: completed candidates precede one running turn,
 * and every later turn is waiting. A single candidate needs no lane row.
 */
internal fun refinementProgressLanes(
    candidateCount: Int,
    completedCount: Int,
    busy: Boolean,
): List<RefinementProgressLaneState> {
    if (!busy || candidateCount <= 1) return emptyList()
    val completed = completedCount.coerceIn(0, candidateCount)
    return List(candidateCount) { index ->
        when {
            index < completed -> RefinementProgressLaneState.Done
            index == completed -> RefinementProgressLaneState.Running
            else -> RefinementProgressLaneState.Waiting
        }
    }
}

/** Shows sequential refinement turns without implying web-style fan-out. */
@Composable
private fun RefinementProgressLanes(
    lanes: List<RefinementProgressLaneState>,
    selectedMascotKind: String,
) {
    if (lanes.isEmpty()) return
    val runningMascotKind = if (selectedMascotKind == "incu") "yuragi" else "incu"
    // Four to a row: the colour change draws every other catalogue, and a
    // dozen lanes side by side would leave each too narrow to read.
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        lanes.withIndex().chunked(REFINEMENT_LANES_PER_ROW).forEach { row ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                row.forEach { (index, lane) ->
                    Surface(
                        modifier = Modifier
                            .weight(1f)
                            .testTag("refinement_progress_lane_${index + 1}_${lane.name.lowercase()}"),
                        shape = RoundedCornerShape(Dimens.radiusCard),
                        color = MaterialTheme.colorScheme.surface,
                        border = BorderStroke(Dimens.hairline, MaterialTheme.colorScheme.outline),
                    ) {
                        Column(
                            modifier = Modifier.padding(Dimens.spaceXs),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                        ) {
                            Text(
                                text = "${index + 1}",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            when (lane) {
                                RefinementProgressLaneState.Done -> Box(
                                    modifier = Modifier.size(Dimens.buttonHeightSmall),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = "✓",
                                        style = MaterialTheme.typography.titleMedium,
                                        color = MaterialTheme.colorScheme.secondary,
                                    )
                                }
                                RefinementProgressLaneState.Running ->
                                    MascotWidget(mascotKind = runningMascotKind)
                                RefinementProgressLaneState.Waiting -> Box(
                                    modifier = Modifier.size(Dimens.buttonHeightSmall),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = "·",
                                        style = MaterialTheme.typography.titleMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                }
                // A short last row keeps the width of the rows above it.
                if (lanes.size > REFINEMENT_LANES_PER_ROW) {
                    repeat(REFINEMENT_LANES_PER_ROW - row.size) { Spacer(modifier = Modifier.weight(1f)) }
                }
            }
        }
    }
}

/** Lanes per row of [RefinementProgressLanes]. */
private const val REFINEMENT_LANES_PER_ROW = 4

/** Adjustment: color catalog and layout. */
@Composable
private fun RefinementAdjustControls(
    state: InkuUiState,
    viewModel: InkuViewModel,
) {
    WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
        RefinementElement.entries.forEach { element ->
            ChipButton(
                text = LocalStrings.current.refinementElementLabel(element.id),
                selected = state.refinementElement == element,
                onClick = { viewModel.setRefinementElement(element) },
            )
        }
    }

    if (state.refinementElement == RefinementElement.Layout) {
        WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
            RecomposeMode.entries.forEach { mode ->
                ChipButton(
                    text = S.recomposeModeLabel(mode.id),
                    selected = state.refinementLayoutMode == mode,
                    onClick = { viewModel.setRefinementLayoutMode(mode) },
                )
            }
        }
    }
}

/**
 * モデル検分: the models to compare (SPEC `:616`). Each draws both stages; the
 * modes that held one stage fixed were removed on 2026-09-30 (the author).
 *
 * No judge value is shown -- the SPEC says so twice, and there is nothing on
 * this screen that would carry one.
 */
@Composable
private fun ModelInspectionControls(state: InkuUiState, viewModel: InkuViewModel) {
    // Drawing models only: those that serve LLM, as on the drawing model chooser.
    val choices = modelChoicesFor(state, includeChatGpt = true)
    Text(S.modelsToCompare(MAX_COMPARE_SELECTION), style = MaterialTheme.typography.labelMedium)
    WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
        choices.forEach { choice ->
            val blocked = ComparisonPlanner.isModelChoiceBlocked(
                model = choice.id,
                targetStage1Model = state.refinementParent?.stage1Model.orEmpty(),
                targetStage2Model = state.refinementParent?.stage2Model.orEmpty(),
            )
            ChipButton(
                text = if (blocked) S.choiceSameAsTarget(choice.label) else choice.label,
                selected = choice.id in state.modelCompareSelectedModels,
                modifier = Modifier.testTag(modelChoiceTag(choice.id)),
                onClick = { viewModel.toggleModelCompareSelection(choice.id) },
            )
        }
    }
    state.modelCompareFailedModels.forEach { (id, error) ->
        Text("${choices.firstOrNull { it.id == id }?.label ?: id}: $error",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
    }
}

@Composable
internal fun RefinementCandidateCard(
    candidate: RefinementCandidate,
    shownOnCanvas: Boolean,
    onSave: () -> Unit,
    onPreview: () -> Unit,
    modifier: Modifier = Modifier,
    onDiscard: (() -> Unit)? = null,
    onToggleSelected: (() -> Unit)? = null,
    enabled: Boolean = true,
) {
    Card(
        modifier = modifier
            .testTag(REFINE_CANDIDATE_TAG)
            .border(Dimens.spaceXs, if (shownOnCanvas) MaterialTheme.colorScheme.primary else Color.Transparent, RoundedCornerShape(0.dp)),
        shape = RoundedCornerShape(0.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
            RefinementCandidateImage(
                renderHash = candidate.renderHash,
                svg = candidate.displaySvg,
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(1f)
                    .clickable(enabled = enabled, onClick = onPreview),
            )
            Column(modifier = Modifier.padding(horizontal = Dimens.spaceM).padding(bottom = Dimens.spaceM), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                if (onToggleSelected != null && candidate.saveState == RefinementSaveState.Unsaved) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(checked = candidate.selected, enabled = enabled, onCheckedChange = { onToggleSelected() },
                            modifier = Modifier.testTag("RefinementSelect:${candidate.id}"))
                        Text(savedWorkParityStrings(LocalUiLanguage.current).selectCandidate,
                            style = MaterialTheme.typography.labelSmall)
                    }
                }
                Text(candidate.label, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                candidate.plan.toolChange?.takeIf { it.mode == app.inku.mobile.data.refinement.ToolChangeMode.PerSentence }?.let { option ->
                    option.changes.forEach { change ->
                        val words = option.source.tools.associateBy { it.value }
                        val japanese = S === app.inku.mobile.ui.i18n.InkuStringsJa
                        // A tool the source does not list shows its value rather
                        // than throwing during composition.
                        val from = words[change.from]?.label(japanese) ?: change.from
                        val to = words[change.to]?.label(japanese) ?: change.to
                        Text("${change.index + 1}: $from → $to", style = MaterialTheme.typography.labelSmall)
                    }
                }
                candidate.plan.recomposeMode?.let { mode ->
                    Text(S.recomposeModeLabel(mode.id), style = MaterialTheme.typography.labelSmall)
                }
                recompositionLines(candidate.pipelineResult?.recomposition, S).forEach { line ->
                    Text(line, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Text(candidate.renderHashShort, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                // The three states are three different labels, and only the
                // first one is a button that does anything.
                when (candidate.saveState) {
                    RefinementSaveState.Unsaved ->
                        Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                            ChipButton(S.save, modifier = Modifier.testTag(REFINE_SAVE_TAG), enabled = enabled, onClick = onSave)
                            onDiscard?.let { discard -> ChipButton(S.toolChangeDiscard, enabled = enabled, onClick = discard) }
                        }
                    RefinementSaveState.Saving -> Text(S.saving, style = MaterialTheme.typography.labelSmall)
                    RefinementSaveState.Saved -> Text(S.saved, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

internal fun recompositionLines(info: RecompositionInfo?, strings: InkuStrings): List<String> = when {
    info == null -> emptyList()
    info.unchangedReason != null -> listOf(strings.recomposeReason(info.unchangedReason), strings.recomposeKeptRanges)
    else -> info.moves.map { move -> "${move.layer + 1}: ${move.from} → ${move.to}" }
}

@Composable
internal fun RefinementCandidateImage(renderHash: String, svg: String, modifier: Modifier = Modifier,
    rangeBounds: DdlRangeBounds? = null) {
    val source = remember(renderHash, svg.hashCode()) { Any() }
    val state by produceState<ArtworkDisplayState>(initialValue = ArtworkDisplayState(), source) {
        val request = Any()
        value = ArtworkDisplayState(source, request, loading = true)
        try {
            ArtworkBitmapCache.candidateFrames(svg).collect {
                value = ArtworkDisplayState(source, request, it, loading = it.coarse)
            }
        } catch (cancelled: kotlinx.coroutines.CancellationException) { throw cancelled }
        catch (failure: Exception) {
            android.util.Log.w("InkuDisplay", "Candidate display failed", failure)
            if (value.request === request) value = value.copy(failed = true)
        } finally {
            if (value.request === request) value = value.copy(loading = false)
        }
    }
    Surface(color = Color.White, shape = RoundedCornerShape(0.dp), modifier = modifier) {
        val current = state.takeIf { it.source === source }
        val bitmap = current?.frame?.bitmap?.asImageBitmap()
        Box(Modifier.fillMaxSize()) {
            Canvas(modifier = Modifier.fillMaxSize()) { drawRect(Color.White) }
            if (bitmap != null) {
                Image(bitmap = bitmap, contentDescription = null, modifier = Modifier.fillMaxSize(), contentScale = ContentScale.Fit)
                RangeFrameOverlay(rangeBounds, bitmap)
            }
            ArtworkDisplayStatus(ArtworkPreviewStatus(loading = current?.loading == true, wholeFailed = current?.failed == true),
                Modifier.align(Alignment.Center))
        }
    }
}

@OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)
@Composable
private fun LineageColumns(graph: LineageGraphResult, viewModel: InkuViewModel, overviewOpen: Boolean) {
    val isEn = LocalUiLanguage.current.isEnglish
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val strings = S
    var horizontal by rememberSaveable { mutableStateOf(false) }
    var collapsedNodeIds by remember(graph.focusNodeId) { mutableStateOf<Set<String>>(emptySet()) }
    var selectionMode by remember { mutableStateOf(false) }
    var selectedWorkIds by remember { mutableStateOf<Set<String>>(emptySet()) }
    var detailNode by remember { mutableStateOf<LineageGraphNode?>(null) }
    var colophonNodeId by remember { mutableStateOf<String?>(null) }
    var confirmTrashIds by remember { mutableStateOf<Set<String>?>(null) }
    var pendingPackIds by remember { mutableStateOf<Set<String>>(emptySet()) }
    var lineageActionMessage by remember { mutableStateOf<String?>(null) }

    val bulkPackSaver = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        val ids = pendingPackIds
        pendingPackIds = emptySet()
        if (uri != null && ids.isNotEmpty()) {
            scope.launch {
                lineageActionMessage = runCatching {
                    val bytes = viewModel.exportWorkPackMany(ids)
                    withContext(Dispatchers.IO) {
                        requireNotNull(context.contentResolver.openOutputStream(uri, "w")).use { it.write(bytes) }
                    }
                    selectionMode = false
                    selectedWorkIds = emptySet()
                    strings.exportDone("work pack", "")
                }.getOrElse { error -> messageFor(error, strings, strings.exportFailed("work pack")) }
            }
        }
    }

    val visibility = remember(graph, collapsedNodeIds) {
        app.inku.mobile.ui.lineage.computeVisibleLineageNodes(graph, collapsedNodeIds)
    }
    val visibleNodes = visibility.visibleNodes
    val visibleEdges = visibility.visibleEdges

    // Generation headings use distance from the topmost visible node, matching
    // the server panel's depthByNode and depth + 1 headings.
    val parentOf = remember(visibleEdges) { visibleEdges.associate { it.childNodeId to it.parentNodeId } }
    val depthOf = remember(visibleNodes, parentOf) {
        val shown = visibleNodes.map { it.id }.toSet()
        visibleNodes.associate { node ->
            var depth = 0
            var cursor = node.id
            val seen = mutableSetOf(cursor)
            while (true) {
                val parent = parentOf[cursor] ?: break
                if (parent !in shown || !seen.add(parent)) break
                depth += 1
                cursor = parent
            }
            node.id to depth
        }
    }
    val kindOf = remember(visibleEdges) { visibleEdges.associate { it.childNodeId to it.derivationKind } }

    val generations = remember(visibleNodes, depthOf) { visibleNodes.groupBy { depthOf[it.id] ?: 0 }.toSortedMap() }
    val starRoutes = remember(visibleNodes, parentOf) {
        buildSet {
            visibleNodes.filterIsInstance<LineageGraphNode.Work>().filter { it.history?.item?.starred == true }.forEach { node ->
                var cursor = node.id
                val seen = mutableSetOf<String>()
                while (seen.add(cursor)) {
                    val parent = parentOf[cursor] ?: break
                    add(cursor)
                    cursor = parent
                }
            }
        }
    }
    val childrenInGraph = remember(graph) { graph.edges.groupBy { it.parentNodeId }.mapValues { it.value.size } }

    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        // While the map is open its one way out is the × in the top-right
        // corner (and back); the header gives way to it on its right, as the
        // Web's header does (LineagePanel.svelte, Build 1592).
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs), verticalAlignment = Alignment.Top) {
            WrapRow(modifier = Modifier.weight(1f), horizontal = Dimens.spaceXs, vertical = Dimens.spaceXs) {
                ChipButton(S.lineageVertical, selected = !horizontal, icon = "btn-lineage-vertical", onClick = { horizontal = false })
                ChipButton(S.lineageHorizontal, selected = horizontal, icon = "btn-lineage-horizontal", onClick = { horizontal = true })
                if (!overviewOpen) {
                    ChipButton(
                        text = S.lineageOverview,
                        icon = "btn-lineage-map",
                        onClick = viewModel::openLineageOverview,
                    )
                }
                ChipButton(
                    text = S.lineageColophonButton,
                    icon = "btn-okugaki",
                    onClick = { colophonNodeId = graph.focusNodeId },
                )
                ChipButton(
                    text = if (selectionMode) S.selectionDone else S.librarySelect,
                    selected = selectionMode,
                    onClick = {
                        selectionMode = !selectionMode
                        if (!selectionMode) selectedWorkIds = emptySet()
                    },
                )
                if (collapsedNodeIds.isNotEmpty()) {
                    ChipButton(
                        text = S.expandAll,
                        onClick = { collapsedNodeIds = emptySet() },
                    )
                }
            }
            if (overviewOpen) LineageOverviewCloseButton(onClick = viewModel::closeLineageOverview)
        }
        lineageActionMessage?.let { msg ->
            Text(msg, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
        }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val viewportHeight = maxHeight
            val baseCardWidth = if (!horizontal && maxWidth >= Dimens.lineageTwoCardBreakpoint && generations.values.any { it.size > 1 }) {
                minOf(Dimens.lineageCardWidth, (maxWidth - Dimens.spaceM) / 2)
            } else minOf(Dimens.lineageCardWidth, maxWidth)
            val cardWidth = if (overviewOpen) baseCardWidth * 0.72f else baseCardWidth
            val graphWidth = if (horizontal) maxOf(maxWidth, (cardWidth + Dimens.lineageGenerationGap) * generations.size - Dimens.lineageGenerationGap) else maxWidth
            val nodeIds = visibleNodes.map { it.id }
            val bounds = remember(nodeIds, horizontal, overviewOpen) { mutableStateMapOf<String, Rect>() }
            val coordinates = remember(nodeIds, horizontal, overviewOpen) { mutableMapOf<String, LayoutCoordinates>() }
            var graphCoordinates by remember(horizontal, overviewOpen) { mutableStateOf<LayoutCoordinates?>(null) }
            val edgeColor = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = .72f)
            val deletedIds = visibleNodes.filter { it is LineageGraphNode.Tombstone }.map { it.id }.toSet()
            val verticalScroll = rememberScrollState()
            val horizontalScroll = rememberScrollState()
            val scrollModifier = Modifier.fillMaxSize().verticalScroll(verticalScroll).let {
                if (horizontal) it.horizontalScroll(horizontalScroll) else it
            }
            Box(scrollModifier) {
                Box(
                    Modifier.width(graphWidth).heightIn(min = viewportHeight)
                        .testTag(LINEAGE_GRAPH_TAG)
                        .onGloballyPositioned { canvas ->
                            graphCoordinates = canvas
                            coordinates.forEach { (id, card) ->
                                if (card.isAttached) bounds[id] = canvas.localBoundingBoxOf(card, clipBounds = false)
                            }
                        }
                        .drawBehind {
                            visibleEdges.forEach { edge ->
                                val parent = bounds[edge.parentNodeId] ?: return@forEach
                                val child = bounds[edge.childNodeId] ?: return@forEach
                                val from = if (horizontal) Offset(parent.right, parent.center.y) else Offset(parent.center.x, parent.bottom)
                                val to = if (horizontal) Offset(child.left, child.center.y) else Offset(child.center.x, child.top)
                                val path = Path().apply {
                                    moveTo(from.x, from.y)
                                    if (horizontal) {
                                        val mid = (from.x + to.x) / 2
                                        cubicTo(mid, from.y, mid, to.y, to.x, to.y)
                                    } else {
                                        val mid = (from.y + to.y) / 2
                                        cubicTo(from.x, mid, to.x, mid, to.x, to.y)
                                    }
                                }
                                val color = if (edge.childNodeId in starRoutes) LineageStarPath else edgeColor
                                val dashed = edge.parentNodeId in deletedIds || edge.childNodeId in deletedIds
                                drawPath(path, color, style = Stroke(width = Dimens.lineageArrowWidth.toPx(), pathEffect = if (dashed) PathEffect.dashPathEffect(floatArrayOf(Dimens.lineageArrowHead.toPx(), Dimens.spaceXs.toPx())) else null))
                                val head = Dimens.lineageArrowHead.toPx()
                                val arrow = Path().apply {
                                    moveTo(to.x, to.y)
                                    if (horizontal) {
                                        lineTo(to.x - head, to.y - head / 2)
                                        lineTo(to.x - head, to.y + head / 2)
                                    } else {
                                        lineTo(to.x - head / 2, to.y - head)
                                        lineTo(to.x + head / 2, to.y - head)
                                    }
                                    close()
                                }
                                drawPath(arrow, color)
                            }
                        },
                ) {
                    val cards: @Composable (List<LineageGraphNode>) -> Unit = { nodes ->
                        nodes.forEach { node ->
                            val workId = (node as? LineageGraphNode.Work)?.history?.item?.id
                            val isSelected = workId != null && workId in selectedWorkIds
                            val isCollapsed = node.id in collapsedNodeIds
                            val hasVisibleChildren = (childrenInGraph[node.id] ?: 0) > 0
                            val hiddenCount = visibility.hiddenDescendantCounts[node.id] ?: 0
                            LineageNodeCard(
                                node = node,
                                focused = node.id == graph.focusNodeId,
                                derivationKind = kindOf[node.id],
                                selectionMode = selectionMode,
                                selected = isSelected,
                                hasCollapsibleChildren = hasVisibleChildren,
                                collapsed = isCollapsed,
                                hiddenDescendantCount = hiddenCount,
                                onSelect = {
                                    if (selectionMode && workId != null) {
                                        selectedWorkIds = if (workId in selectedWorkIds) selectedWorkIds - workId else selectedWorkIds + workId
                                    } else {
                                        viewModel.selectLineageNode(node)
                                    }
                                },
                                onToggleCollapse = {
                                    collapsedNodeIds = if (isCollapsed) collapsedNodeIds - node.id else collapsedNodeIds + node.id
                                },
                                onOpenDetail = { detailNode = node },
                                onOpenColophon = { colophonNodeId = node.id },
                                onStartMultiSelect = {
                                    selectionMode = true
                                    if (workId != null) selectedWorkIds = selectedWorkIds + workId
                                },
                                onTrashWork = { item -> confirmTrashIds = setOf(item.id) },
                                onWorkActions = viewModel::openWorkActions,
                                onToggleStar = viewModel::toggleStar,
                                modifier = Modifier.width(cardWidth).onGloballyPositioned { card ->
                                    coordinates[node.id] = card
                                    graphCoordinates?.takeIf { it.isAttached }?.let { canvas ->
                                        bounds[node.id] = canvas.localBoundingBoxOf(card, clipBounds = false)
                                    }
                                },
                            )
                        }
                    }
                    if (horizontal) {
                        Row(horizontalArrangement = Arrangement.spacedBy(Dimens.lineageGenerationGap)) {
                            generations.forEach { (depth, nodes) ->
                                Column(Modifier.width(cardWidth), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                                    Text(S.generationOf(depth + 1), Modifier.fillMaxWidth(), style = MaterialTheme.typography.labelSmall, textAlign = TextAlign.Center)
                                    cards(nodes)
                                }
                            }
                        }
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(Dimens.lineageGenerationGap)) {
                            generations.forEach { (depth, nodes) ->
                                Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                                    Text(S.generationOf(depth + 1), Modifier.fillMaxWidth(), style = MaterialTheme.typography.labelSmall, textAlign = TextAlign.Center)
                                    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM, Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) { cards(nodes) }
                                }
                            }
                        }
                    }
                }
            }
        }
        if (selectionMode) {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(Dimens.radiusCard),
                color = MaterialTheme.colorScheme.surfaceVariant,
                border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        S.librarySelectedCount(selectedWorkIds.size),
                        style = MaterialTheme.typography.labelMedium,
                    )
                    Spacer(Modifier.weight(1f))
                    TextButton(
                        enabled = selectedWorkIds.isNotEmpty(),
                        onClick = {
                            pendingPackIds = selectedWorkIds
                            bulkPackSaver.launch("inku-lineage-${selectedWorkIds.size}.inkupack")
                        },
                    ) { Text(S.workPackExportShort) }
                    TextButton(
                        enabled = selectedWorkIds.isNotEmpty(),
                        onClick = { confirmTrashIds = selectedWorkIds },
                    ) { Text(S.moveToTrash, color = MaterialTheme.colorScheme.error) }
                }
            }
        }
    }

    detailNode?.let { node ->
        app.inku.mobile.ui.lineage.LineageDetailSheet(
            node = node,
            graph = graph,
            onSelectNode = { viewModel.selectLineageNode(it) },
            onOpenColophon = { colophonNodeId = it },
            onOpenWorkActions = viewModel::openWorkActions,
            onDismiss = { detailNode = null },
        )
    }
    colophonNodeId?.let { nodeId ->
        app.inku.mobile.ui.lineage.LineageColophonDialog(
            graph = graph,
            focusNodeId = nodeId,
            onDismiss = { colophonNodeId = null },
        )
    }
    confirmTrashIds?.let { ids ->
        ConfirmDialog(
            message = S.confirmTrash(ids.size),
            onConfirm = {
                confirmTrashIds = null
                viewModel.trashHistoryItems(ids)
                selectionMode = false
                selectedWorkIds = emptySet()
            },
            onDismiss = { confirmTrashIds = null },
        )
    }
}

/**
 * The round × in the lineage map's top-right corner, Web's `.overview-close-btn`
 * (Build 1592): a 34dp circle in the theme's surface with a hairline, and two
 * 2dp lines drawn rather than a typed ×. The touch target is the 48dp minimum.
 * A long press shows its name in the app's plain tooltip ([LineageEntryTooltip]).
 */
@Composable
private fun LineageOverviewCloseButton(onClick: () -> Unit) {
    val label = S.lineageOverviewClose
    val lineColor = MaterialTheme.colorScheme.onSurface
    LineageEntryTooltip(label) {
        Box(
            modifier = Modifier
                .minimumInteractiveComponentSize()
                .size(Dimens.lineageOverviewCloseSize)
                .clip(CircleShape)
                .background(MaterialTheme.colorScheme.surface, CircleShape)
                .border(Dimens.hairline, MaterialTheme.colorScheme.outline, CircleShape)
                .clickable(role = Role.Button, onClick = onClick)
                .semantics { contentDescription = label },
            contentAlignment = Alignment.Center,
        ) {
            // Web's 16px btn-close icon in the 34px round button (LineagePanel.svelte);
            // the button carries the name.
            InkuIcon("btn-close", tint = lineColor)
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun LineageNodeCard(
    node: LineageGraphNode,
    focused: Boolean,
    derivationKind: String?,
    selectionMode: Boolean,
    selected: Boolean,
    hasCollapsibleChildren: Boolean,
    collapsed: Boolean,
    hiddenDescendantCount: Int,
    onSelect: () -> Unit,
    onToggleCollapse: () -> Unit,
    onOpenDetail: () -> Unit,
    onOpenColophon: () -> Unit,
    onStartMultiSelect: () -> Unit,
    onTrashWork: (HistoryItemEntity) -> Unit,
    onWorkActions: (HistoryItemEntity) -> Unit,
    onToggleStar: (HistoryItemEntity) -> Unit,
    modifier: Modifier = Modifier,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val history = (node as? LineageGraphNode.Work)?.history
    val item = history?.item
    val trashed = item?.trashed == true
    val actionLabel = S.reviseWork
    var longPressMenuOpen by remember { mutableStateOf(false) }

    Box(modifier = modifier) {
        Card(
            modifier = Modifier
                .fillMaxWidth()
                .testTag(LINEAGE_NODE_TAG)
                .graphicsLayer { alpha = if (trashed || item == null) .65f else 1f }
                .border(
                    Dimens.hairline,
                    when {
                        selected -> MaterialTheme.colorScheme.secondary
                        focused -> MaterialTheme.colorScheme.primary
                        else -> MaterialTheme.colorScheme.outline
                    },
                    RoundedCornerShape(Dimens.radiusCard),
                ),
            shape = RoundedCornerShape(Dimens.radiusCard),
            colors = CardDefaults.cardColors(
                containerColor = when {
                    selected -> MaterialTheme.colorScheme.secondaryContainer.copy(alpha = .35f)
                    focused -> MaterialTheme.colorScheme.primary.copy(alpha = .06f)
                    else -> MaterialTheme.colorScheme.surface
                },
            ),
        ) {
            Column(Modifier.fillMaxWidth().padding(Dimens.spaceM), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    if (selectionMode && item != null) {
                        Text(
                            if (selected) "☑ " else "☐ ",
                            style = MaterialTheme.typography.labelMedium,
                            color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else if (item != null) {
                        HistoryBadge(
                            text = S.libraryStarred,
                            icon = if (item.starred) "btn-star-filled" else "btn-star",
                            selected = item.starred,
                            onClick = { onToggleStar(item) },
                            modifier = Modifier.testTag(LINEAGE_STAR_TAG).semantics { this.selected = item.starred },
                        )
                    }
                    if (focused) {
                        Text(S.lineageDisplayed, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
                    }
                    Spacer(Modifier.weight(1f))
                    if (item != null && !trashed && !selectionMode) {
                        TextButton(
                            onClick = { onWorkActions(item) },
                            modifier = Modifier.size(Dimens.touchTarget).testTag(LINEAGE_MENU_TAG).semantics { contentDescription = actionLabel },
                        ) { InkuIcon("btn-more") }
                    }
                }
                Column(
                    Modifier
                        .fillMaxWidth()
                        .combinedClickable(
                            enabled = item != null,
                            onClick = onSelect,
                            onLongClick = { longPressMenuOpen = true },
                        ),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                ) {
                    IconBeside(derivationKindIcon(derivationKind)) {
                        Text(derivationKindLabel(derivationKind), style = MaterialTheme.typography.labelSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    item?.stage1Model?.takeIf { it.isNotBlank() }?.let { model ->
                        Text(model.substringAfter(':'), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    if (item != null) {
                        ArtworkThumbnail(item.id, item.renderHash, item.thumbnailPath, Modifier.fillMaxWidth().height(Dimens.lineageThumbSize))
                    } else {
                        Box(Modifier.fillMaxWidth().height(Dimens.lineageThumbSize).background(LocalInkuColors.current.lineagePlaceholderSurface), contentAlignment = Alignment.Center) {
                            Text(S.lineageDeleted, style = MaterialTheme.typography.labelSmall)
                        }
                    }
                    Text(item?.sourceText?.takeIf { it.isNotBlank() } ?: item?.originalInput?.takeIf { it.isNotBlank() }
                        ?: (if (item != null) S.lineageNoDescription else S.lineageDeleted), style = MaterialTheme.typography.bodySmall, minLines = 2, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
                if (trashed) Text(S.trashedBadge, Modifier.testTag(LINEAGE_TRASHED_TAG), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.error)
                if (hasCollapsibleChildren) {
                    TextButton(onClick = onToggleCollapse) {
                        Text(
                            if (collapsed) {
                                S.lineageExpandChildren(hiddenDescendantCount)
                            } else {
                                S.lineageCollapseChildren(node.childCount)
                            },
                            style = MaterialTheme.typography.labelSmall,
                        )
                    }
                } else if (node.childCount > 0) {
                    Text(S.lineageChildren(node.childCount), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
        DropdownMenu(expanded = longPressMenuOpen, onDismissRequest = { longPressMenuOpen = false }) {
            DropdownMenuItem(
                text = { Text(S.lineageDetails) },
                leadingIcon = { InkuIcon("btn-card-detail") },
                onClick = { longPressMenuOpen = false; onOpenDetail() },
            )
            DropdownMenuItem(
                text = { Text(S.lineageReadColophon) },
                leadingIcon = { InkuIcon("btn-okugaki") },
                onClick = { longPressMenuOpen = false; onOpenColophon() },
            )
            if (item != null && !trashed) {
                DropdownMenuItem(
                    text = { Text(S.reviseWork) },
                    leadingIcon = { InkuIcon("btn-refine") },
                    onClick = { longPressMenuOpen = false; onWorkActions(item) },
                )
            }
            if (item != null) {
                DropdownMenuItem(
                    text = { Text(S.startMultiSelect) },
                    leadingIcon = { InkuIconSlot(null) },
                    onClick = { longPressMenuOpen = false; onStartMultiSelect() },
                )
            }
            if (item != null && !trashed) {
                DropdownMenuItem(
                    text = { Text(S.moveToTrash, color = MaterialTheme.colorScheme.error) },
                    leadingIcon = { InkuIconSlot(null) },
                    onClick = { longPressMenuOpen = false; onTrashWork(item) },
                )
            }
        }
    }
}

@Composable
private fun SettingsPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    var developerTaps by remember { mutableIntStateOf(0) }
    var developerRevealed by remember { mutableStateOf(false) }
    var developerNotice by remember { mutableStateOf<String?>(null) }
    val strings = S
    LaunchedEffect(developerNotice) {
        if (developerNotice != null) {
            delay(3_000)
            developerNotice = null
        }
    }
    Column(modifier = modifier.fillMaxSize().statusBarsPadding()) {
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when (state.settingsPane) {
                SettingsPane.Home -> SettingsHomePanel(state, viewModel, Modifier.fillMaxSize(),
                    developerRevealed = developerRevealed, developerNotice = developerNotice,
                    onBuildTap = {
                        developerTaps++
                        if (developerTaps >= 7) {
                            developerTaps = 0
                            developerRevealed = true
                            developerNotice = strings.developerModeRevealed
                        }
                    },
                    onDeveloperModeChange = { enabled ->
                        developerRevealed = true
                        viewModel.setDeveloperMode(enabled)
                        developerNotice = if (enabled) strings.developerModeOn else strings.developerModeOff
                    })
                SettingsPane.DrawDefaults -> DrawDefaultsSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.Examples -> Column(Modifier.fillMaxSize()) {
                    SettingsHeader(state.settingsPane, viewModel)
                    app.inku.mobile.ui.phone.PhoneExamplesPage(viewModel.phone, state.uiLanguage, Modifier.weight(1f))
                }
                SettingsPane.DrawingLog -> DrawingLogSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.Models -> ModelSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.ChatGpt -> ChatGptSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.Demo -> DemoSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.Image -> ImageSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.Export -> ExportSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.Limits -> LimitsSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.Plugins -> PluginSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.Saijiki -> app.inku.mobile.ui.settings.SaijikiAndUnreadPanel(
                    viewModel = viewModel,
                    header = { SettingsHeader(state.settingsPane, viewModel) },
                    modifier = Modifier.fillMaxSize(),
                )
                SettingsPane.DataManagement -> app.inku.mobile.ui.settings.DataManagementPanel(
                    state = state,
                    viewModel = viewModel,
                    header = { SettingsHeader(state.settingsPane, viewModel) },
                    modifier = Modifier.fillMaxSize(),
                )
                SettingsPane.Misc -> MiscSettingsPanel(state, viewModel, Modifier.fillMaxSize())
                SettingsPane.Version -> VersionInfoPanel(viewModel, Modifier.fillMaxSize())
            }
        }
        if (state.quickDrawCompletionId != null) {
            DrawingCompletionBar(onOpen = viewModel::openCompletedQuickDrawWork)
        }
        if (state.isRunning) {
            Surface(
                modifier = Modifier.fillMaxWidth().navigationBarsPadding(),
                color = MaterialTheme.colorScheme.surface,
                border = BorderStroke(Dimens.hairline, LocalInkuColors.current.bottomNavDivider),
            ) {
                CompactRunStatusBar(
                    state = state,
                    onOpen = {
                        if (state.quickDrawActive) viewModel.showQuickDrawWait() else viewModel.openStudio()
                    },
                    onStop = viewModel::stopDrawing,
                )
            }
        }
    }
}

@Composable
private fun SettingsHomePanel(
    state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier,
    developerRevealed: Boolean, developerNotice: String?, onBuildTap: () -> Unit,
    onDeveloperModeChange: (Boolean) -> Unit,
) {
    val isEn = state.uiLanguage.isEnglish
    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = Dimens.spaceXs),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            TextButton(onClick = viewModel::closeSettings) { Text(S.back) }
            Text(S.settings, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Medium)
        }

        // Top quick switches: Theme / Language / UI Mode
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
                CompactLabel(S.settingsQuickSwitches)
                WrapRow(horizontal = Dimens.spaceXs, vertical = Dimens.spaceXs) {
                    ChipButton(S.settingsThemeSystem, selected = state.uiTheme == ThemePreference.System, onClick = { viewModel.setUiTheme(ThemePreference.System) })
                    ChipButton(S.settingsThemeLight, selected = state.uiTheme == ThemePreference.Light, icon = "rail-theme-light", onClick = { viewModel.setUiTheme(ThemePreference.Light) })
                    ChipButton(S.settingsThemeDark, selected = state.uiTheme == ThemePreference.Dark, icon = "rail-theme-dark", onClick = { viewModel.setUiTheme(ThemePreference.Dark) })
                }
                WrapRow(horizontal = Dimens.spaceXs, vertical = Dimens.spaceXs) {
                    UiLanguage.entries.forEach { language ->
                        ChipButton(language.label, selected = state.uiLanguage == language, onClick = { viewModel.setUiLanguage(language) })
                    }
                    ChipButton(S.uiModeFull, selected = state.uiMode == "full", icon = "rail-ui-mode-full", onClick = { viewModel.setUiMode("full") })
                    ChipButton(S.uiModeSimple, selected = state.uiMode == "simple", icon = "rail-ui-mode-simple", onClick = { viewModel.setUiMode("simple") })
                    ChipButton(S.uiModeCustom, selected = state.uiMode == "custom", icon = "rail-ui-mode-custom", onClick = { viewModel.setUiMode("custom") })
                }
            }
        }

        // Category: Display & Controls
        CompactLabel(S.settingsDisplayAndControls)
        SettingsListItem(pane = SettingsPane.Misc, title = S.settingsDisplayAndControls, sub = S.miscSubtitle, onClick = { viewModel.setSettingsPane(SettingsPane.Misc) })

        // Category: Studio & Drawing
        CompactLabel(S.settingsStudioAndDrawing)
        SettingsListItem(
            pane = SettingsPane.DrawDefaults,
            title = S.drawDefaultsTitle,
            sub = S.drawDefaultsSubtitle,
            onClick = { viewModel.setSettingsPane(SettingsPane.DrawDefaults) },
        )
        SettingsListItem(pane = SettingsPane.Demo, title = S.demo, sub = S.demoRunAndSeed, onClick = { viewModel.setSettingsPane(SettingsPane.Demo) })

        // A group of its own with no heading, right after the making group (Swift SettingsView.swift:270, Web SettingsModal.svelte:310-312).
        SettingsListItem(pane = SettingsPane.Image, title = S.imageTab, sub = S.settingsImageHint, onClick = { viewModel.setSettingsPane(SettingsPane.Image) })

        // Category: Connections & Models
        CompactLabel(S.settingsConnectionsAndModels)
        SettingsListItem(pane = SettingsPane.Models, title = S.modelSettings, sub = "OpenAI / Claude / Gemini / NVIDIA", onClick = { viewModel.setSettingsPane(SettingsPane.Models) })
        SettingsListItem(pane = SettingsPane.ChatGpt, title = S.chatGptPlan, sub = S.chatGptConnectionSubtitle, onClick = { viewModel.setSettingsPane(SettingsPane.ChatGpt) })

        // Category: Export & Limits
        CompactLabel(S.settingsExportAndLimits)
        SettingsListItem(pane = SettingsPane.Export, title = S.export, sub = "PNG 1080 / 2160", onClick = { viewModel.setSettingsPane(SettingsPane.Export) })
        SettingsListItem(pane = SettingsPane.Limits, title = S.settingsLimitsTitle, sub = S.settingsLimitsSubtitle, onClick = { viewModel.setSettingsPane(SettingsPane.Limits) })

        // Category: Vocabulary & Device Data. The plugin page is Swift's and the
        // Web's "Extensions and details" group, where the unread words (here in
        // the Saijiki page) sit beside it.
        CompactLabel(S.settingsVocabularyAndData)
        SettingsListItem(pane = SettingsPane.Plugins, title = S.settingsPluginsTitle, sub = S.settingsPluginsDescription,
            onClick = { viewModel.setSettingsPane(SettingsPane.Plugins) })
        SettingsListItem(
            pane = SettingsPane.Saijiki,
            title = S.saijikiPaneTitle,
            sub = S.saijikiPaneSubtitle,
            onClick = { viewModel.setSettingsPane(SettingsPane.Saijiki) },
        )
        SettingsListItem(
            pane = SettingsPane.DataManagement,
            title = S.dataPaneTitle,
            sub = S.dataPaneSubtitle,
            onClick = { viewModel.setSettingsPane(SettingsPane.DataManagement) },
        )

        // Category: About & Logs
        CompactLabel(S.settingsAboutAndLogs)
        SettingsListItem(
            pane = SettingsPane.Version,
            title = S.aboutInku,
            sub = "Android ${BuildConfig.VERSION_NAME} · build ${BuildConfig.BUILD_NUMBER}",
            onClick = { viewModel.setSettingsPane(SettingsPane.Version) },
        )
        SettingsListItem(
            pane = SettingsPane.DrawingLog,
            title = S.drawingLogTitle,
            sub = S.drawingLogSubtitle,
            onClick = { viewModel.setSettingsPane(SettingsPane.DrawingLog) },
        )

        if (developerRevealed || state.developerMode) {
            SettingCheckRow(checked = state.developerMode, text = S.developerMode, onCheckedChange = onDeveloperModeChange)
        }
        developerNotice?.let { Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        Text(
            "Android ${BuildConfig.VERSION_NAME} · build ${BuildConfig.BUILD_NUMBER}",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.fillMaxWidth().clickable(onClick = onBuildTap).testTag("developer-build").padding(vertical = Dimens.spaceM),
            textAlign = TextAlign.Center,
        )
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
private fun DemoSettingsPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.verticalScroll(rememberScrollState()).padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
    ) {
        SettingsHeader(state.settingsPane, viewModel)
        // The demo was the fifth bottom tab until 2026-08-08. M3 keeps that bar
        // for the places one returns to, and the demo is started now and then,
        // so the running of it sits here with the settings it runs under.
        DemoPanel(state, viewModel)
        SettingsCard(S.seedPhrase, S.demoPromptWriting, S.saved) {
            ImeAwareOutlinedTextField(
                value = state.demoSeed,
                onValueChange = viewModel::setDemoSeed,
                modifier = Modifier.fillMaxWidth(),
                minLines = 5,
                maxLines = 8,
            )
            SecondarySmallButton(text = S.restoreDefaults, onClick = viewModel::resetDemoSeed)
        }
        SettingsCard(S.demoInterval, S.demoView, S.seconds(state.demoIntervalSeconds)) {
            Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), verticalAlignment = Alignment.CenterVertically) {
                SecondarySmallButton(
                    text = "−",
                    onClick = { viewModel.setDemoIntervalSeconds(state.demoIntervalSeconds - 5) },
                    enabled = state.demoIntervalSeconds > 1,
                )
                Text(S.seconds(state.demoIntervalSeconds), style = MaterialTheme.typography.labelMedium)
                SecondarySmallButton(
                    text = "+",
                    onClick = { viewModel.setDemoIntervalSeconds(state.demoIntervalSeconds + 5) },
                    enabled = state.demoIntervalSeconds < 999,
                )
            }
        }
    }
}

@Composable
private fun ExportSettingsPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.verticalScroll(rememberScrollState()).padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
    ) {
        SettingsHeader(state.settingsPane, viewModel)
        SettingsCard("PNG / SVG", S.exportSubtitle, S.saved) {
            SettingCheckRow(
                checked = state.pngAlphaWhite,
                text = S.pngAlphaWhite,
                onCheckedChange = viewModel::setPngAlphaWhite,
            )
            Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                state.exportTemplates.forEach { template ->
                    ExportTemplateRow(template, viewModel)
                }
                SecondarySmallButton(text = S.templateAdd, onClick = viewModel::addExportTemplate)
            }
        }
        WatermarkSettingsCard(state, viewModel)
        SettingsCard(
            title = S.clipboardImageSize,
            sub = S.clipboardImageSizeSubtitle,
            status = "${state.clipboardImageHeight}px",
            titleIcon = "set-clipboard",
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                ChipButton(
                    text = "1080px",
                    selected = state.clipboardImageHeight == 1080,
                    onClick = { viewModel.setClipboardImageHeight(1080) },
                )
                ChipButton(
                    text = "2160px",
                    selected = state.clipboardImageHeight == 2160,
                    onClick = { viewModel.setClipboardImageHeight(2160) },
                )
            }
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

/**
 * The image settings page (Swift SettingsView.swift:389-397, Web ImageSettings.svelte):
 * what a chosen picture writes into the image tab's source note. A picture
 * already chosen keeps its note when these change.
 */
@Composable
private fun ImageSettingsPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    val options = state.imageProvenanceOptions
    Column(modifier = modifier.verticalScroll(rememberScrollState()).padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL)) {
        SettingsHeader(state.settingsPane, viewModel)
        SettingsCard(S.imageProvenanceLabel, S.settingsImageProvenanceDescription, "") {
            SettingCheckRow(
                checked = options.includeFileName,
                text = S.settingsImageProvenanceFileName,
                onCheckedChange = { viewModel.setImageProvenanceOptions(options.copy(includeFileName = it)) },
            )
            SettingCheckRow(
                checked = options.includeExif,
                text = S.settingsImageProvenanceExif,
                onCheckedChange = { viewModel.setImageProvenanceOptions(options.copy(includeExif = it)) },
            )
            Text(S.settingsImageProvenanceExifNote, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun LimitsSettingsPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    var value by remember(state.maxSvgMiB) { mutableStateOf(state.maxSvgMiB.toString()) }
    val valid = app.inku.mobile.render.SvgOutputLimit.parseMiB(value) != null
    Column(modifier = modifier.verticalScroll(rememberScrollState()).padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL)) {
        SettingsHeader(state.settingsPane, viewModel)
        SettingsCard(S.svgOutputLimitTitle, S.svgOutputLimitDescription, "${state.maxSvgMiB} MiB") {
            ImeAwareOutlinedTextField(value, { value = it }, label = S.svgOutputLimitTitle,
                modifier = Modifier.fillMaxWidth(), singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, autoCorrectEnabled = false))
            if (!valid) Text(S.svgOutputLimitInvalid, color = MaterialTheme.colorScheme.error)
            WrapRow {
                // Swift OperationalLimitsView.swift:65-66 and Web RenderLimitsSettings.svelte:86-90: only the
                // field goes back to the default; nothing is checked or saved until Save is pressed.
                InkuTooltip(S.tooltipRenderLimitsReset) {
                    SecondarySmallButton(text = S.settingsRenderLimitsReset, icon = "btn-discard",
                        onClick = { value = svgLimitDraftAfterRestore() })
                }
                SecondarySmallButton(text = S.save, icon = "btn-save", enabled = valid && value.trim() != state.maxSvgMiB.toString(),
                    onClick = { viewModel.setMaxSvgMiB(value) })
            }
        }
    }
}

/**
 * What the SVG limit's field holds after "Restore defaults": the core's
 * `pipeline_defaults` `svg.default_mib`, the value Swift's
 * `SVGGenerationLimit.recommendedMiB` reads.
 */
internal fun svgLimitDraftAfterRestore(): String = app.inku.mobile.render.SvgOutputLimit.DEFAULT_MIB.toString()

/** The files the plugin page offers to check (Swift `[.json, .zip]`); some providers call a `.json` octet-stream or text. */
private val PLUGIN_PACKAGE_TYPES = arrayOf("application/json", "application/zip", "application/x-zip-compressed", "application/octet-stream", "text/plain")

/**
 * The vocabulary plugin page (plan 2d-3; Swift PluginSettingsView.swift,
 * Web PluginAdministrationSettings.svelte): add a package after core checks
 * it and draws its examples, and switch, delete and list the packages. The
 * bundled package's card from the display page lives here now. Nothing can
 * be pressed while a drawing or another plugin operation runs.
 */
@Composable
private fun PluginSettingsPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    val controller = viewModel.pluginSettings
    val plugins by controller.state.collectAsState()
    val english = LocalUiLanguage.current.isEnglish
    LaunchedEffect(Unit) { controller.load() }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) controller.choose(uri) }
    val choose = { picker.launch(PLUGIN_PACKAGE_TYPES) }
    val locked = plugins.busy || state.isRunning
    var confirmingDelete by remember { mutableStateOf<String?>(null) }
    Column(modifier = modifier.verticalScroll(rememberScrollState()).padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL)) {
        SettingsHeader(state.settingsPane, viewModel)
        SettingsCard(S.settingsPluginsSection, S.settingsPluginsAddDescription, "") {
            SecondarySmallButton(text = S.settingsPluginsAdd, onClick = choose, enabled = !locked)
            plugins.check?.let { check ->
                PluginCheckBox(check, plugins.fileName, english, locked,
                    onInstall = controller::install, onChooseAgain = choose, onCancel = controller::clearCheck)
            }
        }
        plugins.packages.forEach { pkg ->
            PluginPackageCard(pkg, english, locked, confirming = confirmingDelete == pkg.id,
                onEnabled = { controller.setEnabled(pkg.id, it) },
                onDelete = { confirmingDelete = pkg.id },
                onConfirmDelete = { confirmingDelete = null; controller.delete(pkg.id) },
                onCancelDelete = { confirmingDelete = null })
        }
        if (plugins.packages.isEmpty() && !plugins.busy) {
            Text(S.settingsPluginsEmpty, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        if (plugins.busy) CircularProgressIndicator(modifier = Modifier.size(Dimens.spaceXl))
        plugins.status?.let { status ->
            Text(pluginStatusText(status, S), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        plugins.errorCode?.let { code ->
            Text(app.inku.mobile.ui.settings.PluginPackageProblems.failure(code, english),
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
        }
        SecondarySmallButton(text = S.settingsPluginsReload, icon = "btn-refresh", onClick = controller::load, enabled = !locked)
    }
}

/** Swift PluginSettingsModel.swift:72, 84, 103. */
internal fun pluginStatusText(status: app.inku.mobile.ui.settings.PluginSettingsStatus, strings: app.inku.mobile.ui.i18n.InkuStrings): String = when (status) {
    is app.inku.mobile.ui.settings.PluginSettingsStatus.Installed -> strings.settingsPluginInstalled(status.id)
    is app.inku.mobile.ui.settings.PluginSettingsStatus.Deleted -> strings.settingsPluginDeleted(status.id)
    is app.inku.mobile.ui.settings.PluginSettingsStatus.Switched -> if (status.enabled) strings.settingsPluginSwitchedOn else strings.settingsPluginSwitchedOff
}

/** One package row (Swift PluginSettingsView.swift:23-92). */
@Composable
private fun PluginPackageCard(
    pkg: app.inku.mobile.data.PluginPackageInfo,
    english: Boolean,
    locked: Boolean,
    confirming: Boolean,
    onEnabled: (Boolean) -> Unit,
    onDelete: () -> Unit,
    onConfirmDelete: () -> Unit,
    onCancelDelete: () -> Unit,
) {
    val readable = pkg.rejectedProblems.isEmpty()
    val drawn = pkg.versions.isNotEmpty()
    var wordsOpen by remember(pkg.id) { mutableStateOf(false) }
    Card(
        shape = RoundedCornerShape(Dimens.radiusCard),
        colors = CardDefaults.cardColors(containerColor = LocalInkuColors.current.settingsCardSurface),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.border(Dimens.hairline, LocalInkuColors.current.cardHairline, RoundedCornerShape(Dimens.radiusCard))
                .padding(Dimens.spaceL),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            WrapRow(horizontal = Dimens.spaceXs, vertical = Dimens.spaceXs) {
                Text(pkg.id, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                pkg.versions.forEach { version ->
                    Surface(shape = RoundedCornerShape(50), color = MaterialTheme.colorScheme.surface,
                        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline)) {
                        Text("v$version", style = MaterialTheme.typography.labelSmall,
                            modifier = Modifier.padding(horizontal = Dimens.spaceXs))
                    }
                }
                if (readable) {
                    Text(if (drawn) S.settingsPluginDrawn else S.settingsPluginNotDrawn,
                        style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            if (readable) {
                // A package none of whose words is drawn cannot be switched (Swift :44).
                SettingCheckRow(checked = pkg.enabled, text = if (pkg.enabled) S.settingsPluginEnabled else S.settingsPluginDisabled,
                    enabled = drawn && !locked, onCheckedChange = onEnabled)
            } else {
                Text(S.settingsPluginUnreadable, color = MaterialTheme.colorScheme.error)
                pkg.rejectedProblems.forEach { problem ->
                    Text(app.inku.mobile.ui.settings.PluginPackageProblems.text(problem, english),
                        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                }
            }
            if (pkg.installed) {
                if (confirming) {
                    Text(S.settingsPluginDeleteHint, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    WrapRow {
                        TextButton(onClick = onConfirmDelete, enabled = !locked) {
                            Text(S.settingsPluginDeleteConfirm, color = MaterialTheme.colorScheme.error)
                        }
                        TextButton(onClick = onCancelDelete) { Text(S.cancel) }
                    }
                } else {
                    TextButton(onClick = onDelete, enabled = !locked) {
                        Text(S.settingsPluginDelete, color = if (locked) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error)
                    }
                }
            }
            pkg.sourceFiles.forEach { source ->
                Text(source, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Text(
                when {
                    !drawn -> S.settingsPluginNotDrawnHint
                    pkg.installed -> S.settingsPluginPackageHint
                    else -> S.settingsPluginDrawnHint
                },
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            TextButton(onClick = { wordsOpen = !wordsOpen }) {
                Text((if (wordsOpen) "▾ " else "▸ ") + S.settingsPluginWords(pkg.words.size))
            }
            if (wordsOpen) pkg.words.forEach { word -> PluginWordRow(word, english) }
        }
    }
}

/** One word of a package's list (Swift PluginSettingsView.swift:70-88). */
@Composable
private fun PluginWordRow(word: app.inku.mobile.data.PluginPackageWordInfo, english: Boolean) {
    Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), verticalAlignment = Alignment.Top) {
        PluginPicture(word.previewPng, word.previewFile)
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
            Text("｛${word.japanese.first()}｝ / {${word.english.first()}}", style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.SemiBold)
            val names = word.japanese.drop(1) + word.english.drop(1)
            if (names.isNotEmpty()) Text(names.joinToString(" / "), style = MaterialTheme.typography.bodySmall)
            Text(pluginKindLabel(word.kind, S), style = MaterialTheme.typography.bodySmall)
            if (word.kind == "object") {
                val shape = listOfNotNull(word.aspect, word.counter)
                if (shape.isNotEmpty()) Text(shape.joinToString(" / "), style = MaterialTheme.typography.bodySmall)
            }
            val note = if (english) word.englishNote else word.note
            if (note.isNotEmpty()) Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

/** A word's picture, read off the main thread, in Swift's 96 x 44 frame. */
@Composable
private fun PluginPicture(png: ByteArray?, file: java.io.File?) {
    val image by produceState<ImageBitmap?>(null, png, file) {
        value = withContext(Dispatchers.IO) {
            runCatching {
                val bytes = png ?: file?.readBytes()
                bytes?.let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() }
            }.getOrNull()
        }
    }
    Box(
        modifier = Modifier.size(width = Dimens.pluginPictureWidth, height = Dimens.pluginPictureHeight)
            .border(Dimens.hairline, LocalInkuColors.current.cardHairline, RoundedCornerShape(Dimens.pluginPictureCorner)),
        contentAlignment = Alignment.Center,
    ) {
        image?.let { Image(it, contentDescription = null, modifier = Modifier.fillMaxSize()) }
    }
}

/** The report on a chosen file (Swift PluginSettingsView.swift:113-165). */
@Composable
private fun PluginCheckBox(
    check: app.inku.mobile.data.PluginPackageCheck,
    fileName: String,
    english: Boolean,
    locked: Boolean,
    onInstall: () -> Unit,
    onChooseAgain: () -> Unit,
    onCancel: () -> Unit,
) {
    Surface(shape = RoundedCornerShape(Dimens.radiusCard), color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline), modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(Dimens.spaceM), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
            Text(check.id ?: fileName, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
            if (check.exists) {
                Text(S.settingsPluginReplaceHint, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Text(if (check.ok) S.settingsPluginCheckPassed else S.settingsPluginCheckFailed,
                color = if (check.ok) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error)
            check.problems.forEach { problem ->
                Text(app.inku.mobile.ui.settings.PluginPackageProblems.text(problem, english),
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
            }
            check.words.forEachIndexed { index, word ->
                val picture = remember(check, index) { check.preview(index) }
                Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), verticalAlignment = Alignment.Top) {
                    if (picture != null) PluginPicture(picture, null)
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                        val names = word.optJSONObject("names")
                        fun list(language: String) = names?.optJSONArray(language)?.let { a -> (0 until a.length()).mapNotNull { a.opt(it) as? String } }.orEmpty()
                        val ja = list("ja"); val en = list("en")
                        Text("｛${ja.firstOrNull().orEmpty()}｝ / {${en.firstOrNull().orEmpty()}}", style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.SemiBold)
                        val aliases = ja.drop(1) + en.drop(1)
                        if (aliases.isNotEmpty()) Text(aliases.joinToString(", "), style = MaterialTheme.typography.bodySmall)
                        Text(pluginKindLabel(word.optString("kind"), S), style = MaterialTheme.typography.bodySmall)
                        val note = word.opt(if (english) "note_en" else "note_ja") as? String ?: ""
                        if (note.isNotEmpty()) Text(note, style = MaterialTheme.typography.bodySmall)
                        Text(word.opt(if (english) "example_en" else "example_ja") as? String ?: "", style = MaterialTheme.typography.bodySmall)
                        if (picture != null) {
                            Text(if (word.optString("preview_source") == "file") S.settingsPluginPictureFromFile else S.settingsPluginPictureDrawn,
                                style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        val problems = word.optJSONArray("problems")
                        if (problems != null) for (i in 0 until problems.length()) {
                            problems.optJSONObject(i)?.let { problem ->
                                Text(app.inku.mobile.ui.settings.PluginPackageProblems.text(problem, english),
                                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                            }
                        }
                    }
                }
            }
            WrapRow {
                if (check.ok) {
                    PrimarySmallButton(text = if (check.exists) S.settingsPluginReplace else S.settingsPluginInstall,
                        onClick = onInstall, enabled = !locked)
                }
                SecondarySmallButton(text = S.settingsPluginChooseAgain, onClick = onChooseAgain, enabled = !locked)
                SecondarySmallButton(text = S.cancel, onClick = onCancel, enabled = !locked)
            }
        }
    }
}

@Composable
private fun MiscSettingsPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.verticalScroll(rememberScrollState()).padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
    ) {
        SettingsHeader(state.settingsPane, viewModel)
        val themeLabel = when (state.uiTheme) {
            ThemePreference.System -> S.settingsThemeSystem
            ThemePreference.Light -> S.settingsThemeLight
            ThemePreference.Dark -> S.settingsThemeDark
        }
        SettingsCard(S.settingsThemeTitle, S.settingsThemeSubtitle, themeLabel) {
            // Wraps, as the quick switches do: with their icons the three chips are wider than a phone's card.
            WrapRow {
                ChipButton(S.settingsThemeSystem, selected = state.uiTheme == ThemePreference.System, onClick = { viewModel.setUiTheme(ThemePreference.System) })
                ChipButton(S.settingsThemeLight, selected = state.uiTheme == ThemePreference.Light, icon = "rail-theme-light", onClick = { viewModel.setUiTheme(ThemePreference.Light) })
                ChipButton(S.settingsThemeDark, selected = state.uiTheme == ThemePreference.Dark, icon = "rail-theme-dark", onClick = { viewModel.setUiTheme(ThemePreference.Dark) })
            }
        }
        // Swift's `ツールチップ` toggle (SettingsView.swift:656), with the icon Web's rail draws for the state.
        SettingsCard(S.tooltipsSetting, S.tooltipsShow, if (state.showTooltips) "ON" else "OFF") {
            SettingCheckRow(
                checked = state.showTooltips,
                text = S.tooltipsSetting,
                icon = if (state.showTooltips) "rail-tooltips-on" else "rail-tooltips-off",
                onCheckedChange = viewModel::setShowTooltips,
            )
        }
        val isEn = LocalUiLanguage.current.isEnglish
        TextSizeSettingsCard(state, viewModel)
        SettingsCard(
            LocalStrings.current.settingsLanguageTitle,
            LocalStrings.current.settingsLanguageSubtitle,
            state.uiLanguage.label,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                UiLanguage.entries.forEach { language ->
                    ChipButton(
                        language.label,
                        selected = state.uiLanguage == language,
                        onClick = { viewModel.setUiLanguage(language) },
                    )
                }
            }
        }
        SettingsCard(S.uiModeTitle, S.uiModeSubtitle, state.uiMode) {
            WrapRow {
                ChipButton(S.uiModeFull, selected = state.uiMode == "full", icon = "rail-ui-mode-full", onClick = { viewModel.setUiMode("full") })
                ChipButton(S.uiModeSimple, selected = state.uiMode == "simple", icon = "rail-ui-mode-simple", onClick = { viewModel.setUiMode("simple") })
                ChipButton(S.uiModeCustom, selected = state.uiMode == "custom", icon = "rail-ui-mode-custom", onClick = { viewModel.setUiMode("custom") })
            }
            if (state.uiMode == "custom") {
                SettingCheckRow(
                    checked = state.captionVisible,
                    text = S.showCaptionInViewer,
                    onCheckedChange = viewModel::setCaptionVisible,
                )
                SettingCheckRow(
                    checked = state.drawMotionEnabled,
                    text = S.drawWaitMotionToggle,
                    onCheckedChange = viewModel::setDrawMotionEnabled,
                )
            }
        }
        SettingsCard(
            S.generationInfoTokensLabel,
            S.generationInfoTokensDescription,
            if (state.generationInfoTokenDetail) S.generationInfoTokensDetail else S.generationInfoTokensTotal,
        ) {
            WrapRow {
                ChipButton(S.generationInfoTokensTotal, selected = !state.generationInfoTokenDetail,
                    onClick = { viewModel.setGenerationInfoTokenDetail(false) })
                ChipButton(S.generationInfoTokensDetail, selected = state.generationInfoTokenDetail,
                    onClick = { viewModel.setGenerationInfoTokenDetail(true) })
            }
        }
        SettingsCard(
            S.captionSettingsTitle,
            S.captionSettingsSubtitle,
            if (state.captionVisible) "ON" else "OFF",
        ) {
            SettingCheckRow(
                checked = state.captionVisible,
                text = S.viewerCaptionShow,
                onCheckedChange = viewModel::setCaptionVisible,
            )
            WrapRow {
                ChipButton(
                    S.viewerCaptionHorizontal,
                    selected = !state.captionVertical,
                    onClick = { viewModel.setCaptionVertical(false) },
                )
                ChipButton(
                    S.viewerCaptionVertical,
                    selected = state.captionVertical,
                    onClick = { viewModel.setCaptionVertical(true) },
                )
            }
            if (state.captionVertical) {
                WrapRow {
                    ChipButton(
                        S.viewerCaptionLeft,
                        selected = state.captionPosition == CaptionPosition.Left,
                        onClick = { viewModel.setCaptionPosition(CaptionPosition.Left) },
                    )
                    ChipButton(
                        S.viewerCaptionRight,
                        selected = state.captionPosition == CaptionPosition.Right,
                        onClick = { viewModel.setCaptionPosition(CaptionPosition.Right) },
                    )
                }
            }
        }
        SettingsCard(
            S.drawMotionTitle,
            S.drawMotionSubtitle,
            if (state.drawMotionEnabled) "ON" else "OFF",
        ) {
            SettingCheckRow(
                checked = state.drawMotionEnabled,
                text = S.enableDrawMotion,
                onCheckedChange = viewModel::setDrawMotionEnabled,
            )
        }
        SettingsCard(
            S.displaySafeMarginsTitle,
            S.displaySafeMarginsSubtitle,
            if (state.displaySafeMarginsEnabled) "ON" else "OFF",
        ) {
            SettingCheckRow(
                checked = state.displaySafeMarginsEnabled,
                text = S.displaySafeMarginsToggle,
                onCheckedChange = viewModel::setDisplaySafeMarginsEnabled,
            )
        }
        SettingsCard(S.mascotTitle, S.mascotSubtitle, state.mascotKind) {
            Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                ChipButton(S.mascotIncu, selected = state.mascotKind == "incu", onClick = { viewModel.setMascotKind("incu") })
                ChipButton(S.mascotYuragi, selected = state.mascotKind == "yuragi", onClick = { viewModel.setMascotKind("yuragi") })
            }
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

internal fun chatGptDrawingStatus(plan: app.inku.mobile.llm.ChatGptPlanView, strings: InkuStrings): String =
    if (plan.canUsePlan) strings.chatGptUsingPlan else chatGptCardStatus(plan, strings)

/** Explicit Chrome launch, without logging the authorization URL. */
private fun openChatGptBrowser(context: Context, url: String): Boolean = try {
    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).setPackage("com.android.chrome").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    true
} catch (_: Exception) { false }

@Composable
private fun ChatGptDrawingStatus(state: InkuUiState, viewModel: InkuViewModel) {
    if (!state.selectedModelId.startsWith("chatgpt:")) return
    val context = LocalContext.current
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
        val failed = state.chatGptPlan.errorCode
        if (failed != null) Text(S.chatGptError(failed), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
        else Text(chatGptDrawingStatus(state.chatGptPlan, S), style = MaterialTheme.typography.labelMedium)
        state.chatGptPlan.active?.label?.let { Text(it, style = MaterialTheme.typography.labelSmall) }
        TextButton(onClick = { if (!openChatGptBrowser(context, app.inku.mobile.data.SignInServices.usageUrl("chatgpt"))) viewModel.chatGptBrowserUnavailable() }) { Text(S.chatGptManageUsage) }
    }
}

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
            publication = remember(plan, state.modelPurposes, state.modelCatalogObservations) { chatGptPublication(state) },
            onSave = { models, purposes ->
                picker = false
                viewModel.publishChatGptModels(session, models, purposes)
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
                    onSavePurposes = { viewModel.saveModelPurposes(provider.providerId, it) },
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
    onSavePurposes: (Map<String, List<String>>) -> Unit,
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
                } else if (provider.isDefaultLocal) {
                    WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
                        publishedModelIds.forEach { modelId ->
                            PublishedModelChip(modelDisplayName(modelId, provider.providerId))
                        }
                    }
                } else {
                    // One row per purpose, as Server's summary: the purpose is read once, not on every model.
                    listOf("llm" to "LLM", "vision" to "Vision").forEach { (purpose, label) ->
                        val models = publishedModelIds.filter { purpose in servedPurposes(state, provider.providerId, it) }
                        if (models.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                            modifier = Modifier.testTag("PublishedPurpose:${provider.providerId}:$purpose")) {
                            Text("$label ${models.size}", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            WrapRow(horizontal = Dimens.spaceM, vertical = Dimens.spaceM) {
                                models.forEach { modelId -> PublishedModelChip(modelDisplayName(modelId, provider.providerId)) }
                            }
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
                onSave = { selected, purposes ->
                    modelPickerOpen = false
                    save(displayName, baseUrl, "", selected.joinToString("\n"))
                    onSavePurposes(purposes)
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
    /** Saves the published models and, as Server's `model_purposes`, what each is used for. */
    onSave: (List<String>, Map<String, List<String>>) -> Unit,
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
    // Server's picker starts each model at its saved purposes, or the catalog's.
    val savedPurposes = state.modelPurposes[provider.providerId].orEmpty()
    val initialPurposes = remember(candidateModels, savedPurposes) {
        candidateModels.associate { it.id to modelPurposes(it, savedPurposes[it.id]) }
    }
    // Only the author's own ticks are state. A fetched list changes the
    // starting purposes; kept as a whole map, that read as a draft change the
    // author never made and disabled the fetch button.
    var purposeEdits by remember(provider.providerId, provider.publishedModelsJson, savedPurposes) {
        mutableStateOf(emptyMap<String, List<String>>())
    }
    val purposes = if (shownDraft != null) draftRows.associate { it.getString("id") to it.optJSONArray("purposes").strings() }
        else initialPurposes + purposeEdits
    val chosen: Set<String> = if (shownDraft != null) draftRows.filter { it.optBoolean("selected") }.mapTo(linkedSetOf()) { it.getString("id") }
        else selected
    // Web: publishing everything never chooses a purpose the model did not answer,
    // so a model with none from the catalog is left out unless one was ticked.
    fun hasPurpose(model: app.inku.mobile.data.CatalogModel) = purposes[model.id].orEmpty().isNotEmpty() || modelPurposes(model).isNotEmpty()
    val selectionChanged = if (shownDraft != null) shownDraft.optBoolean("dirty")
        else selected != normalizedSelection || purposeEdits.any { (id, value) -> initialPurposes[id].orEmpty() != value }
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
                        else selected = filtered.filter { it.id in candidateIds && hasPurpose(it) }.map { it.id }.toSet()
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
                        // Published with neither purpose, it would appear nowhere: take the catalog's back.
                        val model = candidateModels.firstOrNull { it.id == id }
                        if (checked && model != null && purposes[id].isNullOrEmpty()) purposeEdits = purposeEdits + (id to modelPurposes(model))
                    },
                    modifier = Modifier.fillMaxWidth().weight(1f), enabled = !fetching, names = candidateLabels,
                    offeredForSelection = offeredForSelection,
                    purposes = purposes,
                    onTogglePurpose = { id, purpose ->
                        if (shownDraft != null) {
                            editDraft(JSONObject().put("kind", "toggle_purpose").put("id", id).put("purpose", purpose))
                            return@ModelCatalogRows
                        }
                        // Web `toggleModelPurpose`: a model with no purpose left is not published.
                        val current = purposes[id].orEmpty()
                        val next = if (purpose in current) current - purpose else listOf("llm", "vision").filter { it in current || it == purpose }
                        purposeEdits = purposeEdits + (id to next)
                        selected = if (next.isNotEmpty()) selected + id else selected - id
                    },
                    providerId = provider.providerId, savedPurposes = savedPurposes)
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
                        val body = shownDraft?.getJSONObject("save")
                        if (body != null) {
                            // The core's body: the published models in the list's order and every model's purposes.
                            val usesByModel = body.getJSONObject("model_purposes")
                            onSave(body.getJSONArray("published_models").strings(),
                                usesByModel.keys().asSequence().associateWith { usesByModel.getJSONArray(it).strings() })
                        } else {
                            val published = selected.filter { it in candidateIds }
                            onSave(published, published.associateWith { purposes[it].orEmpty() })
                        }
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

@Composable
private fun SettingsListItem(pane: SettingsPane, title: String, sub: String, onClick: () -> Unit, active: Boolean = false) {
    Surface(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = if (active) LocalInkuColors.current.activeSettingsRowTint else Color.Transparent,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceL),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceL),
        ) {
            // Web's settings tab: the page's 16 icon before its name (decorative; the name is the title).
            settingsPaneIcon(pane)?.let { InkuIcon(it) }
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Medium)
                Text(sub, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Text("›", style = MaterialTheme.typography.titleLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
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

@Composable
private fun ExportTemplateRow(template: app.inku.mobile.data.db.ExportTemplateEntity, viewModel: InkuViewModel) {
    var name by remember(template.id, template.name) { mutableStateOf(template.name) }
    var description by remember(template.id, template.description) { mutableStateOf(template.description) }
    var height by remember(template.id, template.heightPx) { mutableStateOf(template.heightPx.toString()) }
    Surface(
        color = MaterialTheme.colorScheme.surface,
        shape = RoundedCornerShape(Dimens.radiusCard),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(Dimens.spaceM), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
            ImeAwareOutlinedTextField(name, { name = it }, label = S.name, modifier = Modifier.fillMaxWidth(), singleLine = true)
            ImeAwareOutlinedTextField(description, { description = it }, label = S.descriptionField, modifier = Modifier.fillMaxWidth(), singleLine = true)
            ImeAwareOutlinedTextField(height, { height = it.filter(Char::isDigit) }, label = S.exportHeightPx, modifier = Modifier.fillMaxWidth(), singleLine = true)
            Row(horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM), modifier = Modifier.fillMaxWidth()) {
                SecondarySmallButton(
                    text = S.delete,
                    onClick = { viewModel.removeExportTemplate(template.id) },
                    modifier = Modifier.weight(1f),
                )
                PrimarySmallButton(
                    text = S.save,
                    icon = "btn-save",
                    onClick = { viewModel.updateExportTemplate(template, name, description, height.toIntOrNull() ?: template.heightPx) },
                    modifier = Modifier.weight(1f),
                )
            }
        }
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
    state.modelCatalogObservations, state.modelPurposes, state.chatGptPlan, state.uiLanguage, *extra,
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
        state.modelPurposes, state.chatGptPlan)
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

private fun visionModelChoicesFor(state: InkuUiState): List<ModelChoice> {
    val choices = routingChoices(state, "vision_advice", "vision")
    val groups = state.providerSettings.filter { it.isEnabled && !it.isDefaultLocal }.map { provider ->
        provider.providerId to choices[provider.providerId].orEmpty().map { row ->
            ModelChoice(row.getString("ref"), modelDisplayName(row.getString("id"), provider.providerId),
                providerGroupLabel(provider, state.uiLanguage))
        }
    }
    return app.inku.mobile.data.SignInServices.order(groups.distinctBy { it.first }) { it.first }
        .flatMap { it.second }.distinctBy { it.id }
}

/** The purposes a published model serves: the author's ticks (Server's `model_purposes`), else the catalog's. */
private fun servedPurposes(state: InkuUiState, providerId: String, modelId: String): List<String> =
    modelPurposes(catalogModelFor(state, providerId, modelId),
        state.modelPurposes[providerId]?.get(app.inku.mobile.data.ModelCatalog.rawId(providerId, modelId)))

/** The published remote models that serve Vision (Server's `vision_catalog`), by qualified ID. */
internal fun visionModelIds(state: InkuUiState): Set<String> =
    visionModelChoicesFor(state).mapTo(linkedSetOf()) { it.id }

internal fun modelProviderGroupsFor(state: InkuUiState): List<app.inku.mobile.data.db.ProviderSettingEntity> {
    val local = state.providerSettings.filter { it.isDefaultLocal }
    val remote = state.providerSettings.filter { it.isEnabled && !it.isDefaultLocal }
    // The on-device models before the services; a signed-in service before both (core `provider_groups`).
    return app.inku.mobile.data.SignInServices.order((local + remote).distinctBy { it.providerId }) { it.providerId }
}

/**
 * The pack is a parameter here, not `S`: one caller is an `onClick`, which runs
 * outside composition. A `@Composable` version would compile until something
 * called it from a callback.
 */
private fun modelOptionsForProvider(state: InkuUiState, providerId: String, strings: InkuStrings): List<ModelOptionChoice> {
    val rows = routingChoices(state, "pipeline", "stage1", "generate_sketch")[providerId].orEmpty()
    if (providerId == "local-litert-lm") {
        return rows.mapNotNull { row ->
            val asset = state.modelAssets.firstOrNull { it.modelId == row.getString("ref") } ?: return@mapNotNull null
            ModelOptionChoice(asset.modelId, asset.modelId, "${asset.displayName} ${asset.qualityTier}",
                modelChoiceStatusLabel(asset.downloadState, strings))
        }
    }
    return rows.map { row ->
        val id = row.getString("id")
        ModelOptionChoice(rawId = id, qualifiedId = row.getString("ref"), label = modelDisplayName(id, providerId),
            notes = id)
    }
}

internal fun providerOfModelId(modelId: String, state: InkuUiState): String {
    val rows = providerReferenceRows(state)
    return app.inku.mobile.data.catalogRequest("resolve_display", JSONObject().put("providers", rows)
        .put("ref", modelId).put("default_provider", "local-litert-lm")).getString("provider")
}

/**
 * The core's `sign_in_publication` for the chosen registration
 * (`ChatGptCore.publication`): its rows are the only source of each model's
 * assessment, selectability and purposes, for the drawing choices and for the
 * publishing picker alike.
 */
internal fun chatGptPublication(state: InkuUiState, published: List<String> = state.chatGptPlan.publishedModels): JSONObject {
    val plan = state.chatGptPlan
    val profile = JSONObject().put("published_models", JSONArray(published))
    plan.activeSession?.let { profile.put("id", it.profileId).put("generation", it.generation) }
    val models = JSONArray().apply { plan.models.orEmpty().forEach { put(JSONObject().put("id", it.id).put("label", it.label)) } }
    val purposes = JSONObject().apply { state.modelPurposes["chatgpt"].orEmpty().forEach { (id, purposes) -> put(id, JSONArray(purposes)) } }
    val policy = app.inku.mobile.llm.ChatGptModelPolicy.of(purposes, state.modelCatalogObservations["chatgpt"]?.records.orEmpty())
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

/** A model's name, followed by the supported mark when Android is verified to draw with it. */
@Composable
private fun ModelLabelWithSupportMark(label: String, supported: Boolean) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        Text(
            label,
            style = MaterialTheme.typography.bodySmall,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        if (supported) {
            Text(S.supportedModel, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
        }
    }
}

internal fun modelDisplayName(modelId: String, providerId: String): String = modelId.removePrefix("$providerId:")

internal fun formatDuration(ms: Long): String {
    return "${"%.1f".format(ms / 1000.0)}s"
}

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
private fun SettingsSectionHeader(label: String, title: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = Dimens.spaceXs),
        verticalAlignment = Alignment.Bottom,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Text(label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Medium)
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

private fun selectedModelLabel(state: InkuUiState): String = modelLabelFor(state, state.selectedModelId)

/** Web `modelShortName`: the core's `model_label`, the name the provider's API takes (the work strip, I-730). */
internal fun modelShortLabelFor(state: InkuUiState, modelId: String): String = runCatching {
    app.inku.mobile.data.catalogRequest("resolve_display", JSONObject()
        .put("providers", providerReferenceRows(state)).put("ref", modelId)
        .put("default_provider", "local-litert-lm").put("language", state.uiLanguage.code))
        .optString("model_label").takeIf { it.isNotBlank() }
}.getOrNull() ?: modelId

internal fun modelLabelFor(state: InkuUiState, modelId: String): String {
    val answer = app.inku.mobile.data.catalogRequest("resolve_display", JSONObject()
        .put("providers", providerReferenceRows(state)).put("ref", modelId)
        .put("default_provider", "local-litert-lm").put("language", state.uiLanguage.code))
    return answer.optString("display_name").takeIf { it.isNotBlank() }
        ?: modelChoicesFor(state).firstOrNull { it.id == modelId }?.label
        ?: state.modelAssets.firstOrNull { it.modelId == modelId }?.displayName
        ?: modelId
}

@Composable
private fun shortCatalogLabel(state: InkuUiState): String {
    val label = if (state.selectedCatalogId == CatalogSelection.AUTO_ID) S.colorCatalogAuto else ColorCatalogs.get(state.selectedCatalogId).name
    return label.compactLabel(12)
}

private fun shortModelLabel(state: InkuUiState): String {
    return selectedModelLabel(state)
}

private val CompactLabelSpaces = Regex("\\s+")

private fun String.compactLabel(maxChars: Int): String {
    val clean = trim().replace(CompactLabelSpaces, " ")
    if (clean.length <= maxChars) return clean
    return clean.take(maxChars - 1).trimEnd() + "…"
}

@Composable
private fun CanvasPanel(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    val item = state.selectedHistory
    val savedContext by produceState<JSONObject?>(null, item?.id) {
        value = null
        value = item?.id?.let { viewModel.savedWorkContext(it) }
    }
    var workInfoOpen by remember { mutableStateOf(false) }
    var generationInfoOpen by remember { mutableStateOf(false) }
    var sentPrompts by remember(item?.id) { mutableStateOf<SentPrompts?>(null) }
    LaunchedEffect(item?.id, state.renderTab) {
        if (item != null && state.renderTab == RenderTab.Prompt) {
            sentPrompts = try { viewModel.sentPrompts(item.id) } catch (_: Exception) { SentPrompts.Unavailable }
        }
    }
    Surface(
        modifier = modifier.border(Dimens.hairline, LocalInkuColors.current.canvasPanelHairline, RoundedCornerShape(Dimens.radiusCard)),
        color = LocalInkuColors.current.canvasPanelSurface,
        shape = RoundedCornerShape(Dimens.radiusCard),
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(Dimens.spaceM), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceL)) {
                RenderTab.entries.forEach { tab ->
                    Text(
                        when (tab) {
                            RenderTab.Artwork -> S.renderTabArtwork
                            RenderTab.Prompt -> S.promptLabel
                            RenderTab.Json -> "JSON"
                        },
                        modifier = Modifier.clickable { viewModel.setRenderTab(tab) },
                        style = MaterialTheme.typography.labelLarge,
                        color = if (state.renderTab == tab) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Spacer(Modifier.weight(1f))
                TextButton(onClick = viewModel::openCanvasSearch,
                    enabled = !state.isRunning) {
                    Text(S.search, style = MaterialTheme.typography.labelSmall)
                }
                item?.takeIf { state.refinementPreviewId == null }?.let {
                    Text(
                        S.generationInfoTitle,
                        modifier = Modifier.clickable { generationInfoOpen = true },
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
                item?.let {
                    val hash = it.renderHash?.let { _ -> "F${it.renderHashShort}  " }.orEmpty()
                    Text("$hash${it.canvasAspect ?: "—"}", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.secondary)
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .background(LocalInkuColors.current.chipSurface, RoundedCornerShape(Dimens.radiusCard))
                    .padding(Dimens.spaceM),
                contentAlignment = Alignment.Center,
            ) {
                if (item == null) {
                    Text("No render yet", color = MaterialTheme.colorScheme.onSurfaceVariant)
                } else {
                    if (state.renderTab == RenderTab.Artwork) {
                        ArtworkPreview(item, modifier = Modifier.fillMaxSize(),
                            rangeBounds = state.ddlRangePreview?.takeIf { it.source == state.ddl }?.bounds)
                    } else {
                        renderTabCopyText(
                            state.renderTab,
                            promptText = sentPrompts?.let {
                                renderSentPrompts(it, savedWorkParityStrings(state.uiLanguage), catalogReadingPromptsExpected(item, savedContext))
                            }
                                ?: savedWorkParityStrings(state.uiLanguage).sentPromptLoading,
                            jsonText = renderJsonText(item),
                        )?.let { text ->
                            CopyableRenderTextView(text, Modifier.fillMaxSize(),
                                ddl = item.normalizedDdl.takeIf { state.renderTab == RenderTab.Prompt },
                                rangePreview = { bounds -> RangeArtworkPreview(item, bounds) })
                        }
                    }
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    state.message ?: S.llmSummary(selectedModelLabel(state)),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
    if (generationInfoOpen && state.refinementPreviewId == null) item?.let {
        GenerationInfoSheet(item = it, viewModel = viewModel, onDismiss = { generationInfoOpen = false })
    }
}

internal enum class GenerationInfoSectionId {
    Input,
    Sketch,
    Interpretation,
    Performance,
    Identity,
    Run,
}

internal enum class GenerationInfoField {
    InputOrigin,
    InputRoute,
    VisionProvider,
    VisionModel,
    VisionPromptVersion,
    VisionOutputMode,
    NormalizedImageDimensions,
    SketchGrain,
    SketchState,
    SketchText,
    Stage1Model,
    Stage2Model,
    LanguageRequested,
    LanguageResolved,
    InterpretationSeed,
    VariationAmplitude,
    VariationSeed,
    CompositionSeed,
    RenderSeed,
    SeedText,
    RenderWild,
    PositionNotation,
    ColorCatalog,
    CatalogReadingMethod,
    CatalogReadingText,
    CatalogReadingDropped,
    CanvasAspect,
    CanvasRatio,
    RenderHash,
    HistoryId,
    RenderEngineId,
    RenderEngineVersion,
    DdlVersion,
    DdlEngineVersion,
    Created,
    Elapsed,
}

internal data class GenerationInfoRow(val field: GenerationInfoField, val value: String)

internal data class GenerationInfoColorMapEntry(val word: String, val code: String)

internal data class GenerationInfoSection(
    val id: GenerationInfoSectionId,
    val rows: List<GenerationInfoRow>,
    val colorMapEntries: List<GenerationInfoColorMapEntry> = emptyList(),
)

internal fun catalogReadingRows(metadata: JSONObject): List<GenerationInfoRow> {
    val reading = metadata.optJSONObject("catalog_reading") ?: return emptyList()
    val rows = mutableListOf(GenerationInfoRow(GenerationInfoField.CatalogReadingMethod, reading.optString("method", "")))
    reading.optString("reading_text", "").takeIf { it.isNotEmpty() }?.let {
        rows.add(GenerationInfoRow(GenerationInfoField.CatalogReadingText, it))
    }
    val axes = reading.optInt("dropped_axes", 0)
    val colors = reading.optInt("dropped_colors", 0)
    if (axes + colors > 0) rows.add(GenerationInfoRow(GenerationInfoField.CatalogReadingDropped, "$axes,$colors"))
    return rows
}

internal fun generationInfoColorMapEntries(renderMetadataJson: String): List<GenerationInfoColorMapEntry> =
    workColorSnapshot(renderMetadataJson)
        ?.colorMap
        ?.entries
        ?.sortedBy { it.key }
        ?.map { GenerationInfoColorMapEntry(word = it.key, code = it.value) }
        .orEmpty()

/**
 * The catalog's name alone, as the strip names it (Web `catalogNameplate`): the
 * current name for the id or its new id, else the name recorded with the work,
 * else the id. For the row of a work whose automatic choice fell back (I-730).
 */
internal fun generationInfoColorCatalogName(renderMetadataJson: String, fallbackCatalogId: String): String {
    val snapshot = workColorSnapshot(renderMetadataJson)
    val id = snapshot?.catalogId ?: fallbackCatalogId
    return ColorCatalogs.currentDisplayCatalog(id)?.name
        ?: snapshot?.catalogName?.trim()?.takeIf { it.isNotEmpty() }
        ?: id
}

internal fun generationInfoColorCatalogValue(
    renderMetadataJson: String,
    fallbackCatalogId: String,
): String {
    val snapshot = workColorSnapshot(renderMetadataJson) ?: return if (ColorCatalogs.find(fallbackCatalogId) == null) {
        ColorCatalogs.currentDisplayCatalog(fallbackCatalogId)?.name ?: fallbackCatalogId
    } else {
        fallbackCatalogId
    }
    val catalogName = if (ColorCatalogs.find(snapshot.catalogId) == null) {
        ColorCatalogs.currentDisplayCatalog(snapshot.catalogId)?.name
    } else {
        null
    } ?: snapshot.catalogName?.trim()?.takeIf { it.isNotEmpty() }
        ?: return snapshot.catalogId
    return if (catalogName == snapshot.catalogId) {
        snapshot.catalogId
    } else {
        "$catalogName (${snapshot.catalogId})"
    }
}

/**
 * `catalogFallbackNote`: why the work's automatic catalog choice fell back to the
 * default (I-730), or null. With it the color catalog row is the author's sample
 * form, "inku Default — why" (2026-12-07): the name alone, without the id in
 * brackets and without the strip's "(auto failed, default)".
 */
internal fun generationInfoSections(
    item: HistoryItemEntity,
    savedContext: JSONObject? = null,
    catalogFallbackNote: String? = null,
): List<GenerationInfoSection> {
    val metadata = runCatching { JSONObject(item.renderMetadataJson) }.getOrElse { JSONObject() }
    fun value(value: Any?): String = value?.toString()?.trim()?.takeIf { it.isNotEmpty() } ?: "—"
    fun metadataValue(key: String): String = if (metadata.has(key) && !metadata.isNull(key)) {
        value(metadata.opt(key))
    } else {
        "—"
    }
    fun columnOrMetadata(column: String?, key: String): String =
        column?.trim()?.takeIf { it.isNotEmpty() } ?: metadataValue(key)

    val renderWild = item.renderWild?.toString() ?: run {
        if (metadata.has("render_wild") && !metadata.isNull("render_wild")) {
            when (val recorded = metadata.opt("render_wild")) {
                is Boolean -> recorded.toString()
                is String -> recorded.lowercase().takeIf { it == "true" || it == "false" } ?: "—"
                else -> "—"
            }
        } else {
            "—"
        }
    }
    val created = if (item.createdAt > 0L) {
        runCatching { java.time.Instant.ofEpochMilli(item.createdAt).toString() }.getOrDefault("—")
    } else {
        "—"
    }

    val inputSection = cameraInputProvenance(item.renderMetadataJson)?.let { provenance ->
        GenerationInfoSection(
            GenerationInfoSectionId.Input,
            listOf(
                GenerationInfoRow(GenerationInfoField.InputOrigin, provenance.origin.wireValue),
                GenerationInfoRow(GenerationInfoField.InputRoute, provenance.route.wireValue),
                GenerationInfoRow(GenerationInfoField.VisionProvider, provenance.visionProviderId),
                GenerationInfoRow(GenerationInfoField.VisionModel, provenance.visionModelId),
                GenerationInfoRow(GenerationInfoField.VisionPromptVersion, provenance.visionPromptVersion),
                GenerationInfoRow(GenerationInfoField.VisionOutputMode, provenance.visionOutputMode.wireValue),
                GenerationInfoRow(
                    GenerationInfoField.NormalizedImageDimensions,
                    "${provenance.normalizedImageWidth} × ${provenance.normalizedImageHeight}",
                ),
            ),
        )
    }

    return listOfNotNull(
        inputSection,
        GenerationInfoSection(
            GenerationInfoSectionId.Sketch,
            listOf(
                GenerationInfoRow(GenerationInfoField.SketchGrain, value(item.sketchGrain)),
                GenerationInfoRow(GenerationInfoField.SketchState, value(item.sketchState)),
                GenerationInfoRow(GenerationInfoField.SketchText, value(item.sketchText)),
            ),
        ),
        GenerationInfoSection(
            GenerationInfoSectionId.Interpretation,
            listOf(
                GenerationInfoRow(GenerationInfoField.Stage1Model, value(item.stage1Model)),
                GenerationInfoRow(GenerationInfoField.LanguageRequested, value(item.instructionLangRequested)),
                GenerationInfoRow(GenerationInfoField.LanguageResolved, value(item.instructionLangResolved)),
                GenerationInfoRow(GenerationInfoField.InterpretationSeed, value(item.interpretationSeed)),
            ),
        ),
        GenerationInfoSection(
            GenerationInfoSectionId.Performance,
            listOfNotNull(
                GenerationInfoRow(GenerationInfoField.Stage2Model, value(item.stage2Model)),
                item.variationAmplitude?.takeIf { it.isNotBlank() }?.let {
                    GenerationInfoRow(GenerationInfoField.VariationAmplitude, value(it))
                },
                item.variationSeed?.takeIf { it.isNotBlank() }?.let {
                    GenerationInfoRow(GenerationInfoField.VariationSeed, value(it))
                },
                GenerationInfoRow(GenerationInfoField.CompositionSeed, value(item.compositionSeed)),
                GenerationInfoRow(GenerationInfoField.RenderSeed, columnOrMetadata(item.renderSeed, "render_seed")),
                GenerationInfoRow(GenerationInfoField.SeedText, value(item.seedText)),
                GenerationInfoRow(GenerationInfoField.RenderWild, renderWild),
                app.inku.mobile.pipeline.PositionNotation.forWork(item.drawRoute, savedContext)?.let {
                    GenerationInfoRow(GenerationInfoField.PositionNotation, it.wire)
                },
                GenerationInfoRow(
                    GenerationInfoField.ColorCatalog,
                    catalogFallbackNote?.let { note ->
                        "${generationInfoColorCatalogName(item.renderMetadataJson, columnOrMetadata(item.colorCatalogId, "render_color_catalog_id"))} — $note"
                    } ?: generationInfoColorCatalogValue(
                        item.renderMetadataJson,
                        columnOrMetadata(item.colorCatalogId, "render_color_catalog_id"),
                    ),
                ),
                *catalogReadingRows(savedContext ?: JSONObject()).toTypedArray(),
                GenerationInfoRow(GenerationInfoField.CanvasAspect, columnOrMetadata(item.canvasAspect, "render_canvas_aspect_id")),
                GenerationInfoRow(GenerationInfoField.CanvasRatio, metadataValue("render_canvas_aspect_ratio")),
            ),
            generationInfoColorMapEntries(item.renderMetadataJson),
        ),
        GenerationInfoSection(
            GenerationInfoSectionId.Identity,
            listOf(
                GenerationInfoRow(GenerationInfoField.HistoryId, item.id),
                GenerationInfoRow(GenerationInfoField.RenderHash, value(item.renderHash)),
                GenerationInfoRow(GenerationInfoField.RenderEngineId, metadataValue("render_engine_id")),
                GenerationInfoRow(GenerationInfoField.RenderEngineVersion, metadataValue("render_engine_version")),
                GenerationInfoRow(GenerationInfoField.DdlVersion, metadataValue("ddl_version")),
                GenerationInfoRow(GenerationInfoField.DdlEngineVersion, metadataValue("ddl_engine_version")),
            ),
        ),
        GenerationInfoSection(
            GenerationInfoSectionId.Run,
            listOf(
                GenerationInfoRow(GenerationInfoField.Created, created),
                GenerationInfoRow(GenerationInfoField.Elapsed, item.elapsedMs?.let { "$it ms" } ?: "—"),
            ),
        ),
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun GenerationInfoSheet(item: HistoryItemEntity, viewModel: InkuViewModel, onDismiss: () -> Unit) {
    val clipboard = LocalClipboardManager.current
    val parityText = savedWorkParityStrings(LocalUiLanguage.current)
    val english = LocalUiLanguage.current.isEnglish
    val strings = S
    var selectedTab by remember(item.id) { mutableStateOf(GenerationInfoTab.Details) }
    val offerConfig by produceState<JSONObject?>(null, item.id) { value = viewModel.pluginOfferConfig(item.id) }
    val savedContext by produceState<JSONObject?>(null, item.id) {
        value = null
        value = viewModel.savedWorkContext(item.id)
    }
    val sentPrompts by produceState<SentPrompts?>(null, item.id) {
        value = null
        value = runCatching { viewModel.sentPrompts(item.id) }.getOrNull()
    }
    val sections = remember(item, savedContext, strings) {
        val fallback = catalogFallbackNote(workConditionOptions(item, savedContext), savedWorkIsImage(savedContext), strings)
        generationInfoSections(item, savedContext, fallback)
    }
    val extraMetrics = remember(item.id, item.renderMetadataJson, item.scoreJson) {
        extractWorkExtraMetrics(item)
    }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceL),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
        ) {
            Text(S.generationInfoTitle, style = MaterialTheme.typography.titleMedium)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .border(Dimens.hairline, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(Dimens.radiusCard))
                    .padding(Dimens.spaceXs),
            ) {
                listOf(
                    GenerationInfoTab.Details to S.generationInfoDetails,
                    GenerationInfoTab.Prompt to S.generationInfoPrompt,
                    GenerationInfoTab.ScoreJson to "Score JSON",
                ).forEach { (tab, label) ->
                    val isSelected = selectedTab == tab
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .background(
                                if (isSelected) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent,
                                RoundedCornerShape(Dimens.radiusCard),
                            )
                            .semantics { selected = isSelected }
                            .clickable(role = Role.Tab) { selectedTab = tab }
                            .padding(vertical = Dimens.spaceM),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(label, style = MaterialTheme.typography.labelMedium, maxLines = 1)
                    }
                }
            }
            when (selectedTab) {
                GenerationInfoTab.Prompt -> {
                    val promptText = remember(sentPrompts, item.id, savedContext, english) {
                        sentPrompts?.let { prompts ->
                            renderSentPrompts(prompts, parityText, catalogReadingPromptsExpected(item, savedContext))
                        } ?: parityText.sentPromptLoading
                    }
                    CopyableRenderTextView(
                        text = promptText,
                        modifier = Modifier.fillMaxWidth().height(Dimens.renderTextViewHeight),
                        ddl = item.normalizedDdl,
                        rangePreview = { bounds -> RangeArtworkPreview(item, bounds) },
                    )
                }
                GenerationInfoTab.ScoreJson -> {
                    val jsonText = remember(item.id, item.renderMetadataJson, item.scoreJson) {
                        renderJsonText(item)
                    }
                    CopyableRenderTextView(
                        text = jsonText,
                        modifier = Modifier.fillMaxWidth().height(Dimens.renderTextViewHeight),
                    )
                }
                GenerationInfoTab.Details -> {
                    val tokenDetail by viewModel.generationInfoTokenDetail.collectAsState()
                    GenerationInfoExtrasCard(metrics = extraMetrics, tokenDetail = tokenDetail)
                    offerConfig?.let { config ->
                        val offers = config.optJSONArray("plugin_offers") ?: org.json.JSONArray()
                        val definitions = config.optJSONArray("definitions") ?: org.json.JSONArray()
                        val names = (0 until definitions.length()).mapNotNull { definitions.optJSONObject(it) }.associate { definition ->
                            val id = definition.optString("id").ifEmpty { definition.optString("heading") }
                            val primary = definition.optJSONObject("names")?.optJSONArray(if (english) "en" else "ja")?.optString(0).orEmpty()
                            val name = if (primary.isEmpty()) "${definition.optString("namespace")}.$id" else if (english) "{$primary}" else "｛$primary｝"
                            "${definition.optString("namespace")}.$id" to name
                        }
                        fun offerName(entry: JSONObject): String {
                            val id = entry.optString("qualified_name")
                            return entry.optString(if (english) "written_en" else "written_ja").ifEmpty { names[id] ?: id }
                        }
                        if (offers.length() > 0) Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                            CompactLabel(S.pluginOffersTitle)
                            for (i in 0 until offers.length()) {
                                val record = offers.optJSONObject(i) ?: continue
                                val offer = record.optJSONObject("offer") ?: JSONObject()
                                val offered = offer.optJSONArray("offered") ?: org.json.JSONArray()
                                val omitted = offer.optJSONArray("omitted") ?: org.json.JSONArray()
                                val text = (0 until offered.length()).mapNotNull { offered.optJSONObject(it) }.joinToString(strings.listSeparator) {
                                    "${offerName(it)}（${strings.pluginOfferReason(it.optString("reason"))}）"
                                }.ifEmpty { strings.pluginOffersNone }
                                Text("${S.pluginOfferStage(record.optString("stage"))}: $text", style = MaterialTheme.typography.bodySmall)
                                if (omitted.length() > 0) Text("${S.pluginOffersOmitted}: " +
                                    (0 until omitted.length()).mapNotNull { omitted.optJSONObject(it) }.joinToString(S.listSeparator, transform = ::offerName), style = MaterialTheme.typography.bodySmall)
                            }
                        }
                    }
                    val descriptionRecord = savedContext?.optJSONObject("description_ddl")
                    descriptionRecord?.let { record ->
                        Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                            CompactLabel(S.drawRouteWords)
                            descriptionDetails(record, S).forEach { (name, value) ->
                                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                                    val nameColor = MaterialTheme.colorScheme.onSurfaceVariant
                                    val icon = descriptionDetailIcon(name, S)
                                    if (icon == null) {
                                        Text(name, Modifier.weight(0.42f), style = MaterialTheme.typography.labelSmall, color = nameColor)
                                    } else {
                                        IconBeside(icon, Modifier.weight(0.42f), tint = nameColor) {
                                            Text(name, style = MaterialTheme.typography.labelSmall, color = nameColor)
                                        }
                                    }
                                    Text(value, Modifier.weight(0.58f), style = MaterialTheme.typography.bodySmall)
                                }
                            }
                        }
                    }
                    sections.forEach { section ->
                        Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                            CompactLabel(generationInfoSectionLabel(section.id))
                            section.rows.forEach { row ->
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                                ) {
                                    Text(
                                        generationInfoFieldLabel(row.field),
                                        modifier = Modifier.weight(0.42f),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                    Text(
                                        generationInfoDisplayValue(row),
                                        modifier = Modifier.weight(if (row.field == GenerationInfoField.HistoryId) 0.38f else 0.58f),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurface,
                                    )
                                    if (row.field == GenerationInfoField.HistoryId) {
                                        TextButton(onClick = { clipboard.setText(AnnotatedString(row.value)) }) {
                                            Text(parityText.copy)
                                        }
                                    }
                                }
                            }
                            if (section.colorMapEntries.isNotEmpty()) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                                ) {
                                    Text(
                                        S.generationInfoColorMap,
                                        modifier = Modifier.weight(0.42f),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                    Column(
                                        modifier = Modifier.weight(0.58f),
                                        verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                                    ) {
                                        section.colorMapEntries.forEach { entry ->
                                            GenerationInfoColorMapEntryRow(entry)
                                        }
                                    }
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
private fun GenerationInfoColorMapEntryRow(entry: GenerationInfoColorMapEntry) {
    val swatchColor = runCatching { parseColor(entry.code) }
        .getOrDefault(MaterialTheme.colorScheme.surfaceVariant)
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
    ) {
        Box(
            modifier = Modifier
                .size(Dimens.spaceL)
                .background(swatchColor, RoundedCornerShape(Dimens.radiusCard))
                .border(Dimens.hairline, SwatchHairline, RoundedCornerShape(Dimens.radiusCard)),
        )
        Text(
            entry.word,
            modifier = Modifier.weight(1f),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Text(
            entry.code,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun generationInfoSectionLabel(section: GenerationInfoSectionId): String = when (section) {
    GenerationInfoSectionId.Input -> S.generationInfoInputSection
    GenerationInfoSectionId.Sketch -> S.generationInfoSketchSection
    GenerationInfoSectionId.Interpretation -> S.generationInfoInterpretationSection
    GenerationInfoSectionId.Performance -> S.generationInfoPerformanceSection
    GenerationInfoSectionId.Identity -> S.generationInfoIdentitySection
    GenerationInfoSectionId.Run -> S.generationInfoRunSection
}

@Composable
private fun generationInfoFieldLabel(field: GenerationInfoField): String = when (field) {
    GenerationInfoField.InputOrigin -> S.generationInfoInputOrigin
    GenerationInfoField.InputRoute -> S.generationInfoInputRoute
    GenerationInfoField.VisionProvider -> S.generationInfoVisionProvider
    GenerationInfoField.VisionModel -> S.generationInfoVisionModel
    GenerationInfoField.VisionPromptVersion -> S.generationInfoVisionPromptVersion
    GenerationInfoField.VisionOutputMode -> S.generationInfoVisionOutputMode
    GenerationInfoField.NormalizedImageDimensions -> S.generationInfoNormalizedImageDimensions
    GenerationInfoField.SketchGrain -> S.generationInfoSketchGrain
    GenerationInfoField.SketchState -> S.generationInfoSketchState
    GenerationInfoField.SketchText -> S.sketchTextEditLabel
    GenerationInfoField.Stage1Model -> S.generationInfoStage1Model
    GenerationInfoField.Stage2Model -> S.generationInfoStage2Model
    GenerationInfoField.LanguageRequested -> S.generationInfoLanguageRequested
    GenerationInfoField.LanguageResolved -> S.generationInfoLanguageResolved
    GenerationInfoField.InterpretationSeed -> S.generationInfoInterpretationSeed
    GenerationInfoField.VariationAmplitude -> S.generationInfoVariationAmplitude
    GenerationInfoField.VariationSeed -> S.generationInfoVariationSeed
    GenerationInfoField.CompositionSeed -> S.generationInfoCompositionSeed
    GenerationInfoField.RenderSeed -> S.generationInfoRenderSeed
    GenerationInfoField.SeedText -> S.generationInfoSeedText
    GenerationInfoField.PositionNotation -> S.positionNotation
    GenerationInfoField.RenderWild -> S.generationInfoRenderWild
    GenerationInfoField.ColorCatalog -> S.generationInfoColorCatalog
    GenerationInfoField.CatalogReadingMethod -> S.catalogReadingSelection
    GenerationInfoField.CatalogReadingText -> S.catalogReadingLabel
    GenerationInfoField.CatalogReadingDropped -> ""
    GenerationInfoField.CanvasAspect -> S.generationInfoCanvasAspect
    GenerationInfoField.CanvasRatio -> S.generationInfoCanvasRatio
    GenerationInfoField.RenderHash -> S.generationInfoRenderHash
    GenerationInfoField.HistoryId -> savedWorkParityStrings(LocalUiLanguage.current).historyId
    GenerationInfoField.RenderEngineId -> S.generationInfoRenderEngineId
    GenerationInfoField.RenderEngineVersion -> S.generationInfoRenderEngineVersion
    GenerationInfoField.DdlVersion -> S.generationInfoDdlVersion
    GenerationInfoField.DdlEngineVersion -> S.generationInfoDdlEngineVersion
    GenerationInfoField.Created -> S.generationInfoCreated
    GenerationInfoField.Elapsed -> S.generationInfoElapsed
}

@Composable
private fun generationInfoDisplayValue(row: GenerationInfoRow): String =
    generationInfoDisplayValue(row, S)

internal fun generationInfoDisplayValue(row: GenerationInfoRow, strings: InkuStrings): String = when {
    row.field == GenerationInfoField.CatalogReadingMethod -> when (row.value) {
        "model" -> strings.catalogReadingModel
        "seed" -> strings.catalogReadingSeed
        else -> strings.catalogReadingFallback
    }
    row.field == GenerationInfoField.CatalogReadingDropped -> row.value.split(",").let {
        strings.catalogReadingDropped(it[0].toInt(), it[1].toInt())
    }
    row.field == GenerationInfoField.InputOrigin && row.value == "camera" -> strings.generationInfoInputOriginCamera
    row.field == GenerationInfoField.InputOrigin && row.value == "photo_picker" -> strings.generationInfoInputOriginPhotoPicker
    row.field == GenerationInfoField.InputRoute && row.value == "local_description_to_nim" -> strings.generationInfoInputRouteLocalDescriptionToNim
    row.field == GenerationInfoField.InputRoute && row.value == "local_ddl_to_nim_stage2" -> strings.generationInfoInputRouteLocalDdlToNimStage2
    row.field == GenerationInfoField.InputRoute && row.value == "description_to_pipeline" -> strings.generationInfoInputRouteDescriptionToPipeline
    row.field == GenerationInfoField.InputRoute && row.value == "ddl_to_pipeline_stage2" -> strings.generationInfoInputRouteDdlToPipelineStage2
    row.field == GenerationInfoField.InputRoute && row.value == "image_ddl_to_pipeline" -> strings.generationInfoInputRouteImageDdlToPipeline
    row.field == GenerationInfoField.VisionOutputMode && row.value == "description" -> strings.generationInfoVisionOutputModeDescription
    row.field == GenerationInfoField.VisionOutputMode && row.value == "ddl" -> strings.generationInfoVisionOutputModeDdl
    row.field == GenerationInfoField.PositionNotation ->
        app.inku.mobile.pipeline.PositionNotation.recorded(row.value)?.positionLabel(strings).orEmpty()
    row.field == GenerationInfoField.RenderWild && row.value == "true" -> strings.generationInfoWildLifted
    row.field == GenerationInfoField.RenderWild && row.value == "false" -> strings.generationInfoWildNotLifted
    row.field == GenerationInfoField.VariationAmplitude && row.value != "—" -> strings.variationAmplitudeLabel(row.value)
    else -> row.value
}

@Composable
private fun CopyableRenderTextView(text: String, modifier: Modifier = Modifier, ddl: String? = null,
    rangePreview: @Composable ((DdlRangeBounds?) -> Unit)? = null) {
    val clipboard = LocalClipboardManager.current
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            MiniPill(
                text = S.copy,
                onClick = { clipboard.setText(AnnotatedString(text)) },
            )
        }
        RenderTextView(text, Modifier.fillMaxWidth().weight(1f), ddl, rangePreview)
    }
}

internal fun renderTabCopyText(renderTab: RenderTab, promptText: String, jsonText: String): String? {
    return when (renderTab) {
        RenderTab.Artwork -> null
        RenderTab.Prompt -> promptText
        RenderTab.Json -> jsonText
    }
}

@Composable
private fun RenderTextView(text: String, modifier: Modifier = Modifier, ddl: String? = null,
    rangePreview: @Composable ((DdlRangeBounds?) -> Unit)? = null) {
    Box(
        modifier = modifier
            .background(RenderTextPaper, RoundedCornerShape(Dimens.radiusCard))
            .padding(Dimens.spaceM)
            .verticalScroll(rememberScrollState()),
    ) {
        val savedDdl = ddl?.takeIf { it.isNotEmpty() }
        val heading = "Saved normalized DDL:\n"
        val start = savedDdl?.let { text.indexOf(heading + it) } ?: -1
        if (start >= 0 && savedDdl != null) {
            val ddlStart = start + heading.length
            Column {
                Text(text.substring(0, ddlStart), color = RenderTextInk, style = MaterialTheme.typography.bodySmall)
                RangeDdlText(savedDdl, preview = rangePreview)
                Text(text.substring(ddlStart + savedDdl.length), color = RenderTextInk, style = MaterialTheme.typography.bodySmall)
            }
        } else Text(text, color = RenderTextInk, style = MaterialTheme.typography.bodySmall)
    }
}

internal fun catalogReadingPromptsExpected(item: HistoryItemEntity, savedContext: JSONObject? = null): Boolean =
    item.catalogMode == "auto" && savedContext?.optJSONObject("image_ddl") == null

internal fun renderSentPrompts(prompts: SentPrompts, strings: app.inku.mobile.ui.i18n.SavedWorkParityStrings, autoDescription: Boolean): String = when (prompts) {
    SentPrompts.NotRecorded -> strings.sentPromptNotRecorded
    SentPrompts.Unavailable -> strings.sentPromptUnavailable
    is SentPrompts.Recorded -> buildString {
        var first = true
        PromptStage.entries.forEachIndexed { index, stage ->
            if (stage == PromptStage.Placement && stage !in prompts.stages && prompts.prompts[stage] == null) return@forEachIndexed
            if (stage in setOf(PromptStage.CatalogReading, PromptStage.Catalog) &&
                !autoDescription && prompts.prompts[stage] == null) return@forEachIndexed
            if (!first) appendLine()
            first = false
            appendLine(strings.sentPromptStages[index])
            if (stage !in prompts.stages) {
                appendLine(strings.sentPromptNotRecorded)
            } else {
                val record = prompts.prompts[stage]
                if (record == null) {
                    appendLine(strings.sentPromptNotInvoked)
                } else {
                    appendLine("${strings.sentPromptSystem}: ${record.system}")
                    record.message?.let { appendLine("${strings.sentPromptMessage}: $it") }
                }
            }
        }
    }
}

internal fun renderJsonText(item: HistoryItemEntity): String {
    val metadata = runCatching { JSONObject(item.renderMetadataJson) }.getOrElse { JSONObject() }
    val payload = JSONObject()
    payload.put("stage1_model", item.stage1Model?.takeIf { it.isNotBlank() } ?: JSONObject.NULL)
    payload.put("stage2_model", item.stage2Model?.takeIf { it.isNotBlank() } ?: JSONObject.NULL)
    payload.putFrom(metadata, "render_platform")
    payload.putFrom(metadata, "render_build_number")
    payload.putFrom(metadata, "render_color_profile")
    payload.putFrom(metadata, "render_engine_id")
    payload.putFrom(metadata, "render_engine_version")
    // The old key is written from the new one; only `render_canvas_aspect_id` is read.
    val canvasAspectId = JSONObject().also { it.putFrom(metadata, "render_canvas_aspect_id", item.canvasAspect) }.opt("render_canvas_aspect_id")
    payload.put("render_canvas_aspect", canvasAspectId)
    payload.put("render_canvas_aspect_id", canvasAspectId)
    payload.putFrom(metadata, "render_canvas_aspect_ratio", CanvasAspects.ratioFor(item.canvasAspect))
    payload.put("render_hash", item.renderHash)
    payload.put("render_hash_short", item.renderHashShort)
    payload.putFrom(metadata, "render_color_catalog_id", item.colorCatalogId)
    payload.putFrom(metadata, "render_color_catalog_name")
    payload.putFrom(metadata, "render_color_catalog_sub")
    payload.putFrom(metadata, "render_color_map")
    payload.put("score", runCatching { JSONObject(item.scoreJson) }.getOrElse { JSONObject().put("raw", item.scoreJson) })
    return payload.toString(2)
}

private fun JSONObject.putFrom(source: JSONObject, key: String, fallback: Any? = null) {
    if (source.has(key) && !source.isNull(key)) {
        put(key, source.get(key))
    } else if (fallback != null && fallback != "") {
        put(key, fallback)
    }
}

internal data class SharePayload(
    val uri: Uri,
    val mimeType: String,
    val subject: String,
    val clipLabel: String,
    val chooserTitle: String,
)

/** `inku-<id>-<time>.inku-ddl.json`, the web's name for a DDL export. */
internal suspend fun shareHistoryDdl(context: Context, item: HistoryItemEntity, json: String) {
    val payload = withContext(Dispatchers.IO) {
        val exportDir = exportCacheDir(context)
        val stamp = java.text.SimpleDateFormat("yyyyMMdd-HHmmss", java.util.Locale.ROOT).format(java.util.Date())
        val file = File(exportDir, "inku-${item.id}-$stamp.inku-ddl.json")
        file.writeText(json, Charsets.UTF_8)
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
        SharePayload(uri, "application/json", "inku DDL ${item.renderHashShort}", file.name, "Export inku DDL")
    }
    launchShareIntent(context, payload)
}

internal suspend fun shareHistorySvg(
    context: Context,
    item: HistoryItemEntity,
    profile: String,
    svg: String,
    watermarkSettings: WatermarkSettings = WatermarkSettings(),
) {
    val payload = withContext(Dispatchers.IO) { buildHistorySvgPayload(context, item, profile, svg, watermarkSettings) }
    launchShareIntent(context, payload)
}

internal suspend fun shareHistoryPng(
    context: Context,
    item: HistoryItemEntity,
    targetHeight: Int,
    watermarkSettings: WatermarkSettings = WatermarkSettings(),
) {
    val payload = withContext(Dispatchers.IO) { buildHistoryPngPayload(context, item, targetHeight, watermarkSettings) }
    launchShareIntent(context, payload)
}

private fun buildHistorySvgPayload(
    context: Context,
    item: HistoryItemEntity,
    profile: String,
    svg: String,
    watermarkSettings: WatermarkSettings = WatermarkSettings(),
): SharePayload {
    val normalizedProfile = profile.takeIf { it in setOf("display", "editable", "compat", "live") } ?: "display"
    val watermarkedSvg = WatermarkCore.applySvg(
        svg,
        settings = watermarkSettings,
        context = WatermarkContext.fromItem(item, "svg"),
        allowVisible = true,
    )
    val exportDir = exportCacheDir(context)
    val ext = if (normalizedProfile == "display") "svg" else "$normalizedProfile.svg"
    val file = File(exportDir, "inku-${item.renderHashShort}.$ext")
    file.writeText(watermarkedSvg, Charsets.UTF_8)
    val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
    return SharePayload(uri, "image/svg+xml", "inku ${item.renderHashShort}", file.name, "Export inku SVG")
}

internal fun buildHistoryPngPayload(
    context: Context,
    item: HistoryItemEntity,
    targetHeight: Int,
    watermarkSettings: WatermarkSettings = WatermarkSettings(),
    exportKind: String = "png",
): SharePayload {
    // Refused before drawing: a height out of range, or a paper too wide for
    // the raster crate, says so instead of coming out at another size.
    val size = PngExportSize.of(targetHeight, app.inku.mobile.data.model.canvasRatioForExport(item.canvasAspect))
    val wmContext = WatermarkContext.fromItem(item, exportKind)
    val sourceSvg = if (watermarkSettings.enabled && watermarkSettings.visible) {
        WatermarkCore.applySvg(
            item.displaySvg,
            settings = watermarkSettings,
            context = wmContext,
            allowVisible = true,
        )
    } else {
        item.displaySvg
    }
    val png = if (watermarkSettings.enabled && watermarkSettings.visible) {
        val font = ensureShareCardFont(context)
        val raw = RustArtworkRasterizer().rasterizeRawWithFonts(
            sourceSvg,
            fontPaths = listOf(font.absolutePath),
            targetHeight = size.height,
        )
        raw.toPngBytes()
    } else {
        val bitmap = RustArtworkRasterizer().rasterize(sourceSvg, targetHeight = size.height)
        try {
            ByteArrayOutputStream().use { out ->
                if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)) {
                    throw IllegalStateException()
                }
                out.toByteArray()
            }
        } finally {
            bitmap.recycle()
        }
    }
    // The work's own creation time in the device's zone, as web stamps its
    // generation time (`download.ts`), not the time it was shared.
    val dated = PngCaptureDate.stamp(png, item.createdAt, ZoneId.systemDefault())
    val stamped = WatermarkCore.applyPng(dated, settings = watermarkSettings, context = wmContext)
    val exportDir = exportCacheDir(context)
    val file = File(exportDir, "inku-${item.renderHashShort}-${size.height}.png")
    try {
        file.writeBytes(stamped)
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
        return SharePayload(uri, "image/png", "inku ${item.renderHashShort}", file.name, "Export inku PNG")
    } catch (error: Throwable) {
        file.delete()
        throw error
    }
}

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

private fun filterHistoryItems(history: List<HistoryListItem>, state: InkuUiState): List<HistoryListItem> {
    val plan = app.inku.mobile.data.db.LibrarySearchPlan.forQuery(state.historySearchQuery)
    return history.filter { item ->
        (!state.historyStarredOnly || item.starred) &&
            plan.matches(item)
    }
}

@Composable
private fun HistoryGridTile(
    item: HistoryListItem,
    lineageHistoryId: String?,
    viewModel: InkuViewModel,
    selected: Boolean,
    onSelect: () -> Unit,
    onToggleStar: () -> Unit,
    onOpenLineage: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Card(
        modifier = modifier
            // A tap opens the work; the star is the badge's alone. A long
            // press used to toggle it too, unseen, while scrolling (2026-10-18,
            // the author).
            .clickable(onClick = onSelect)
            .border(Dimens.hairline, if (selected) MaterialTheme.colorScheme.primary else LocalInkuColors.current.cardHairline, RoundedCornerShape(0.dp)),
        shape = RoundedCornerShape(0.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
            Box {
                HistoryArtworkPreview(item, modifier = Modifier.fillMaxWidth().aspectRatio(1f))
                if (selected) {
                    Box(
                        modifier = Modifier
                            .width(Dimens.radiusCard)
                            .height(Dimens.radiusCard)
                            .background(MaterialTheme.colorScheme.primary, RoundedCornerShape(bottomEnd = Dimens.radiusCard)),
                    )
                }
                HistoryBadge(
                    text = S.libraryStarred,
                    icon = historyGridStarIcon(item.starred),
                    selected = item.starred,
                    onClick = onToggleStar,
                    modifier = Modifier.align(Alignment.TopEnd).padding(Dimens.spaceXs).semantics { this.selected = item.starred },
                )
            }
            Row(modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM), verticalAlignment = Alignment.CenterVertically) {
                Text(historyTitle(item), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurface, minLines = 2, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.fillMaxWidth())
            }
            val entry = rememberLineageEntryText(lineageHistoryId, viewModel)
            LineageEntryTooltip(entry.tooltip) {
                TextButton(onClick = onOpenLineage, modifier = Modifier.fillMaxWidth().testTag(WORK_LINEAGE_ENTRY_TAG)) {
                    Text(entry.label)
                }
            }
        }
    }
}

@Composable
private fun HistoryBadge(
    text: String,
    selected: Boolean = false,
    onClick: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    /** Drawn in place of [text], which stays its name for a screen reader. */
    icon: String? = null,
) {
    val base = modifier
        .size(Dimens.badgeSize)
        .minimumInteractiveComponentSize()
        .background(
            if (selected) MaterialTheme.colorScheme.secondary else LocalInkuColors.current.historyBadgeSurface,
            RoundedCornerShape(100),
        )
    Box(
        modifier = onClick?.let { base.clickable(onClick = it) } ?: base,
        contentAlignment = Alignment.Center,
    ) {
        val color = if (selected) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface
        if (icon != null) {
            InkuIcon(icon, contentDescription = text, tint = color)
        } else {
            Text(
                text,
                style = MaterialTheme.typography.labelSmall,
                color = color,
                maxLines = 1,
            )
        }
    }
}

@Composable
internal fun historyTitle(item: HistoryListItem): String {
    val original = item.originalInput.trim()
    if (original.isNotBlank() && !original.startsWith("{") && !original.startsWith("[")) {
        return original
    }
    val normalized = item.normalizedDdl.orEmpty().trim()
    if (normalized.isNotBlank() && !normalized.startsWith("{") && !normalized.startsWith("[")) {
        return normalized
    }
    return S.drawFromDdl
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

/** Swift `newDDLHeading`, Web `newDdlAction`: beside the instructions' heading, on the description tab. */
@Composable
private fun DdlNewEntry(state: InkuUiState, viewModel: InkuViewModel) {
    InkuTooltip(S.tooltipDdlNew) {
        TextButton(onClick = viewModel::openDdlNew, enabled = !state.ddlNewBlocked()) {
            IconBeside("btn-ddl-new") { Text(S.ddlNewButton) }
        }
    }
}

/**
 * The instructions' heading's actions, kept together at the right end of
 * whatever room [modifier] gives them. Not a full-width row of its own: one
 * would always push the actions under the heading.
 */
@Composable
private fun DdlActionRow(state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM, Alignment.End),
    ) {
        if (state.ddlNewAvailable()) DdlNewEntry(state, viewModel)
        MiniPill(S.saijiki, selected = state.saijikiOpen, onClick = viewModel::toggleSaijiki)
    }
}

@Composable
private fun PipelineStatusSection(state: InkuUiState, viewModel: InkuViewModel) {
    val status = pipelineStatusPresentation(state, S)
    state.message?.takeIf { it.isNotBlank() && it != status.attentionText &&
        !(state.pipelineView?.patchProposal != null && it == S.pipelineProposal) }?.let { message ->
        Text(message, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelSmall)
    }
    PipelineStatusPanel(state, viewModel)
}

@Composable
private fun PipelineStatusPanel(state: InkuUiState, viewModel: InkuViewModel) {
    val view = state.pipelineView
    val proposal = view?.patchProposal
    val completionDetails = holeCompletionDetails(view)
    val savedCurrentRevision = savedPipelineRevision(state)
    val status = pipelineStatusPresentation(state, S)
    status.attentionText?.let { attention ->
        Text(attention, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelSmall)
    }
    if (view?.interruptedSend == true) {
        TextButton(onClick = viewModel::stopDrawing, enabled = !state.isDrawing) { Text(S.cancel) }
    }
    if (proposal != null) {
        Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(Dimens.radiusCard)) {
            Column(Modifier.fillMaxWidth().padding(Dimens.spaceM), verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                Text(S.pipelineProposal, style = MaterialTheme.typography.titleSmall)
                Text(S.pipelineOriginalDdl, style = MaterialTheme.typography.labelSmall)
                RangeDdlText(view.visibleDdl.orEmpty(), preview = { bounds ->
                    state.selectedHistory?.let { RangeArtworkPreview(it, bounds) }
                })
                Text(S.pipelineProposedDdl, style = MaterialTheme.typography.labelSmall)
                RangeDdlText(proposal.candidateDdl, preview = { bounds ->
                    state.selectedHistory?.let { RangeArtworkPreview(it, bounds) }
                })
                if (proposal.unreadWordsNotKept.isNotEmpty()) {
                    Text(S.pipelineUnreadNotKeptTitle, style = MaterialTheme.typography.labelMedium)
                    Text(S.pipelineUnreadNotKeptHint, style = MaterialTheme.typography.bodySmall)
                    Text(
                        proposal.unreadWordsNotKept.joinToString(if (state.uiLanguage.isEnglish) ", " else "、"),
                        style = MaterialTheme.typography.bodySmall,
                        fontFamily = FontFamily.Monospace,
                    )
                }
                HoleCompletionReasons(completionDetails)
                WrapRow {
                    TextButton(onClick = viewModel::approvePipelinePatch, enabled = !state.isDrawing) { Text(S.pipelineApprove) }
                    TextButton(onClick = viewModel::declinePipelinePatch, enabled = !state.isDrawing) { Text(S.pipelineDecline) }
                }
            }
        }
    } else if (status.canResume) {
        TextButton(onClick = viewModel::resumePipeline, enabled = !state.isDrawing) { Text(S.pipelineResume) }
    }
    if (proposal == null) HoleCompletionReasons(completionDetails)
    val diagnostics = remember(view?.deliveryJson, state.selectedHistory?.renderMetadataJson) {
        runCatching {
            view?.deliveryJson?.let(::JSONObject)
                ?: state.selectedHistory?.renderMetadataJson?.let(::JSONObject)?.optJSONObject("pipeline_diagnostics")
        }.getOrNull()
    }
    // Plugin reasons are computed when the work is saved; they describe the
    // live view only while it still shows that saved revision.
    val pluginReasons = remember(state.selectedHistory?.renderMetadataJson) {
        runCatching {
            PluginDiagnostic.listFrom(
                state.selectedHistory?.renderMetadataJson?.let(::JSONObject)?.optJSONObject("pipeline_diagnostics"),
            )
        }.getOrDefault(emptyList())
    }.takeIf { view == null || savedCurrentRevision }.orEmpty()
    // What the render core drew around on the work on screen. Read off the
    // saved drawing's metadata, so a replayed work shows its own too.
    val renderWarnings = remember(state.selectedHistory?.renderMetadataJson) {
        runCatching {
            RenderWarning.listFrom(state.selectedHistory?.renderMetadataJson?.let(::JSONObject))
        }.getOrDefault(emptyList())
    }.takeIf { view == null || savedCurrentRevision }.orEmpty()
    app.inku.mobile.pipeline.renderNoticeKindsFor(renderWarnings)
        .mapNotNull { S.pipelineRenderNotice(it) }.forEach { notice ->
        Text(notice, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
    }
    var diagnosticsHeadingShown = false
    if (diagnostics != null) {
        val issueKeys = listOf("upstream_diagnostics", "downstream_diagnostics", "resource_omissions", "relation_omissions")
        val issues = issueKeys.flatMap { key ->
            val array = diagnostics.optJSONArray(key)
            (0 until (array?.length() ?: 0)).mapNotNull { array?.optJSONObject(it) }
        }
        if (issues.isNotEmpty()) {
            Text(S.pipelineDiagnostics, style = MaterialTheme.typography.labelMedium)
            diagnosticsHeadingShown = true
            val resources = diagnostics.optJSONArray("resource_omissions")
            val omissions = (0 until (resources?.length() ?: 0)).count { index ->
                resources?.optJSONObject(index)?.optJSONObject("partial_execution") == null
            } + (diagnostics.optJSONArray("relation_omissions")?.length() ?: 0)
            if (omissions > 0) Text(S.pipelineOmissions(omissions), style = MaterialTheme.typography.bodySmall)
            issues.forEach { issue ->
                val partial = issue.optJSONObject("partial_execution")
                if (partial != null) {
                    Text(
                        S.pipelinePartialExecution(
                            partial.optInt("requested_count"),
                            partial.optInt("executed_count"),
                        ),
                        style = MaterialTheme.typography.bodySmall,
                    )
                } else {
                    val span = issue.optJSONObject("span")
                    val plugin = pluginReasons.firstOrNull {
                        span != null && it.startByte == span.optInt("start_byte", -2) && it.endByte == span.optInt("end_byte", -2)
                    }
                    if (plugin != null) {
                        Text(S.pipelinePluginDiagnostic(plugin.reason, plugin.name, plugin.suggestion), style = MaterialTheme.typography.bodySmall)
                    } else {
                        val reason = issue.optJSONObject("reason")?.optString("type")?.takeIf { it.isNotBlank() }
                            ?: issue.optString("reason").ifBlank { issue.optString("issue_id") }
                        if (reason.isNotBlank()) Text(S.pipelineDiagnostic(reason), style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
        }
    }
    if (renderWarnings.isNotEmpty()) {
        if (!diagnosticsHeadingShown) Text(S.pipelineDiagnostics, style = MaterialTheme.typography.labelMedium)
        renderWarnings.forEach { warning ->
            Text(
                S.pipelineRenderWarning(warning.kind, warning.name),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.error,
            )
        }
    }
}

@Composable
private fun HoleCompletionReasons(results: List<HoleCompletionResult>) {
    if (results.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        Text(S.pipelineUncompletedHoles, style = MaterialTheme.typography.labelMedium)
        results.forEach { result ->
            Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                if (result.source.isNotEmpty()) Text(result.source, style = MaterialTheme.typography.bodySmall)
                Text(
                    S.pipelineHoleCompletionReason(result.reason.orEmpty()),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

internal fun placementFailureText(error: Throwable, strings: InkuStrings): String {
    val fallback = placementText("error", strings.code == "ja")
    return app.inku.mobile.ui.i18n.messageFor(error, strings, fallback).ifBlank { fallback }
}

private class PlacementPreview(val paper: PlacementPaperState, val editor: PlacementEditor?, val failure: String?) {
    fun submission(state: InkuUiState) = editor?.let { PlacementSubmission(it.source, state.placementDraft, pending = it.pending) }

    @Composable fun Notice(state: InkuUiState) {
        val message = failure ?: placementText("error", S.code == "ja").takeIf { paper.error }
        message?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        PlacementNotice(editor?.pending ?: 0, S.code == "ja", selectedModelLabel(state))
    }
}

private val LocalPlacement = compositionLocalOf<PlacementPreview> { error("Missing placement preview") }

@Composable
private fun rememberPlacementPreview(state: InkuUiState, viewModel: InkuViewModel): PlacementPreview {
    val paper = remember(state.selectedHistory?.id, state.lineageDetached) { PlacementPaperState() }
    val key = listOf(state.ddl, state.selectedHistory?.id, state.pipelineView?.executionId, state.pipelineView?.sequence,
        state.placementDraft, state.lineageDetached, state.selectedCanvasAspect, state.selectedCatalogId,
        state.selectedModelId, state.selectedStage2ModelId, state.importedPlugins, state.pluginPackagesRevision,
        state.uiLanguage)
    var preview by remember(key) { mutableStateOf(PlacementPreview(paper, null, null)) }
    LaunchedEffect(key, state.ddlEditorOpen, state.confirmDdlOverwrite) {
        if ((state.ddlEditorOpen && !state.confirmDdlOverwrite) || !DdlSource.hasBody(state.ddl)) return@LaunchedEffect
        kotlinx.coroutines.delay(140)
        preview = try {
            PlacementPreview(paper, viewModel.placementEditor(state.ddl, false, state.placementDraft), null)
        } catch (cancelled: kotlinx.coroutines.CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            PlacementPreview(paper, null, placementFailureText(error, stringsFor(state.uiLanguage)))
        }
    }
    return preview
}

@Composable
private fun DdlPreviewBox(state: InkuUiState, viewModel: InkuViewModel, placement: PlacementEditor?, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .background(LocalInkuColors.current.inputWellSurface, RoundedCornerShape(Dimens.radiusCard))
            .border(Dimens.hairline, MaterialTheme.colorScheme.outline, RoundedCornerShape(Dimens.radiusCard))
            .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
    ) {
        if (state.ddl.isBlank()) {
            Text(S.awaitingInterpretation, color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.fillMaxWidth().heightIn(min = Dimens.panelMinHeight).clickable(onClick = viewModel::openDdlEditor))
        } else {
            RangeDdlText(
                source = state.ddl,
                placement = placement,
                workKey = state.selectedHistory?.id,
                failed = LocalPlacement.current.failure != null,
                onRecord = viewModel::setPlacementDraft,
                onEditSource = viewModel::setDdl,
                onOpenEditor = viewModel::openDdlEditor,
                enabled = !state.isRunning,
                modifier = Modifier.fillMaxWidth().heightIn(min = Dimens.panelMinHeight),
                style = MaterialTheme.typography.bodySmall.copy(
                    color = MaterialTheme.colorScheme.onSurface,
                    lineHeight = TypeScale.denseLineHeight * LocalUiTextScale.current,
                ),
                preview = { bounds ->
                    state.selectedHistory?.let { item ->
                        RangeArtworkPreview(item, bounds)
                    }
                },
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DenseMultilineInput(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    minLines: Int,
    maxLines: Int,
    enabled: Boolean = true,
    // The screen, not the field, decides what follows the keyboard, so the
    // focus has to leave the field.
    onFocusChanged: (Boolean) -> Unit = {},
) {
    val bringIntoViewRequester = remember { BringIntoViewRequester() }
    val scope = rememberCoroutineScope()
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        enabled = enabled,
        modifier = modifier
            .bringIntoViewRequester(bringIntoViewRequester)
            .onFocusChanged { focusState ->
                onFocusChanged(focusState.isFocused)
                if (focusState.isFocused) {
                    scope.launchImeBringIntoViewGuard(bringIntoViewRequester)
                }
            }
            .background(LocalInkuColors.current.inputWellSurface, RoundedCornerShape(Dimens.radiusCard))
            .border(Dimens.hairline, MaterialTheme.colorScheme.outline, RoundedCornerShape(Dimens.radiusCard))
            .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
        textStyle = MaterialTheme.typography.bodyLarge.copy(
            color = MaterialTheme.colorScheme.onSurface,
            lineHeight = TypeScale.editorLineHeight * LocalUiTextScale.current,
        ),
        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
        minLines = minLines,
        maxLines = maxLines,
    )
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

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DenseSingleLineInput(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
) {
    val bringIntoViewRequester = remember { BringIntoViewRequester() }
    val scope = rememberCoroutineScope()
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier
            .bringIntoViewRequester(bringIntoViewRequester)
            .onFocusChanged { focusState ->
                if (focusState.isFocused) {
                    scope.launchImeBringIntoViewGuard(bringIntoViewRequester)
                }
            }
            .background(LocalInkuColors.current.inputWellSurface, RoundedCornerShape(Dimens.radiusCard))
            .border(Dimens.hairline, MaterialTheme.colorScheme.outline, RoundedCornerShape(Dimens.radiusCard))
            .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
        textStyle = MaterialTheme.typography.bodySmall.copy(color = MaterialTheme.colorScheme.onSurface),
        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
        singleLine = true,
        decorationBox = { innerTextField ->
            Box {
                if (value.isBlank()) {
                    Text(placeholder, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                innerTextField()
            }
        },
    )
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
private fun MetaPanel(
    state: InkuUiState,
    catalogIdOverride: String? = null,
    canvasAspectOverride: String? = null,
) {
    val catalogId = catalogIdOverride ?: state.selectedCatalogId
    val catalogName = if (catalogId == CatalogSelection.AUTO_ID) S.colorCatalogAuto else ColorCatalogs.get(catalogId).name
    val canvasAspect = canvasLabelFor(canvasAspectOverride ?: state.selectedCanvasAspect)
    Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(Dimens.radiusCard), modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(Dimens.spaceL), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
            Text(S.llmSummaryDot(selectedModelLabel(state)), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text("Color · $catalogName   Canvas · $canvasAspect", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            state.message?.let {
                Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
            }
        }
    }
}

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

private fun BoxScope.presentationCaptionPlacement(screenWidth: Dp): Modifier =
    Modifier.align(Alignment.BottomCenter)
        .width(screenWidth * 0.92f)
        .padding(bottom = Dimens.presentationCaptionBottomInset)

@Composable
private fun PresentationCaption(text: String, rotation: DeviceRotation, modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = PresentationCaptionScrim,
        tonalElevation = 0.dp,
    ) {
        Text(
            text,
            modifier = Modifier.heightIn(max = Dimens.presentationCaptionMaxHeight).verticalScroll(rememberScrollState()).padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
            color = PresentationCaptionInk,
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun PresentationControls(
    counter: String,
    // The magnification reads here, where the magnifying is done. It used to be
    // three pills over the small canvas on the compose screen, which was the one
    // place zoom was not wanted.
    zoomPercent: Int,
    onResetZoom: () -> Unit,
    starred: Boolean,
    canGoOlder: Boolean,
    canGoLatest: Boolean,
    canGoNewer: Boolean,
    canToggleStar: Boolean,
    captionEnabled: Boolean,
    captionVisible: Boolean,
    onGoOlder: () -> Unit,
    onGoLatest: () -> Unit,
    onGoNewer: () -> Unit,
    onToggleStar: () -> Unit,
    canEdit: Boolean,
    onEdit: () -> Unit,
    canOpenLineage: Boolean,
    lineageHistoryId: String?,
    viewModel: InkuViewModel,
    onOpenLineage: () -> Unit,
    onToggleCaption: () -> Unit,
    onClose: () -> Unit,
    // A work opened from Works is seen only here, so getting a file of it and
    // reading how it was made have to be reachable from here as well.
    onExport: (() -> Unit)? = null,
    onGenerationInfo: (() -> Unit)? = null,
    ddl3dLabel: String? = null,
    onToggle3d: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    var menuOpen by remember { mutableStateOf(false) }
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(100),
        color = PresentationControlsSurface,
        border = BorderStroke(Dimens.hairline, PresentationControlOutline),
        tonalElevation = 0.dp,
        shadowElevation = Dimens.spaceM,
    ) {
        Row(
            modifier = Modifier.padding(Dimens.spaceM),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PresentationControlButton(S.close, icon = "btn-close", onClick = onClose)
            // ‹ is the newer work, as the swipe to the right is and as web's
            // left-hand button is (CanvasPanel.svelte `nav-left`).
            PresentationControlButton(S.canvasNavNewer, icon = "nav-chevron-left", enabled = canGoNewer, onClick = onGoNewer)
            // The counter's share is what the six buttons leave (about 41 dp:
            // each 32 dp button takes a 48 dp touch target), and "39 / 371" at a
            // 1.15 font scale is wider. It broke after the slash, a thin space
            // broke the same way, and autoSize did not shrink it on the device.
            // So the text is measured and set smaller just enough to fit, with
            // spaces that do not break.
            BoxWithConstraints(modifier = Modifier.weight(1f), contentAlignment = Alignment.Center) {
                val measurer = rememberTextMeasurer()
                val base = MaterialTheme.typography.labelSmall
                val text = counter.replace(" / ", "\u202F/\u202F")
                val available = constraints.maxWidth
                val style = remember(text, available, base) {
                    val width = measurer.measure(text, base, softWrap = false, maxLines = 1).size.width
                    if (width <= available || width == 0) base else base.copy(fontSize = base.fontSize * (available * 0.96f / width))
                }
                Text(text, color = PresentationControlLabelMuted, style = style, textAlign = TextAlign.Center, maxLines = 1, softWrap = false)
            }
            PresentationControlButton(S.canvasNavOlder, icon = "nav-chevron-right", enabled = canGoOlder, onClick = onGoOlder)
            PresentationControlButton(S.description, icon = "btn-caption", selected = captionVisible, enabled = captionEnabled, onClick = onToggleCaption)
            ddl3dLabel?.let { PresentationControlButton(it, selected = it == "2D", onClick = onToggle3d) }
            Box {
                PresentationControlButton(S.libraryMenuDescription, icon = "btn-more", onClick = { menuOpen = true })
                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                    if (canOpenLineage) {
                        val entry = rememberLineageEntryText(lineageHistoryId.takeIf { menuOpen }, viewModel)
                        LineageEntryTooltip(entry.tooltip) {
                            DropdownMenuItem(
                                text = { Text(entry.label) },
                                leadingIcon = { InkuIconSlot(null) },
                                modifier = Modifier.testTag(WORK_LINEAGE_ENTRY_TAG),
                                onClick = { menuOpen = false; onOpenLineage() },
                            )
                        }
                    }
                    if (canEdit) DropdownMenuItem(text = { Text(S.reviseWork) }, leadingIcon = { InkuIconSlot(null) }, onClick = { menuOpen = false; onEdit() })
                    onExport?.let { open -> DropdownMenuItem(text = { Text(S.exportButton) }, leadingIcon = { InkuIconSlot("btn-export") }, onClick = { menuOpen = false; open() }) }
                    onGenerationInfo?.let { open -> DropdownMenuItem(text = { Text(S.generationInfoTitle) }, leadingIcon = { InkuIconSlot(null) }, onClick = { menuOpen = false; open() }) }
                    DropdownMenuItem(
                        text = { InkuIcon(if (starred) "btn-star-filled" else "btn-star", contentDescription = S.libraryStarred) },
                        leadingIcon = { InkuIconSlot(null) },
                        modifier = Modifier.semantics { selected = starred },
                        enabled = canToggleStar,
                        onClick = { menuOpen = false; onToggleStar() },
                    )
                    DropdownMenuItem(text = { Text(S.latest) }, leadingIcon = { InkuIconSlot(null) }, enabled = canGoLatest, onClick = { menuOpen = false; onGoLatest() })
                    DropdownMenuItem(text = { Text("${zoomPercent}%") }, leadingIcon = { InkuIconSlot(null) }, enabled = zoomPercent != (CANVAS_FIT_ZOOM * 100).toInt(), onClick = { menuOpen = false; onResetZoom() })
                }
            }
        }
    }
}

@Composable
private fun PresentationControlButton(
    text: String,
    enabled: Boolean = true,
    selected: Boolean = false,
    wide: Boolean = false,
    /** Drawn in place of [text], which stays the button's name for a screen reader. */
    icon: String? = null,
    onClick: () -> Unit,
) {
    val shape = if (wide) RoundedCornerShape(100) else RoundedCornerShape(100)
    val background = when {
        selected -> PresentationControlFillSelected
        else -> PresentationControlFillIdle
    }
    val border = when {
        selected && text == "★" -> PresentationStarOutline
        else -> PresentationControlOutline
    }
    Box(
        modifier = Modifier
            .minimumInteractiveComponentSize()
            .then(if (wide) Modifier.widthIn(min = Dimens.buttonHeightLarge) else Modifier.size(Dimens.controlSizeSmall))
            .height(Dimens.controlSizeSmall)
            .background(background, shape)
            .border(Dimens.hairline, border, shape)
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = if (wide) Dimens.spaceL else 0.dp),
        contentAlignment = Alignment.Center,
    ) {
        val color = when {
            !enabled -> PresentationControlLabelDisabled
            selected && text == "★" -> PresentationStarInk
            else -> PresentationControlLabel
        }
        if (icon != null) {
            InkuIcon(icon, contentDescription = text, tint = color)
        } else {
            Text(
                text,
                color = color,
                style = if (wide) MaterialTheme.typography.labelSmall else MaterialTheme.typography.titleMedium,
                textAlign = TextAlign.Center,
                maxLines = 1,
            )
        }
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

/** A chip for the one destructive entry on a card, drawn apart from the rest. */
@Composable
private fun DangerChipButton(text: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    OutlinedButton(
        onClick = onClick,
        modifier = modifier,
        shape = RoundedCornerShape(100),
        border = BorderStroke(Dimens.hairline, MaterialTheme.colorScheme.error),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
    ) { IconBeside("btn-delete-all") { Text(text, maxLines = 1) } }
}

/** web's confirm dialog: the question, キャンセル and 実行. */
@Composable
internal fun ConfirmDialog(message: String, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        text = { Text(message, style = MaterialTheme.typography.bodyMedium) },
        confirmButton = { TextButton(onClick = onConfirm) { Text(S.confirmRun) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(S.cancel) } },
    )
}

/** What a trash action just did, where it was done; it clears itself. */
@Composable
internal fun WorkNotice(notice: String?, viewModel: InkuViewModel) {
    if (notice == null) return
    LaunchedEffect(notice) {
        delay(CANVAS_MESSAGE_MS)
        viewModel.clearWorkNotice()
    }
    Text(
        notice,
        style = MaterialTheme.typography.labelLarge,
        fontWeight = FontWeight.Medium,
        color = MaterialTheme.colorScheme.error,
    )
}

/**
 * The trash: web's history manager in its trash view, one work at a time.
 * A work comes back with 復元 or goes for good with 完全削除, each asked first
 * (`confirmRestoreMessage`, `confirmPermanentDeleteMessage`).
 */
@Composable
private fun TrashGrid(
    trashed: List<HistoryListItem>,
    gridState: LazyGridState,
    header: @Composable () -> Unit,
    viewModel: InkuViewModel,
) {
    var pendingRestore by remember { mutableStateOf<String?>(null) }
    var pendingDelete by remember { mutableStateOf<String?>(null) }
    LazyVerticalGrid(
        columns = GridCells.Adaptive(Dimens.historyGridMinCellWidth),
        state = gridState,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = Dimens.spaceL, end = Dimens.historyGridHandleClearance, top = Dimens.spaceM, bottom = Dimens.spaceM),
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        verticalArrangement = Arrangement.spacedBy(Dimens.historyGridRowGap),
    ) {
        item(key = "header", span = { GridItemSpan(maxLineSpan) }) { header() }
        if (trashed.isEmpty()) {
            item(key = "empty", span = { GridItemSpan(maxLineSpan) }) {
                Text(
                    S.trashEmpty,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(vertical = Dimens.spaceL),
                )
            }
        }
        gridItems(trashed, key = { it.id }) { item ->
            Card(
                shape = RoundedCornerShape(0.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                modifier = Modifier.border(Dimens.hairline, LocalInkuColors.current.cardHairline, RoundedCornerShape(0.dp)),
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
                    HistoryArtworkPreview(item, modifier = Modifier.fillMaxWidth().aspectRatio(1f))
                    Text(
                        historyTitle(item),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                        minLines = 2,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(horizontal = Dimens.spaceM),
                    )
                    WrapRow(
                        modifier = Modifier.padding(start = Dimens.spaceM, end = Dimens.spaceM, bottom = Dimens.spaceM),
                        horizontal = Dimens.spaceXs,
                        vertical = Dimens.spaceXs,
                    ) {
                        ChipButton(S.restoreWork, modifier = Modifier.testTag(TRASH_RESTORE_TAG), onClick = { pendingRestore = item.id })
                        DangerChipButton(S.deleteForGood, modifier = Modifier.testTag(TRASH_DELETE_TAG), onClick = { pendingDelete = item.id })
                    }
                }
            }
        }
    }
    pendingRestore?.let { id ->
        ConfirmDialog(
            message = S.confirmRestore(1),
            onConfirm = {
                pendingRestore = null
                viewModel.restoreWork(id)
            },
            onDismiss = { pendingRestore = null },
        )
    }
    pendingDelete?.let { id ->
        ConfirmDialog(
            message = S.confirmDeleteForGood(1),
            onConfirm = {
                pendingDelete = null
                viewModel.deleteWorkForGood(id)
            },
            onDismiss = { pendingDelete = null },
        )
    }
}

@Composable
private fun NavButton(destination: BottomNavigationDestination, label: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier
            .semantics {
                if (destination == BottomNavigationDestination.Camera) {
                    role = Role.Button
                } else {
                    this.selected = selected
                    role = Role.Tab
                }
            }
            .clickable(onClick = onClick),
        color = Color.Transparent,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(vertical = Dimens.spaceXs),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Box(
                modifier = Modifier
                    .width(Dimens.navButtonWidth)
                    .height(Dimens.controlSizeSmall),
                contentAlignment = Alignment.Center,
            ) {
                InkuIcon(
                    bottomNavigationIcon(destination),
                    modifier = Modifier.size(Dimens.badgeSize),
                    tint = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Text(
                label,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                color = if (selected) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun DrawingActionButton(
    idleText: String,
    state: InkuUiState,
    onClick: () -> Unit,
    tonal: Boolean = false,
    enabled: Boolean = true,
    modifier: Modifier = Modifier,
    icon: String? = null,
) {
    if (state.isDrawing) return
    if (tonal) {
        SecondaryActionButton(text = idleText, onClick = onClick, enabled = enabled, modifier = modifier, icon = icon)
    } else {
        Button(
            onClick = onClick,
            modifier = modifier.fillMaxWidth().heightIn(min = Dimens.buttonHeightLarge),
            enabled = enabled,
            shape = RoundedCornerShape(Dimens.radiusCard),
            colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.secondary, contentColor = MaterialTheme.colorScheme.onSecondary),
        ) { ButtonLabel(idleText, icon) }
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

/**
 * A one-finger horizontal swipe steps through the history. A gesture with a
 * second finger, or one that turns out vertical, is left to the content; once a
 * swipe fires, the rest of that gesture is consumed. Movement is read in the
 * device's rotation.
 */
internal fun Modifier.historySwipeNavigation(
    enabled: Boolean,
    gestureKey: Any?,
    deviceRotation: DeviceRotation,
    onSwipeRight: () -> Unit,
    onSwipeLeft: () -> Unit,
    onSwipeDown: (() -> Unit)? = null,
    deferToMarks: Boolean = false,
): Modifier {
    if (!enabled) return this
    // The rotation is a key: in presentation the screen stays portrait and only
    // the device turns, and the gesture must read movement in the new rotation.
    return pointerInput(gestureKey, deviceRotation, deferToMarks) {
        awaitPointerEventScope {
            while (true) {
                var pressed = emptyList<PointerInputChange>()
                while (pressed.size != 1) {
                    val downEvent = awaitPointerEvent(PointerEventPass.Initial)
                    pressed = downEvent.changes.filter { it.pressed }
                    if (pressed.size > 1) {
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Initial)
                            if (event.changes.none { it.pressed }) break
                        }
                        pressed = emptyList()
                    }
                }

                // A mark claims its down in the child Main pass. Do not turn its drag
                // into a history swipe, even when the pointer later leaves the mark.
                if (deferToMarks && awaitPointerEvent(PointerEventPass.Main).changes.any { it.isConsumed }) {
                    while (awaitPointerEvent(PointerEventPass.Initial).changes.any { it.pressed }) { }
                    continue
                }
                val pointerId = pressed.first().id
                var total = Offset.Zero
                var triggered = false
                var released = false

                while (!triggered && !released) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    val active = event.changes.filter { it.pressed }
                    if (active.isEmpty()) {
                        released = true
                        break
                    }
                    if (active.size != 1) {
                        break
                    }

                    val change = active.firstOrNull { it.id == pointerId } ?: break
                    total += (change.position - change.previousPosition).asDeviceRelativeOffset(deviceRotation)

                    val horizontal = abs(total.x) >= HISTORY_SWIPE_MIN_DISTANCE_PX &&
                        abs(total.x) >= abs(total.y) * HISTORY_SWIPE_AXIS_LOCK
                    val vertical = abs(total.y) >= HISTORY_SWIPE_MIN_DISTANCE_PX &&
                        abs(total.y) > abs(total.x)

                    if (vertical) {
                        if (onSwipeDown != null && total.y > 0f && abs(total.y) >= abs(total.x) * HISTORY_SWIPE_AXIS_LOCK) {
                            onSwipeDown()
                            change.consume()
                            triggered = true
                        }
                        break
                    }
                    if (horizontal) {
                        if (total.x > 0f) onSwipeRight() else onSwipeLeft()
                        change.consume()
                        triggered = true
                    }
                }

                if (!released) {
                    do {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        if (triggered) {
                            event.changes.forEach { change ->
                                if (change.pressed) change.consume()
                            }
                        }
                    } while (event.changes.any { it.pressed })
                }
            }
        }
    }
}

private fun Offset.asDeviceRelativeOffset(rotation: DeviceRotation): Offset {
    return when (rotation) {
        DeviceRotation.Portrait -> this
        DeviceRotation.LandscapeLeft -> Offset(y, -x)
        DeviceRotation.ReversePortrait -> Offset(-x, -y)
        DeviceRotation.LandscapeRight -> Offset(-y, x)
    }
}

internal fun presentationArtworkRotationDegrees(aspectRatio: Float, deviceRotation: DeviceRotation, presentation: Boolean): Int {
    if (!presentation) return 0
    val screenIsPortrait = true
    val artworkIsLandscape = aspectRatio > 1f
    val mustSwapAxes = artworkIsLandscape == screenIsPortrait
    return if (mustSwapAxes) {
        when (deviceRotation) {
            DeviceRotation.ReversePortrait,
            DeviceRotation.LandscapeRight -> 270
            else -> 90
        }
    } else {
        when (deviceRotation) {
            DeviceRotation.ReversePortrait -> 180
            else -> 0
        }
    }
}

private fun Int.floorMod360(): Int = ((this % 360) + 360) % 360

private fun Int.swapsAxes(): Boolean = floorMod360() == 90 || floorMod360() == 270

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
private fun RangeArtworkPreview(item: HistoryItemEntity, bounds: DdlRangeBounds?) {
    ArtworkPreview(item, rangeBounds = bounds, fitArtwork = true,
        modifier = Modifier.fillMaxWidth().height(Dimens.heroPreviewMaxHeight))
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

@Composable
private fun CanvasPlaceholderPreview(modifier: Modifier = Modifier) {
    val palette = LocalInkuColors.current
    Canvas(modifier = modifier.background(palette.serverCanvasBox)) {
        drawRect(ServerCanvasPaperColor)
        val w = size.width
        val h = size.height
        val unit = minOf(w, h)
        val lineA = Path().apply {
            moveTo(w * 0.16f, h * 0.67f)
            cubicTo(w * 0.26f, h * 0.52f, w * 0.35f, h * 0.78f, w * 0.46f, h * 0.61f)
            cubicTo(w * 0.57f, h * 0.44f, w * 0.65f, h * 0.40f, w * 0.83f, h * 0.58f)
        }
        drawPath(
            path = lineA,
            color = palette.canvasSketchInkLight.copy(alpha = 0.72f),
            style = Stroke(width = unit * 0.007f, cap = StrokeCap.Round),
        )
        val lineB = Path().apply {
            moveTo(w * 0.17f, h * 0.38f)
            cubicTo(w * 0.26f, h * 0.32f, w * 0.33f, h * 0.42f, w * 0.41f, h * 0.37f)
            cubicTo(w * 0.49f, h * 0.32f, w * 0.56f, h * 0.22f, w * 0.66f, h * 0.28f)
            cubicTo(w * 0.73f, h * 0.32f, w * 0.78f, h * 0.39f, w * 0.85f, h * 0.36f)
        }
        drawPath(
            path = lineB,
            color = palette.canvasSketchInkMid.copy(alpha = 0.72f),
            style = Stroke(
                width = unit * 0.004f,
                cap = StrokeCap.Round,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(unit * 0.018f, unit * 0.018f)),
            ),
        )
        val shapeStroke = Stroke(width = unit * 0.006f, cap = StrokeCap.Round, join = StrokeJoin.Round)
        drawCircle(
            color = palette.canvasSketchInkStrong.copy(alpha = 0.72f),
            radius = unit * 0.055f,
            center = Offset(w * 0.33f, h * 0.53f),
            style = shapeStroke,
        )
        drawRect(
            color = palette.canvasSketchInkStrong.copy(alpha = 0.72f),
            topLeft = Offset(w * 0.63f, h * 0.48f),
            size = Size(w * 0.09f, h * 0.11f),
            style = shapeStroke,
        )
        val triangle = Path().apply {
            moveTo(w * 0.49f, h * 0.40f)
            lineTo(w * 0.54f, h * 0.57f)
            lineTo(w * 0.44f, h * 0.57f)
            close()
        }
        drawPath(
            path = triangle,
            color = palette.canvasSketchInkStrong.copy(alpha = 0.72f),
            style = shapeStroke,
        )
    }
}

@Composable
internal fun HistoryArtworkPreview(item: HistoryListItem, modifier: Modifier = Modifier) {
    ArtworkThumbnail(item.id, item.renderHash, item.thumbnailPath, modifier)
}

/** The saved thumbnail of one work, by the three values the cache needs. */
@Composable
internal fun ArtworkThumbnail(
    id: String,
    renderHash: String?,
    thumbnailPath: String?,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val thumbnail by produceState<ImageBitmap?>(initialValue = null, id, renderHash, thumbnailPath) {
        value = HistoryThumbnailCache.get(context, renderHash ?: id, thumbnailPath)
    }
    Surface(color = Color.White, shape = RoundedCornerShape(0.dp), modifier = modifier) {
        val image = thumbnail
        if (image != null) {
            Image(
                bitmap = image,
                contentDescription = null,
                modifier = Modifier.fillMaxSize(),
                contentScale = ContentScale.Fit,
            )
        } else {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawRect(Color.White)
            }
        }
    }
}

internal fun parseColor(value: String): Color {
    return Color(android.graphics.Color.parseColor(value))
}

private fun presentationBackgroundForSvg(svgText: String): Color {
    val imageBackground = firstSvgFillColor(svgText) ?: return PresentationDarkBackground
    val red = imageBackground.red
    val green = imageBackground.green
    val blue = imageBackground.blue
    val luminance = (0.2126f * red) + (0.7152f * green) + (0.0722f * blue)
    val spread = maxOf(red, green, blue) - minOf(red, green, blue)
    return when {
        luminance >= 0.92f && spread <= 0.08f -> PresentationDarkBackground
        luminance <= 0.08f && spread <= 0.08f -> PresentationLightBackground
        luminance >= 0.5f -> PresentationDarkBackground
        else -> PresentationLightBackground
    }
}

private fun firstSvgFillColor(svgText: String): Color? {
    val fill = Regex("""<rect\b[^>]*\bfill=["']([^"']+)["']""")
        .find(svgText)
        ?.groupValues
        ?.getOrNull(1)
        ?.trim()
        ?: return null
    if (fill.equals("none", ignoreCase = true) || fill.startsWith("url(", ignoreCase = true)) return null
    return runCatching { parseColor(fill) }.getOrNull()
}

internal fun canvasAspectRatio(id: String): Float {
    return CanvasAspects.ratioFor(id).toFloat().takeIf { it > 0f } ?: 1f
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
 * The width the work asks to be drawn at, in its own units.
 *
 * The same two regexes [svgAspectRatio] reads, in the same order: the viewBox
 * is authoritative, and a bare `width=` is the fallback for anything that has
 * no viewBox.
 */
private fun svgIntrinsicWidth(svgText: String): Float? {
    SvgViewBoxRegex.find(svgText)?.groupValues?.getOrNull(1)?.toFloatOrNull()?.let { width ->
        if (width > 0f) return width
    }
    return SvgWidthRegex.find(svgText)?.groupValues?.getOrNull(1)?.toFloatOrNull()?.takeIf { it > 0f }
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

/**
 * The instructions' heading, named by the language they are read in, as the
 * web's `ddlLabelIn`: plain label text, not a pill that looks pressable (the
 * author's ruling), with the web's explanation on a long press.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DdlHeading(lang: String) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(S.tooltipDdlLang) } },
        state = rememberTooltipState(),
        enableUserInput = LocalShowTooltips.current,
    ) {
        CompactLabel(S.ddlLabelIn(lang), icon = "label-ddl")
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun LineageEntryTooltip(text: String, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(text) } },
        state = rememberTooltipState(),
        enableUserInput = LocalShowTooltips.current,
        content = content,
    )
}

@Composable
internal fun rememberLineageEntryText(historyId: String?, viewModel: InkuViewModel): LineageEntryText {
    var generations by remember(historyId, viewModel) { mutableStateOf<WorkLineageGenerations?>(null) }
    LaunchedEffect(historyId, viewModel) {
        if (historyId == null) return@LaunchedEffect
        try {
            generations = viewModel.loadWorkLineageGenerations(historyId)
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            android.util.Log.w("InkuLineage", "Unable to read work lineage generations", error)
        }
    }
    return lineageEntryText(S, historyId != null, generations == null, generations?.maximum, generations?.current)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ProvenanceTooltipTarget(
    tooltipText: String,
    contentLabel: String,
    onContentClick: () -> Unit = {},
) {
    val state = rememberTooltipState()
    TooltipBox(
        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = {
            PlainTooltip {
                Text(tooltipText)
            }
        },
        state = state,
        enableUserInput = LocalShowTooltips.current,
    ) {
        MiniPill(text = contentLabel, onClick = onContentClick)
    }
}

@Composable
internal fun UiModeContainer(
    uiMode: String,
    modifier: Modifier = Modifier,
    fullContent: @Composable () -> Unit = { Text(S.uiModeFullLong) },
    simpleContent: @Composable () -> Unit = { Text(S.uiModeSimpleLong) },
) {
    Box(modifier = modifier) {
        if (uiMode == "simple") {
            simpleContent()
        } else {
            fullContent()
        }
    }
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

/** A DDL file is text; four MiB bounds an export with its definitions. */
private suspend fun readDdlImportText(context: Context, uri: android.net.Uri): String = withContext(Dispatchers.IO) {
    val maxBytes = 4 * 1024 * 1024
    val bytes = context.contentResolver.openInputStream(uri)?.use { input ->
        val buffer = java.io.ByteArrayOutputStream()
        val chunk = ByteArray(8192)
        while (true) {
            val read = input.read(chunk)
            if (read < 0) break
            require(buffer.size() + read <= maxBytes) { "DDL file is too large" }
            buffer.write(chunk, 0, read)
        }
        buffer.toByteArray()
    } ?: error("DDL file could not be opened")
    bytes.toString(Charsets.UTF_8)
}
