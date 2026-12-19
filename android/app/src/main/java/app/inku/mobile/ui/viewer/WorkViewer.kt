package app.inku.mobile.ui.viewer

import app.inku.mobile.ui.icons.IconBeside
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.icons.InkuIconSlot
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Handler
import android.os.Looper
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.ui.ArtworkDisplayStatus
import app.inku.mobile.ui.ArtworkPreview
import app.inku.mobile.ui.ArtworkPreviewStatus
import app.inku.mobile.ui.CANVAS_FIT_ZOOM
import app.inku.mobile.ui.CANVAS_ZOOM_EPSILON
import app.inku.mobile.ui.CaptionPosition
import app.inku.mobile.ui.ConfirmDialog
import app.inku.mobile.ui.DDL3D_VIEW_MODE_KEY
import app.inku.mobile.ui.Ddl3DCanvas
import app.inku.mobile.ui.DeviceRotation
import app.inku.mobile.ui.ExportSheet
import app.inku.mobile.ui.GenerationInfoSheet
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.LineageEntryTooltip
import app.inku.mobile.ui.PRESENTATION_PREFS_NAME
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.TRASH_DELETE_TAG
import app.inku.mobile.ui.TRASH_RESTORE_TAG
import app.inku.mobile.ui.WORK_LINEAGE_ENTRY_TAG
import app.inku.mobile.ui.buildHistoryPngPayload
import app.inku.mobile.ui.ddl3d.Ddl3DController
import app.inku.mobile.ui.ddl3d.Ddl3DModeStore
import app.inku.mobile.ui.ddl3d.MainThreadDdl3DTimer
import app.inku.mobile.ui.ddl3dRegistration
import app.inku.mobile.ui.historySwipeNavigation
import app.inku.mobile.ui.info.WorkInfoSheet
import app.inku.mobile.ui.home.CompactRunStatusBar
import app.inku.mobile.ui.home.DrawingCompletionBar
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.messageFor
import app.inku.mobile.ui.launchShareIntent
import app.inku.mobile.ui.presentationArtworkRotationDegrees
import app.inku.mobile.ui.rememberLineageEntryText
import app.inku.mobile.ui.shareHistoryDdl
import app.inku.mobile.ui.shareHistoryPng
import app.inku.mobile.ui.shareHistorySvg
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.HeroOverlayHairline
import app.inku.mobile.ui.theme.HeroOverlayInk
import app.inku.mobile.ui.theme.HeroOverlayScrim
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.PresentationCaptionInk
import app.inku.mobile.ui.theme.PresentationCaptionScrim
import app.inku.mobile.ui.theme.PresentationControlLabel
import app.inku.mobile.ui.theme.PresentationControlLabelMuted
import app.inku.mobile.ui.theme.PresentationControlOutline
import app.inku.mobile.ui.theme.PresentationControlsSurface
import app.inku.mobile.ui.theme.PresentationDarkBackground
import app.inku.mobile.ui.theme.PresentationStarInk
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal const val WORK_VIEWER_CLOSE_TAG = "work_viewer_close"
internal const val WORK_VIEWER_MENU_TAG = "work_viewer_menu"
internal const val WORK_VIEWER_STAR_TAG = "work_viewer_star"
internal const val WORK_VIEWER_REFINE_TAG = "work_viewer_refine"
internal const val WORK_VIEWER_SHARE_TAG = "work_viewer_share"

private const val VIEWER_MESSAGE_DURATION_MS = 2400L
private const val QUICK_SHARE_HEIGHT_PX = 2160

private val S: InkuStrings
    @Composable @ReadOnlyComposable get() = LocalStrings.current

internal fun workViewerCanvasRatio(aspect: String?): Float? = try {
    CanvasAspects.ratioFor(aspect).toFloat()
} catch (error: IllegalArgumentException) {
    if (error.message != "unknown_canvas_format") throw error
    null
}

@Composable
internal fun InvalidWorkCanvasMessage(modifier: Modifier = Modifier, onClose: (() -> Unit)? = null) {
    Column(modifier.fillMaxWidth().padding(Dimens.spaceL), horizontalAlignment = Alignment.CenterHorizontally) {
        Text(S.workInvalidCanvas, style = MaterialTheme.typography.bodyMedium,
            color = if (onClose != null) PresentationCaptionInk else MaterialTheme.colorScheme.onSurface)
        if (onClose != null) TextButton(onClick = onClose) { Text(S.close) }
    }
}

internal fun formatVerticalCaption(text: String): String {
    val trimmed = text.trim()
    if (trimmed.isEmpty()) return ""
    return buildString(trimmed.length * 2) {
        trimmed.forEachIndexed { index, ch ->
            if (index > 0 && ch != '\n' && trimmed[index - 1] != '\n') append('\n')
            val mapped = when (ch) {
                'ー' -> '｜'
                '―', '—', '-' -> '｜'
                '（', '(' -> '︵'
                '）', ')' -> '︶'
                '「' -> '﹁'
                '」' -> '﹂'
                '『' -> '﹃'
                '』' -> '﹄'
                '【' -> '︻'
                '】' -> '︼'
                '［', '[' -> '﹇'
                '］', ']' -> '﹈'
                '〜', '~' -> '⌇'
                else -> ch
            }
            append(mapped)
        }
    }
}

@Composable
internal fun WorkViewerScreen(
    state: InkuUiState,
    viewModel: InkuViewModel,
    deviceRotation: DeviceRotation,
    modifier: Modifier = Modifier,
) {
    val item = state.presentationHistory ?: state.selectedHistory
    val ratio = workViewerCanvasRatio(item?.canvasAspect)
    if (ratio == null) {
        Box(modifier.fillMaxSize().background(PresentationDarkBackground), contentAlignment = Alignment.Center) {
            InvalidWorkCanvasMessage(onClose = viewModel::exitCanvasPresentationMode)
        }
        return
    }
    val historyItems by viewModel.historyItems.collectAsState()
    val exportTemplates = state.exportTemplates
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val strings = S

    var chromeVisible by remember(item?.id) { mutableStateOf(true) }
    var menuOpen by remember { mutableStateOf(false) }
    var exportOpen by remember { mutableStateOf(false) }
    var workInfoOpen by remember { mutableStateOf(false) }
    var generationInfoOpen by remember { mutableStateOf(false) }
    var sharingBusy by remember { mutableStateOf(false) }
    var viewerMessage by remember { mutableStateOf<String?>(null) }
    var previewStatus by remember(item?.id) { mutableStateOf(ArtworkPreviewStatus()) }
    var confirmTrash by remember { mutableStateOf(false) }
    var confirmDelete by remember { mutableStateOf(false) }
    var confirmRestore by remember { mutableStateOf(false) }

    val ddl3dRegistered = remember(context) { ddl3dRegistration(context) }
    val ddl3dOffered = ddl3dRegistered != null && item != null
    val show3d = state.canvas3d && ddl3dOffered
    val ddl3dModeStore = remember(context) {
        val prefs = context.getSharedPreferences(PRESENTATION_PREFS_NAME, Context.MODE_PRIVATE)
        object : Ddl3DModeStore {
            override fun read(): String? = prefs.getString(DDL3D_VIEW_MODE_KEY, null)
            override fun write(mode: String) {
                prefs.edit().putString(DDL3D_VIEW_MODE_KEY, mode).apply()
            }
        }
    }
    val ddl3dController = remember(ddl3dModeStore) {
        Ddl3DController(
            timer = MainThreadDdl3DTimer,
            modeStore = ddl3dModeStore,
        )
    }

    val workPackSaver = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        val work = item ?: return@rememberLauncherForActivityResult
        if (uri != null) {
            scope.launch {
                runCatching {
                    val bytes = viewModel.exportWorkPack(work.id)
                    withContext(Dispatchers.IO) {
                        requireNotNull(context.contentResolver.openOutputStream(uri, "w")).use { out ->
                            out.write(bytes)
                        }
                    }
                    viewerMessage = strings.exportDone("work pack", "")
                }.onFailure { error ->
                    if (error is CancellationException) throw error
                    viewerMessage = messageFor(error, strings, strings.exportFailed("work pack"))
                }
            }
        }
    }

    LaunchedEffect(viewerMessage) {
        if (viewerMessage != null) {
            delay(VIEWER_MESSAGE_DURATION_MS)
            viewerMessage = null
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            if (state.canvas3d) viewModel.setCanvas3d(false)
        }
    }

    val captionText = item?.originalInput?.trim().orEmpty()
    val hasCaption = captionText.isNotBlank()
    val presentationIds = state.presentationSequence.takeIf { state.presentationHistory != null && it.isNotEmpty() }
    val historyIndex = item?.let { selected ->
        presentationIds?.indexOf(selected.id) ?: historyItems.indexOfFirst { it.id == selected.id }
    } ?: -1
    val historyTotal = presentationIds?.size ?: historyItems.size
    val counterText = if (historyIndex >= 0 && historyTotal > 0) "${historyIndex + 1} / $historyTotal" else ""
    val canGoLatest = historyIndex > 0
    val canGoOldest = historyIndex >= 0 && historyIndex < historyTotal - 1

    fun copyTextToClipboard(label: String, value: String, toast: String) {
        val manager = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
        manager.setPrimaryClip(ClipData.newPlainText(label, value))
        viewerMessage = toast
    }

    fun copyImageToClipboard(target: HistoryItemEntity) {
        scope.launch {
            runCatching {
                val payload = withContext(Dispatchers.IO) {
                    buildHistoryPngPayload(
                        context,
                        target,
                        state.clipboardImageHeight,
                        state.watermarkSettings,
                        exportKind = "clipboard",
                    )
                }
                val manager = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                    ?: error("Clipboard unavailable")
                manager.setPrimaryClip(ClipData.newUri(context.contentResolver, payload.clipLabel, payload.uri))
                viewerMessage = strings.viewerImageCopied
            }.onFailure { error ->
                if (error is CancellationException) throw error
                viewerMessage = messageFor(error, strings, strings.exportFailed("PNG"))
            }
        }
    }

    fun quickShareImage(target: HistoryItemEntity) {
        if (sharingBusy) return
        scope.launch {
            sharingBusy = true
            try {
                val payload = withContext(Dispatchers.IO) {
                    buildHistoryPngPayload(
                        context,
                        target,
                        QUICK_SHARE_HEIGHT_PX,
                        state.watermarkSettings,
                        exportKind = "png",
                    )
                }
                launchShareIntent(context, payload)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Throwable) {
                viewerMessage = messageFor(error, strings, strings.exportFailed("PNG"))
            } finally {
                sharingBusy = false
            }
        }
    }

    if (confirmTrash && item != null) {
        ConfirmDialog(
            message = strings.confirmTrash(1),
            onConfirm = {
                confirmTrash = false
                viewModel.trashWork(item)
                viewModel.exitCanvasPresentationMode()
            },
            onDismiss = { confirmTrash = false },
        )
    }
    if (confirmRestore && item != null) {
        ConfirmDialog(
            message = strings.libraryConfirmBulkRestore(1),
            onConfirm = {
                confirmRestore = false
                viewModel.restoreWork(item.id)
                viewModel.exitCanvasPresentationMode()
            },
            onDismiss = { confirmRestore = false },
        )
    }
    if (confirmDelete && item != null) {
        ConfirmDialog(
            message = strings.confirmDeleteForGood(1),
            onConfirm = {
                confirmDelete = false
                viewModel.deleteWorkForGood(item.id)
                viewModel.exitCanvasPresentationMode()
            },
            onDismiss = { confirmDelete = false },
        )
    }
    if (exportOpen && item != null) {
        ExportSheet(
            item = item,
            templates = exportTemplates,
            onExportWorkPack = {
                exportOpen = false
                workPackSaver.launch("inku-works.inkupack")
            },
            onDismiss = { exportOpen = false },
            onEditTemplates = {
                exportOpen = false
                viewModel.exitCanvasPresentationMode()
                viewModel.setTab(app.inku.mobile.ui.AppTab.Settings)
                viewModel.setSettingsPane(SettingsPane.Export)
            },
            onExportDdl = {
                exportOpen = false
                scope.launch {
                    runCatching {
                        val json = viewModel.ddlExportJson(item)
                        shareHistoryDdl(context, item, json)
                    }.onFailure { error ->
                        if (error is CancellationException) throw error
                        viewerMessage = messageFor(error, strings, strings.exportFailed("DDL"))
                    }
                }
            },
            onExportSvg = { profile ->
                exportOpen = false
                scope.launch {
                    runCatching {
                        val svg = viewModel.exportSvg(item, profile)
                        shareHistorySvg(context, item, profile, svg, state.watermarkSettings)
                    }.onFailure { error ->
                        if (error is CancellationException) throw error
                        viewerMessage = messageFor(error, strings, strings.exportFailed("SVG"))
                    }
                }
            },
            onExportPng = { height ->
                exportOpen = false
                scope.launch {
                    runCatching {
                        shareHistoryPng(context, item, height, state.watermarkSettings)
                    }.onFailure { error ->
                        if (error is CancellationException) throw error
                        viewerMessage = messageFor(error, strings, strings.exportFailed("PNG"))
                    }
                }
            },
            onExportShareCard = {
                exportOpen = false
                scope.launch {
                    runCatching {
                        app.inku.mobile.ui.export.shareWorkCardPng(context, item, state.watermarkSettings)
                    }.onFailure { error ->
                        if (error is CancellationException) throw error
                        viewerMessage = messageFor(error, strings, strings.exportFailed("PNG"))
                    }
                }
            },
        )
    }
    if (workInfoOpen && item != null) {
        WorkInfoSheet(
            item = item,
            viewModel = viewModel,
            onOpenGenerationInfo = { generationInfoOpen = true },
            onDismiss = { workInfoOpen = false },
        )
    }
    if (generationInfoOpen && item != null) {
        GenerationInfoSheet(item = item, viewModel = viewModel, onDismiss = { generationInfoOpen = false })
    }

    BoxWithConstraints(
        modifier = modifier
            .fillMaxSize()
            .background(PresentationDarkBackground),
    ) {
        val screenWidth = maxWidth
        val screenHeight = maxHeight
        val artworkRotation = presentationArtworkRotationDegrees(ratio, deviceRotation, presentation = true)
        val displayRatio = if (artworkRotation == 90 || artworkRotation == 270) 1f / ratio else ratio
        val captionShown = !show3d && state.captionVisible && hasCaption
        val reservedVertical = if (captionShown && !state.captionVertical) Dimens.spaceXl * 3 else 0.dp
        val reservedHorizontal = if (captionShown && state.captionVertical) Dimens.spaceXl * 3 else 0.dp
        val fitBoundsWidth = (screenWidth - reservedHorizontal).coerceAtLeast(Dimens.buttonHeightLarge)
        val fitBoundsHeight = (screenHeight - reservedVertical).coerceAtLeast(Dimens.buttonHeightLarge)
        val boundsRatio = fitBoundsWidth.value / fitBoundsHeight.value
        val canvasWidth = if (displayRatio >= boundsRatio) fitBoundsWidth else fitBoundsHeight * displayRatio
        val canvasHeight = if (displayRatio >= boundsRatio) fitBoundsWidth / displayRatio else fitBoundsHeight

        Box(
            modifier = Modifier
                .fillMaxSize()
                .historySwipeNavigation(
                    enabled = !show3d && state.canvasZoom <= CANVAS_FIT_ZOOM + CANVAS_ZOOM_EPSILON,
                    gestureKey = item?.id,
                    deviceRotation = deviceRotation,
                    onSwipeRight = viewModel::selectPreviousHistory,
                    onSwipeLeft = viewModel::selectNextHistory,
                    onSwipeDown = viewModel::exitCanvasPresentationMode,
                )
                .pointerInput(item?.id, show3d, ddl3dOffered) {
                    if (show3d) return@pointerInput
                    detectTapGestures(
                        onTap = { chromeVisible = !chromeVisible },
                        onDoubleTap = {
                            if (ddl3dOffered) {
                                viewModel.setCanvas3d(true)
                                chromeVisible = true
                            }
                        },
                        onLongPress = { menuOpen = true },
                    )
                },
        ) {
            if (item != null && show3d && ddl3dRegistered != null) {
                Ddl3DCanvas(
                    item = item,
                    registered = ddl3dRegistered,
                    controller = ddl3dController,
                    english = state.uiLanguage.isEnglish,
                    onReturn = { viewModel.setCanvas3d(false) },
                    onMessage = { viewerMessage = it },
                    modifier = Modifier.fillMaxSize(),
                    pictureRatio = ratio.takeIf { artworkRotation == 0 },
                    zoom = state.canvasZoom,
                    panX = state.canvasPanX,
                    panY = state.canvasPanY,
                    clearTopInset = true,
                    darkTheme = LocalInkuColors.current.isDark,
                )
            } else if (item != null) {
                Box(
                    modifier = Modifier
                        .align(Alignment.Center)
                        .width(canvasWidth)
                        .height(canvasHeight),
                ) {
                    ArtworkPreview(
                        item = item,
                        presentationMode = true,
                        presentationBackground = PresentationDarkBackground,
                        rotationDegrees = artworkRotation,
                        zoom = state.canvasZoom,
                        panX = state.canvasPanX,
                        panY = state.canvasPanY,
                        viewportSize = with(LocalDensity.current) { IntSize(screenWidth.roundToPx(), screenHeight.roundToPx()) },
                        onStatus = { previewStatus = it },
                        modifier = Modifier
                            .fillMaxSize()
                            .pointerInput(item.id) {
                                detectTransformGestures { _, pan, zoom, _ ->
                                    if (zoom != 1f) viewModel.scaleCanvasZoom(zoom)
                                    if (pan != Offset.Zero) viewModel.panCanvas(pan.x, pan.y)
                                }
                            }
                            .graphicsLayer(
                                scaleX = state.canvasZoom,
                                scaleY = state.canvasZoom,
                                translationX = state.canvasPanX,
                                translationY = state.canvasPanY,
                            ),
                    )
                }
                ArtworkDisplayStatus(previewStatus, Modifier.align(Alignment.Center))
            }

            if (captionShown) {
                WorkViewerCaption(
                    text = captionText,
                    vertical = state.captionVertical,
                    position = state.captionPosition,
                    chromeVisible = chromeVisible,
                    modifier = Modifier
                        .align(
                            when {
                                !state.captionVertical -> Alignment.BottomCenter
                                state.captionPosition == CaptionPosition.Left -> Alignment.CenterStart
                                else -> Alignment.CenterEnd
                            },
                        ),
                )
            }

            if (state.demoWaitingSeconds != null) {
                Surface(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .navigationBarsPadding()
                        .padding(end = Dimens.spaceL, bottom = Dimens.heroOverlayBottomInset),
                    shape = RoundedCornerShape(100),
                    color = HeroOverlayScrim,
                    border = BorderStroke(Dimens.hairline, HeroOverlayHairline),
                ) {
                    Text(
                        strings.remainingSeconds(state.demoWaitingSeconds),
                        modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                        style = MaterialTheme.typography.labelLarge,
                        color = HeroOverlayInk,
                    )
                }
            }

            viewerMessage?.let { toast ->
                Surface(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .statusBarsPadding()
                        .padding(top = Dimens.buttonHeightLarge),
                    shape = RoundedCornerShape(100),
                    color = PresentationControlsSurface,
                    border = BorderStroke(Dimens.hairline, PresentationControlOutline),
                ) {
                    Text(
                        toast,
                        modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                        style = MaterialTheme.typography.labelMedium,
                        color = PresentationControlLabel,
                    )
                }
            }

            if (chromeVisible) {
                Column(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .fillMaxWidth()
                        .background(PresentationCaptionScrim)
                        .statusBarsPadding(),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = Dimens.touchTarget)
                            .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    ) {
                        TextButton(
                            onClick = viewModel::exitCanvasPresentationMode,
                            modifier = Modifier
                                .size(Dimens.touchTarget)
                                .testTag(WORK_VIEWER_CLOSE_TAG)
                                .semantics { contentDescription = strings.close },
                            contentPadding = PaddingValues(0.dp),
                        ) {
                            // Web's full screen closes with btn-close (CanvasPresentationOverlay.svelte).
                            InkuIcon("btn-close", tint = PresentationControlLabel)
                        }
                        Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.Center) {
                            if (show3d) {
                                OutlinedButton(
                                    onClick = { viewModel.setCanvas3d(false) },
                                    shape = RoundedCornerShape(100),
                                    border = BorderStroke(Dimens.hairline, PresentationControlOutline),
                                    colors = ButtonDefaults.outlinedButtonColors(contentColor = PresentationControlLabel),
                                ) {
                                    Text(strings.viewerReturnTo2d, maxLines = 1)
                                }
                            } else if (counterText.isNotEmpty()) {
                                Text(
                                    counterText,
                                    style = MaterialTheme.typography.labelMedium,
                                    color = PresentationControlLabelMuted,
                                )
                            }
                        }
                        Box {
                            val menuLabel = strings.libraryMenuDescription
                            TextButton(
                                onClick = { menuOpen = true },
                                modifier = Modifier
                                    .size(Dimens.touchTarget)
                                    .testTag(WORK_VIEWER_MENU_TAG)
                                    .semantics { contentDescription = menuLabel },
                                contentPadding = PaddingValues(0.dp),
                            ) {
                                InkuIcon("btn-more", tint = PresentationControlLabel)
                            }
                            if (item != null) {
                                WorkViewerOverflowMenu(
                                    expanded = menuOpen,
                                    item = item,
                                    state = state,
                                    viewModel = viewModel,
                                    hasCaption = hasCaption,
                                    canGoLatest = canGoLatest,
                                    canGoOldest = canGoOldest,
                                    onDismiss = { menuOpen = false },
                                    onOpenWorkInfo = { workInfoOpen = true },
                                    onOpenGenerationInfo = { generationInfoOpen = true },
                                    onOpenExport = { exportOpen = true },
                                    onCopyImage = { copyImageToClipboard(item) },
                                    onCopyWorkId = { copyTextToClipboard("work_id", item.id, strings.viewerImageCopied) },
                                    onCopyHash = {
                                        if (item.renderHash != null) {
                                            copyTextToClipboard("render_hash", item.renderHashShort, strings.hashCopied)
                                        }
                                    },
                                    onTrash = { confirmTrash = true },
                                )
                            }
                        }
                    }
                    if (state.quickDrawCompletionId != null) {
                        DrawingCompletionBar(onOpen = viewModel::openCompletedQuickDrawWork)
                    }
                    if (state.isRunning) {
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            color = MaterialTheme.colorScheme.surface,
                        ) {
                            CompactRunStatusBar(
                                state = state,
                                onOpen = {
                                    viewModel.exitCanvasPresentationMode()
                                    if (state.quickDrawActive) viewModel.showQuickDrawWait() else viewModel.openStudio()
                                },
                                onStop = viewModel::stopDrawing,
                            )
                        }
                    }
                }
            }

            if (chromeVisible && !show3d && item != null) {
                Surface(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth(),
                    color = PresentationControlsSurface,
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .navigationBarsPadding()
                            .padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    ) {
                        if (item.trashed) {
                            OutlinedButton(
                                onClick = { confirmRestore = true },
                                enabled = !state.isRunning,
                                modifier = Modifier.weight(1f).testTag(TRASH_RESTORE_TAG),
                                shape = RoundedCornerShape(100),
                                border = BorderStroke(Dimens.hairline, PresentationControlOutline),
                                colors = ButtonDefaults.outlinedButtonColors(contentColor = PresentationControlLabel),
                            ) {
                                Text(strings.restoreWork, maxLines = 1)
                            }
                            Button(
                                onClick = { confirmDelete = true },
                                enabled = !state.isRunning,
                                modifier = Modifier.weight(1f).testTag(TRASH_DELETE_TAG),
                                shape = RoundedCornerShape(100),
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = MaterialTheme.colorScheme.error,
                                    contentColor = MaterialTheme.colorScheme.onError,
                                ),
                            ) {
                                IconBeside("btn-delete-all") { Text(strings.deleteForGood, maxLines = 1) }
                            }
                        } else {
                            val starLabel = strings.libraryStarred
                            TextButton(
                                onClick = { viewModel.toggleStar(item) },
                                modifier = Modifier
                                    .size(Dimens.touchTarget)
                                    .testTag(WORK_VIEWER_STAR_TAG)
                                    .semantics { contentDescription = starLabel },
                                contentPadding = PaddingValues(0.dp),
                            ) {
                                InkuIcon(
                                    if (item.starred) "btn-star-filled" else "btn-star",
                                    tint = if (item.starred) PresentationStarInk else PresentationControlLabel,
                                )
                            }
                            Spacer(Modifier.weight(1f))
                            OutlinedButton(
                                onClick = viewModel::editPresentedHistory,
                                enabled = !state.isRunning,
                                modifier = Modifier.testTag(WORK_VIEWER_REFINE_TAG),
                                shape = RoundedCornerShape(100),
                                border = BorderStroke(Dimens.hairline, PresentationControlOutline),
                                colors = ButtonDefaults.outlinedButtonColors(contentColor = PresentationControlLabel),
                            ) {
                                Text(strings.reviseWork, maxLines = 1)
                            }
                            Button(
                                onClick = { quickShareImage(item) },
                                enabled = !sharingBusy,
                                modifier = Modifier.testTag(WORK_VIEWER_SHARE_TAG),
                                shape = RoundedCornerShape(100),
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = MaterialTheme.colorScheme.primary,
                                    contentColor = MaterialTheme.colorScheme.onPrimary,
                                ),
                            ) {
                                if (sharingBusy) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(Dimens.spaceL),
                                        color = MaterialTheme.colorScheme.onPrimary,
                                        strokeWidth = Dimens.rangeFrameStroke,
                                    )
                                } else {
                                    Text(strings.viewerShare, maxLines = 1)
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
private fun WorkViewerCaption(
    text: String,
    vertical: Boolean,
    position: CaptionPosition,
    chromeVisible: Boolean,
    modifier: Modifier = Modifier,
) {
    val rendered = remember(text, vertical) { if (vertical) formatVerticalCaption(text) else text }
    val bottomPadding = if (chromeVisible) Dimens.presentationCaptionBottomInset else Dimens.spaceXl
    Surface(
        modifier = modifier
            .then(
                if (vertical) {
                    Modifier
                        .padding(horizontal = Dimens.spaceM, vertical = Dimens.buttonHeightLarge)
                        .widthIn(max = Dimens.buttonHeightLarge)
                        .fillMaxHeight(0.65f)
                } else {
                    Modifier
                        .padding(horizontal = Dimens.spaceL)
                        .padding(bottom = bottomPadding)
                        .fillMaxWidth(0.84f)
                },
            ),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = PresentationCaptionScrim,
        tonalElevation = 0.dp,
    ) {
        Text(
            rendered,
            modifier = Modifier
                .heightIn(max = if (vertical) Dimens.cameraModelOverlayMaxWidth * 2 else Dimens.presentationCaptionMaxHeight)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
            color = PresentationCaptionInk,
            style = MaterialTheme.typography.bodyLarge,
            textAlign = if (vertical) TextAlign.Center else TextAlign.Start,
            maxLines = if (vertical) Int.MAX_VALUE else 4,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun WorkViewerOverflowMenu(
    expanded: Boolean,
    item: HistoryItemEntity,
    state: InkuUiState,
    viewModel: InkuViewModel,
    hasCaption: Boolean,
    canGoLatest: Boolean,
    canGoOldest: Boolean,
    onDismiss: () -> Unit,
    onOpenWorkInfo: () -> Unit,
    onOpenGenerationInfo: () -> Unit,
    onOpenExport: () -> Unit,
    onCopyImage: () -> Unit,
    onCopyWorkId: () -> Unit,
    onCopyHash: () -> Unit,
    onTrash: () -> Unit,
) {
    val strings = S
    DropdownMenu(expanded = expanded, onDismissRequest = onDismiss) {
        run {
            val reason = app.inku.mobile.ui.onpuBlockedReason(state, item, strings)
            DropdownMenuItem(
                text = {
                    Column {
                        Text(if (state.onpuPlaying || state.onpuPreparing) strings.canvasListenStop else strings.canvasListen)
                        if (reason != null) Text(reason, style = MaterialTheme.typography.labelSmall)
                    }
                },
                enabled = reason == null,
                onClick = { onDismiss(); viewModel.toggleOnpu(item) },
            )
        }
        if (hasCaption) {
            DropdownMenuItem(
                leadingIcon = { InkuIconSlot("btn-caption") },
                text = { Text("${if (state.captionVisible) "✓ " else "   "}${strings.viewerCaptionShow}") },
                onClick = {
                    onDismiss()
                    viewModel.setCaptionVisible(!state.captionVisible)
                },
            )
            DropdownMenuItem(
                leadingIcon = { InkuIconSlot(null) },
                text = {
                    val dir = if (state.captionVertical) strings.viewerCaptionVertical else strings.viewerCaptionHorizontal
                    Text("${strings.viewerCaptionDirection}: $dir")
                },
                onClick = {
                    onDismiss()
                    viewModel.setCaptionVertical(!state.captionVertical)
                },
            )
            if (state.captionVertical) {
                DropdownMenuItem(
                    leadingIcon = { InkuIconSlot(null) },
                    text = {
                        val pos = if (state.captionPosition == CaptionPosition.Left) strings.viewerCaptionLeft else strings.viewerCaptionRight
                        Text("${strings.viewerCaptionPosition}: $pos")
                    },
                    onClick = {
                        onDismiss()
                        val next = if (state.captionPosition == CaptionPosition.Left) CaptionPosition.Right else CaptionPosition.Left
                        viewModel.setCaptionPosition(next)
                    },
                )
            }
            HorizontalDivider(color = LocalInkuColors.current.cardHairline)
        }
        DropdownMenuItem(
            leadingIcon = { InkuIconSlot(null) },
            text = { Text(if (state.uiLanguage.isEnglish) "Work info" else "作品情報") },
            onClick = { onDismiss(); onOpenWorkInfo() },
        )
        DropdownMenuItem(
            leadingIcon = { InkuIconSlot(null) },
            text = { Text(if (state.uiLanguage.isEnglish) "Toggle revision mark" else "推敲の印を切り替え") },
            onClick = { onDismiss(); viewModel.toggleWorkForRevision(item.id) },
        )
        DropdownMenuItem(
            leadingIcon = { InkuIconSlot(null) },
            text = { Text(strings.generationInfoTitle) },
            onClick = { onDismiss(); onOpenGenerationInfo() },
        )
        if (!state.isRunning) {
            val entry = rememberLineageEntryText(item.id.takeIf { expanded }, viewModel)
            LineageEntryTooltip(entry.tooltip) {
                DropdownMenuItem(
                    leadingIcon = { InkuIconSlot(null) },
                    text = { Text(entry.label) },
                    modifier = Modifier.testTag(WORK_LINEAGE_ENTRY_TAG),
                    onClick = { onDismiss(); viewModel.openWorkLineage(item) },
                )
            }
        }
        if (!item.trashed) {
            DropdownMenuItem(
                leadingIcon = { InkuIconSlot(null) },
                text = { Text(strings.viewerOpenInStudio) },
                enabled = !state.isRunning,
                onClick = { onDismiss(); viewModel.openWorkInStudio(item) },
            )
        }
        DropdownMenuItem(
            leadingIcon = { InkuIconSlot("btn-export") },
            text = { Text(strings.exportButton) },
            onClick = { onDismiss(); onOpenExport() },
        )
        DropdownMenuItem(
            leadingIcon = { InkuIconSlot(null) },
            text = { Text(strings.viewerCopyImage) },
            onClick = { onDismiss(); onCopyImage() },
        )
        DropdownMenuItem(
            leadingIcon = { InkuIconSlot(null) },
            text = { Text(strings.viewerCopyWorkId) },
            onClick = { onDismiss(); onCopyWorkId() },
        )
        if (item.renderHash != null) {
            DropdownMenuItem(
                leadingIcon = { InkuIconSlot(null) },
                text = { Text("F${item.renderHashShort}") },
                onClick = { onDismiss(); onCopyHash() },
            )
        }
        HorizontalDivider(color = LocalInkuColors.current.cardHairline)
        DropdownMenuItem(
            leadingIcon = { InkuIconSlot(null) },
            text = { Text(strings.latest) },
            enabled = canGoLatest,
            onClick = { onDismiss(); viewModel.selectLatestHistory() },
        )
        DropdownMenuItem(
            leadingIcon = { InkuIconSlot(null) },
            text = { Text(strings.viewerOldest) },
            enabled = canGoOldest,
            onClick = { onDismiss(); viewModel.selectOldestHistory() },
        )
        if (!item.trashed) {
            HorizontalDivider(color = LocalInkuColors.current.cardHairline)
            DropdownMenuItem(
                leadingIcon = { InkuIconSlot(null) },
                text = { Text(strings.moveToTrash, color = MaterialTheme.colorScheme.error) },
                enabled = !state.isRunning,
                onClick = { onDismiss(); onTrash() },
            )
        }
    }
}
