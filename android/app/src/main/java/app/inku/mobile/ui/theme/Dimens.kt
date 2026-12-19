package app.inku.mobile.ui.theme

import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Every distance the app measures with, named and on one grid.
 *
 * Stage A named the distances without moving any of them: 429 `.dp` literals
 * over 53 values came out of `InkuApp.kt` exactly as they were, and 22 of the 53
 * sat off a 4dp grid. Pulling them on would have moved the drawing, and the
 * point of that stage was that nothing moved.
 *
 * This is the stage that moves them. Everything below is a multiple of 4dp, and
 * [hairline] is the single exception: a 1dp border is a line, not a distance,
 * and 4dp of it would be a bar.
 *
 * Three things collapsed at the same time, because a scale is only a scale if
 * the steps are far enough apart to mean something:
 *
 * - **Spacing is four steps.** 4 / 8 / 16 / 24. The 5, 6, 9, 10, 12, 14 and 18
 *   that used to sit between them were not decisions anyone made; they were what
 *   each screen happened to be written with.
 * - **Buttons are three heights.** 56 主 / 40 副 / 32 補助. 54dp and 34dp are
 *   gone: nothing could say why they differed from the 56 and 32 beside them.
 * - **Corners are two.** [radiusCard] for anything with a surface, and a pill
 *   (`RoundedCornerShape(100)`, or [radiusPill] where a Dp is wanted) for
 *   anything that is pressed. The 2.5, 3, 13 and 22 in between are gone.
 *
 * Nothing here is defined as another token from a different family. `radiusCard`
 * used to be `spaceXxl` and `radiusPill` was `space28`, which meant a corner
 * quietly followed a gap whenever the gap was retuned.
 *
 * Zero is deliberately absent. "No padding" is not a measurement, so the places
 * that ask for zero padding stay literal -- the one exception to writing
 * distances as tokens.
 */
object Dimens {

    // --- Spacing scale ------------------------------------------------------
    // Four steps, and nothing between them.

    /** 1dp. Border widths, and the bleed around a drawn keyword highlight. */
    val hairline: Dp = 1.dp

    /** 4dp. Inside a control, and between things that belong to one control. */
    val spaceXs: Dp = 4.dp

    /** 8dp. The app's default gap. */
    val spaceM: Dp = 8.dp

    /** 16dp. Between blocks, and the page's own side margin. */
    val spaceL: Dp = 16.dp

    /** 24dp. The widest gap the screens use. */
    val spaceXl: Dp = 24.dp

    // --- Corner radii -------------------------------------------------------
    // Two. Anything not listed here is a pill: `RoundedCornerShape(100)`.

    /** 8dp. Quiet corners for cards, controls, and text fields. */
    val radiusCard: Dp = 8.dp

    /** 28dp. Half of [buttonHeightLarge]: the full-width action button. */
    val radiusPill: Dp = 28.dp

    // --- Drawing ------------------------------------------------------------
    // Marks the app paints itself, which are not controls and take no corner
    // from the two above.

    /** Spacing between placement phrase chips. */
    val placementChipGap: Dp = 8.dp
    /** Dash and gap in the previous placement's outline. */
    val placementDashLength: Dp = 8.dp
    val placementDashGap: Dp = 4.dp
    /** Radius of a placement cross and endpoint. */
    val placementCrossRadius: Dp = 8.dp
    val placementEndpointRadius: Dp = 4.dp
    /** Placement preview height and pointer hit radius. */
    val placementPaperHeight: Dp = 176.dp
    val placementHitRadius: Dp = 16.dp
    /** Placement label size and offsets from its mark. */
    val placementLabelSize: Dp = 12.dp
    val placementLabelOffsetX: Dp = 4.dp
    val placementLabelOffsetY: Dp = 4.dp

    /** 4dp. The rounding on a drawn keyword highlight. */
    val highlightCorner: Dp = 4.dp

    /** 4dp. The ring drawn around a selected history tile. */
    val selectionRingWidth: Dp = 4.dp

    /** 4dp. The contrasting underlay of the numeric-range frame. */
    val rangeFrameUnderlayStroke: Dp = 4.dp

    /** 2dp. The foreground stroke of the numeric-range frame. */
    val rangeFrameStroke: Dp = 2.dp

    /** 2dp. The frame of the selected model card. */
    val selectedFrame: Dp = 2.dp

    /** 4dp. The rounding of the frame that holds a saijiki preview picture. */
    val saijikiPreviewFrameCorner: Dp = 4.dp

    /** 20dp. The least height of a model badge. */
    val modelBadgeMinHeight: Dp = 20.dp

    // --- Control sizes ------------------------------------------------------

    /** 24dp. A history badge. */
    val badgeSize: Dp = 24.dp

    /** 28dp. A colour swatch. */
    val swatchSize: Dp = 28.dp

    /** 32dp. 補助 -- icon-sized controls and the two mascots. */
    val controlSizeSmall: Dp = 32.dp

    /** 40dp. 副 -- small buttons, the compose tabs, a settings row's icon tile. */
    val buttonHeightSmall: Dp = 40.dp

    /** 40dp. A square icon tile on a settings row. */
    val iconTileSize: Dp = 40.dp

    /** 44dp. The narrowest a presentation control may get. */
    val presentationControlMinWidth: Dp = 44.dp

    /** 240dp. The widest the model panel over the camera preview gets. */
    val cameraModelOverlayMaxWidth: Dp = 240.dp

    /** 56dp. 主 -- the one action a screen is for. */
    val buttonHeightLarge: Dp = 56.dp

    /** 64dp. A bottom-nav button. */
    val navButtonWidth: Dp = 64.dp

    /** 76dp. The 全選択 / 全解除 pair in the model picker. */
    val modelActionWidth: Dp = 76.dp

    /** 64dp. The bottom navigation bar. */
    val bottomNavHeight: Dp = 64.dp

    /** 104dp. A lineage node card, and the stop button beside it. */
    val chipWidth: Dp = 104.dp

    // --- The batch editor ---------------------------------------------------
    // Its rows are laid out by hand, so the line box and the number column are
    // sizes rather than spacings.

    /** 20dp. The height reserved per line. */
    val batchLineHeight: Dp = 20.dp

    /** 28dp. The line-number column. */
    val batchLineNumberWidth: Dp = 28.dp

    // --- Insets -------------------------------------------------------------

    /** 80dp. Keeps the hero overlay buttons clear of the caption below them. */
    val heroOverlayBottomInset: Dp = 80.dp

    /** 92dp. Keeps the presentation caption clear of the control bar. */
    val presentationCaptionBottomInset: Dp = 92.dp

    // --- Panels -------------------------------------------------------------

    /** 112dp. The floor under the DDL preview, and the draw panel's ceiling. */
    val panelMinHeight: Dp = 112.dp

    /** 116dp. The batch progress panel. */
    val batchProgressHeight: Dp = 116.dp

    /** 124dp. The wider of the two draw panel columns. */
    val panelWideMaxWidth: Dp = 124.dp

    /** 140dp. The demo panel. */
    val demoPanelHeight: Dp = 140.dp

    /** 220dp. A chip naming a published model. */
    val publishedChipMaxWidth: Dp = 220.dp

    /** 248dp. The vocabulary bar's ceiling. */
    val vocabularyBarMaxHeight: Dp = 248.dp

    /** 252dp. The preview inside the demo panel. */
    val demoPreviewMaxHeight: Dp = 252.dp

    /** 320dp. The numbered batch editor. */
    val batchEditorHeight: Dp = 320.dp

    /** 328dp. The artwork preview inside the hero card. */
    val heroPreviewMaxHeight: Dp = 328.dp

    /** 600dp. Show the description editor beside the work above this width. */
    val descriptionSideBySideMinWidth: Dp = 600.dp

    /** 360dp. The raw SVG/JSON text view. */
    val renderTextViewHeight: Dp = 360.dp

    // --- Dialogs ------------------------------------------------------------

    /** 112dp. The current work beside the range status in the instructions editor. */
    val ddlEditorPreviewSize: Dp = 112.dp

    /** 420dp. The add-provider card. */
    val addProviderCardHeight: Dp = 420.dp

    /** 432dp. The model selection dialog. */
    val modelDialogMaxHeight: Dp = 432.dp

    /** 460dp. The canvas aspect dialog. */
    val aspectDialogHeight: Dp = 460.dp

    /** 520dp. The provider model picker. */
    val providerModelDialogHeight: Dp = 520.dp

    /** 560dp. The colour catalog dialog. */
    val colorCatalogDialogHeight: Dp = 560.dp

    /** 680dp. The local model management dialog. */
    val localModelDialogMaxHeight: Dp = 680.dp

    /** 600dp. From this width the replay dialog sets the two drawings side by side. */
    val replayComparisonSideBySideMinWidth: Dp = 600.dp

    // --- Headers and touch targets ----------------------------------------

    /** 48dp. The minimum touch target: search button, scroll handle, thumb length. */
    val touchTarget: Dp = 48.dp

    /** 48dp. The studio header row's minimum height. */
    val studioHeaderMinHeight: Dp = 48.dp

    /** 8dp. The dot before a studio header title. */
    val studioHeaderDot: Dp = 8.dp

    // --- Library header -------------------------------------------------

    /** 144dp. The widest the model filter button gets beside the star segment. */
    val libraryModelFilterMaxWidth: Dp = 144.dp

    /** 360dp. The model filter's menu scrolls beyond this height. */
    val libraryModelFilterMenuMaxHeight: Dp = 360.dp

    // --- Works grid and its scroll handle ---------------------------------

    /** 152dp. The narrowest works-grid column; keeps two columns on a Pixel 9. */
    val historyGridMinCellWidth: Dp = 152.dp

    /** 52dp. The grid's right padding, clearing the 48dp scroll handle. */
    val historyGridHandleClearance: Dp = 52.dp

    /** 12dp. The gap between works-grid rows. */
    val historyGridRowGap: Dp = 12.dp

    /** 16dp. From the handle's right edge to the rail's centre. */
    val scrollRailInset: Dp = 16.dp

    /** 4dp. The scroll rail's width. */
    val scrollRailWidth: Dp = 4.dp

    /** 12dp. The scroll thumb's width. */
    val scrollThumbWidth: Dp = 12.dp

    // --- Library, by description ------------------------------------------

    /** 160dp. A composition or model column (Web `.description-column`, Swift `DescriptionLibraryGroup`). */
    val descriptionColumnWidth: Dp = 160.dp

    /** 16dp. A form's figure before its name in a column head (Web and Swift `CompositionFigure` 16). */
    val compositionFigureSize: Dp = 16.dp

    /** 112dp. A work's square card in a column: Swift's 110×110, on the 4dp grid. */
    val descriptionCardSize: Dp = 112.dp

    // --- Inku icons ---------------------------------------------------------

    /** 16dp. An Inku icon (Web `InkuIcon` 16px), times the text size setting. */
    val inkuIcon: Dp = 16.dp

    /** 22dp. A settings page heading's icon and the inku logo (Web `InkuIcon heading` 22px); off the grid to match it. */
    val inkuHeadingIcon: Dp = 22.dp

    // --- Lineage, presentation, original photo ----------------------------

    /** 112dp. A lineage card's thumbnail. */
    val lineageThumbSize: Dp = 112.dp

    /** Server-style lineage cards, with room for the connecting arrows. */
    val lineageCardWidth: Dp = 212.dp
    val lineageGenerationGap: Dp = 60.dp
    val lineageArrowWidth: Dp = 1.5.dp
    val lineageArrowHead: Dp = 8.dp
    val lineageTwoCardBreakpoint: Dp = 320.dp

    /** 34dp. The round × that closes the lineage map, Web's `.overview-close-btn` (Build 1592); off the grid to match it. */
    val lineageOverviewCloseSize: Dp = 34.dp

    /** 180dp. The presentation caption's scrolling maximum height. */
    val presentationCaptionMaxHeight: Dp = 180.dp

    /** 72dp. The original-photo thumbnail beside the description. */
    val originalPhotoThumbSize: Dp = 72.dp

    /** 360dp. The enlarged original photo. */
    val originalPhotoPreviewHeight: Dp = 360.dp

    // --- Camera -------------------------------------------------------------

    /** 76dp. The in-app camera shutter. */
    val cameraShutterSize: Dp = 76.dp

    /** 4dp. The shutter's outer ring. */
    val cameraShutterRingWidth: Dp = 4.dp

    /** 40dp. From the navigation bar to the shutter. */
    val cameraShutterBottomInset: Dp = 40.dp

    // --- Plugins ------------------------------------------------------------

    /** 96dp. The width of a plugin word's picture frame (Swift's 96 x 44). */
    val pluginPictureWidth: Dp = 96.dp

    /** 44dp. The height of a plugin word's picture frame (Swift's 96 x 44). */
    val pluginPictureHeight: Dp = 44.dp

    /** 4dp. The rounding of a plugin word's picture frame. */
    val pluginPictureCorner: Dp = 4.dp

    // --- Database startup refusal -----------------------------------------

    /** 32dp. Page inset on the startup refusal screen. */
    val databaseStartupPageInset: Dp = 32.dp

    /** 20dp. Preserved separation between refusal-screen blocks. */
    val databaseStartupGap: Dp = 20.dp
}
