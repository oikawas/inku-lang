package app.inku.mobile.ui.theme

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/** Selected and unselected placement marks on the artwork preview. */
val PlacementMarkSelected = Color(0xFFCE3C00)
val PlacementMarkUnselected = Color(0xFF00669B)

/**
 * Every colour the app paints with, named by what it is for.
 *
 * Before this file the 57 distinct colours lived as 89 literals inside
 * `InkuApp.kt`, so nothing could name a role: `Color(0xFF34302B)` appeared four
 * times as the hairline around a card and nowhere said so. The names here are
 * roles, not values -- `CardHairline`, not `Ink34302B` -- the same rule the web
 * side follows with `--action-bg` / `--accent`.
 *
 * Cool charcoal surfaces (dark) and quiet paper surfaces (light) give artwork a
 * calm frame. Teal actions and coral drawing actions distinguish navigation from
 * creation in both themes. Separate roles remain separate even where their
 * current values agree.
 */

enum class ThemePreference(val storageValue: String) {
    System("system"),
    Light("light"),
    Dark("dark"),
    ;

    companion object {
        fun fromStorage(raw: String?): ThemePreference =
            entries.firstOrNull { it.storageValue == raw?.trim()?.lowercase() } ?: System
    }
}

fun resolveDarkTheme(preference: ThemePreference, systemDark: Boolean): Boolean = when (preference) {
    ThemePreference.System -> systemDark
    ThemePreference.Light -> false
    ThemePreference.Dark -> true
}

// --- Scheme roles -----------------------------------------------------------
// The nine roles `MaterialTheme.colorScheme` exposes. 160 call sites read these
// indirectly, so a change here moves the whole app.

/** The page behind everything (dark). */
val InkBackground = Color(0xFF12191B)

/** Cards, dialogs, and rows that sit one step above the page (dark). */
val InkSurface = Color(0xFF1B2528)

/** Inset wells and pressed states, one step above `InkSurface` (dark). */
val InkSurfaceVariant = Color(0xFF253338)

/** Teal for primary actions and active navigation (dark). */
val InkPrimary = Color(0xFF64DACA)

/** Warm coral for drawing actions and active hints (dark). */
val InkSecondary = Color(0xFFF5AD8B)

/** Dividers and field outlines (dark). */
val InkOutline = Color(0xFF52656A)

/** Body text on the page and on surfaces (dark). */
val InkOnSurface = Color(0xFFEEF4F1)

/** Secondary text: captions, units, and disabled labels (dark). */
val InkOnSurfaceMuted = Color(0xFFB5C7C6)

/** The page behind everything (light). */
val InkLightBackground = Color(0xFFF6F5F2)

/** Cards, dialogs, and rows that sit one step above the page (light). */
val InkLightSurface = Color(0xFFFFFFFF)

/** Inset wells and pressed states, one step above `InkLightSurface` (light). */
val InkLightSurfaceVariant = Color(0xFFEBECE9)

/** Teal for primary actions and active navigation (light). */
val InkLightPrimary = Color(0xFF0E7C74)

/** Warm coral for drawing actions and active hints (light). */
val InkLightSecondary = Color(0xFFC45B38)

/** Dividers and field outlines (light). */
val InkLightOutline = Color(0xFFB5BEBE)

/** Body text on the page and on surfaces (light). */
val InkLightOnSurface = Color(0xFF182022)

/** Secondary text: captions, units, and disabled labels (light). */
val InkLightOnSurfaceMuted = Color(0xFF556366)

// --- Text that sits on a filled action --------------------------------------

/** Text on a `primary`-filled button (dark). */
val InkOnPrimary = Color(0xFF082C2B)

/** Text on a `secondary`-filled button (dark). */
val InkOnSecondary = Color(0xFF39251F)

/** Text on a `primary`-filled button (light). */
val InkLightOnPrimary = Color(0xFFFFFFFF)

/** Text on a `secondary`-filled button (light). */
val InkLightOnSecondary = Color(0xFFFFFFFF)

/** Text on a light vocabulary pill (chosen when the pill's fill is light). */
val PillInkOnLight = Color(0xFF12110F)

/** Text on a dark vocabulary pill (chosen when the pill's fill is dark). */
val PillInkOnDark = Color(0xFFF8F8F6)

val InkuDarkColors = darkColorScheme(
    background = InkBackground,
    surface = InkSurface,
    surfaceVariant = InkSurfaceVariant,
    primary = InkPrimary,
    secondary = InkSecondary,
    onPrimary = InkOnPrimary,
    onSecondary = InkOnSecondary,
    outline = InkOutline,
    onBackground = InkOnSurface,
    onSurface = InkOnSurface,
    onSurfaceVariant = InkOnSurfaceMuted,
    // Sheets, menus and dialogs; Material's own values are violet.
    surfaceContainerLowest = InkSurface,
    surfaceContainerLow = InkSurface,
    surfaceContainer = InkSurface,
    surfaceContainerHigh = InkSurface,
    surfaceContainerHighest = InkSurfaceVariant,
    // The part of a slider that is not reached, and a chosen tab.
    secondaryContainer = InkSurfaceVariant,
    onSecondaryContainer = InkOnSurface,
    primaryContainer = InkSurfaceVariant,
    onPrimaryContainer = InkOnSurface,
)

val InkuLightColors = lightColorScheme(
    background = InkLightBackground,
    surface = InkLightSurface,
    surfaceVariant = InkLightSurfaceVariant,
    primary = InkLightPrimary,
    secondary = InkLightSecondary,
    onPrimary = InkLightOnPrimary,
    onSecondary = InkLightOnSecondary,
    outline = InkLightOutline,
    onBackground = InkLightOnSurface,
    onSurface = InkLightOnSurface,
    onSurfaceVariant = InkLightOnSurfaceMuted,
    // Sheets, menus and dialogs; Material's own values are violet.
    surfaceContainerLowest = InkLightSurface,
    surfaceContainerLow = InkLightSurface,
    surfaceContainer = InkLightSurface,
    surfaceContainerHigh = InkLightSurface,
    surfaceContainerHighest = InkLightSurfaceVariant,
    // The part of a slider that is not reached, and a chosen tab.
    secondaryContainer = InkLightSurfaceVariant,
    onSecondaryContainer = InkLightOnSurface,
    primaryContainer = InkLightSurfaceVariant,
    onPrimaryContainer = InkLightOnSurface,
)

/** Backward-compatible alias for the dark colour scheme. */
val InkuColors = InkuDarkColors

fun inkuColorScheme(darkTheme: Boolean): ColorScheme =
    if (darkTheme) InkuDarkColors else InkuLightColors

// --- The canvas the server draws on -----------------------------------------

/** The area around the drawing, outside the sheet (dark). */
val ServerCanvasAreaColor = Color(0xFF20201F)

/** The box that holds the sheet (dark). */
val ServerCanvasBoxColor = Color(0xFF242321)

/** The area around the drawing, outside the sheet (light). */
val LightServerCanvasAreaColor = Color(0xFFE8E6E0)

/** The box that holds the sheet (light). */
val LightServerCanvasBoxColor = Color(0xFFE2DFD8)

/** The sheet itself -- the paper the ink lands on. */
val ServerCanvasPaperColor = Color(0xFFF5F1E9)

// --- Presentation mode ------------------------------------------------------
// Picked by the artwork's own luminance, so both a dark and a light ground exist.

/** The ground behind a light artwork. */
val PresentationDarkBackground = Color(0xFF11100F)

/** The ground behind a dark artwork. */
val PresentationLightBackground = Color(0xFFF8F8F6)

/** The scrim behind the caption strip. */
val PresentationCaptionScrim = Color(0xB8000000)

/** Caption text over the scrim. */
val PresentationCaptionInk = Color(0xFFFFFDF8)

/** The bar that holds the presentation controls. */
val PresentationControlsSurface = Color(0xE01C1C1C)

/** The hairline around the control bar, and the idle outline of a button. */
val PresentationControlOutline = Color(0x2EFFFFFF)

/** The secondary label inside the control bar. */
val PresentationControlLabelMuted = Color(0xB8FFFDF8)

/** A selected control button's fill. */
val PresentationControlFillSelected = Color(0x29FFFFFF)

/** An idle control button's fill. */
val PresentationControlFillIdle = Color(0x10FFFFFF)

/** The outline of the favourite (★) button when it is on. */
val PresentationStarOutline = Color(0x9EFFD45C)

/** A disabled control button's label. */
val PresentationControlLabelDisabled = Color(0x59FFFDF8)

/** The favourite (★) glyph when it is on. */
val PresentationStarInk = Color(0xFFFFD45C)

/** A control button's label. */
val PresentationControlLabel = Color(0xFFFFFDF8)

// --- Saijiki vocabulary groups ----------------------------------------------
// One hue per group. The pill under a recognised word takes the colour of the
// group it belongs to; the key-to-colour mapping is in InkuApp.kt.

val SaijikiGroupSand = Color(0xFFEAD7A3)
val SaijikiGroupSky = Color(0xFF9CC6E8)
val SaijikiGroupLeaf = Color(0xFFB8D58A)
val SaijikiGroupClay = Color(0xFFE08A7A)
val SaijikiGroupIris = Color(0xFFD2B7F0)
val SaijikiGroupMint = Color(0xFF8FD8C1)
val SaijikiGroupLilac = Color(0xFFC5C4E9)
val SaijikiGroupFlax = Color(0xFFD8BE94)
val SaijikiGroupAmber = Color(0xFFF2B66D)
val SaijikiGroupSlate = Color(0xFFAEB7D8)
val SaijikiGroupBlossom = Color(0xFFE7A9C1)
val SaijikiGroupMoss = Color(0xFFC3CC91)
val SaijikiGroupShell = Color(0xFFD8C4B6)
val SaijikiGroupMist = Color(0xFF9FD3D8)
val SaijikiGroupLemon = Color(0xFFE6E08F)
val SaijikiGroupPeach = Color(0xFFF4C7A8)
val SaijikiGroupSage = Color(0xFF82BAA7)
val SaijikiGroupLagoon = Color(0xFF5ECAD7)

// --- Status -----------------------------------------------------------------

/** A model download that failed or was cancelled (dark). */
val StatusFailed = Color(0xFFE08A7A)

/** A model that is ready to download (dark). */
val StatusReady = Color(0xFFB8D58A)

/** The wash behind the batch failure summary (dark). */
val FailureSummaryWash = Color(0x22E08A7A)

/** A model download that failed or was cancelled (light). */
val LightStatusFailed = Color(0xFFC04838)

/** A model that is ready to download (light). */
val LightStatusReady = Color(0xFF3E7A38)

/** The wash behind the batch failure summary (light). */
val LightFailureSummaryWash = Color(0x1EC04838)

// --- Surfaces and containers ------------------------------------------------

/** The well behind a dense text input (dark). */
val InputWellSurface = Color(0xFF182225)

/** A settings card's container (dark). */
val SettingsCardSurface = Color(0xFF1B2528)

/** The card that frames the canvas (dark). */
val CanvasPanelSurface = Color(0xFF1B1B1A)

/** A chip that names a published model, and the inset well inside the canvas panel (dark). */
val ChipSurface = Color(0xFF243136)

/** The square that stands in for a lineage node's artwork before it loads (dark). */
val LineagePlaceholderSurface = Color(0xFF2A2622)

/** The well behind a dense text input (light). */
val LightInputWellSurface = Color(0xFFF0F2F0)

/** A settings card's container (light). */
val LightSettingsCardSurface = Color(0xFFFFFFFF)

/** The card that frames the canvas (light). */
val LightCanvasPanelSurface = Color(0xFFEFEEEA)

/** A chip that names a published model, and the inset well inside the canvas panel (light). */
val LightChipSurface = Color(0xFFE7ECEB)

/** The square that stands in for a lineage node's artwork before it loads (light). */
val LightLineagePlaceholderSurface = Color(0xFFE4E2DC)

/** The Server dark theme's route from the origin to a starred work. */
val LineageStarPath = Color(0xFFF0A44F)

/** The ground under exported render text, which reads as paper. */
val RenderTextPaper = Color(0xFFF8F8F6)

/** Ink on that paper. */
val RenderTextInk = Color(0xFF22201D)

/** A history badge that is not selected (dark). */
val HistoryBadgeSurface = Color(0xCC24211E)

/** A mini pill that is not selected (dark). */
val MiniPillSurface = Color(0xDD253338)

/** A history badge that is not selected (light). */
val LightHistoryBadgeSurface = Color(0xD9F6F5F2)

/** A mini pill that is not selected (light). */
val LightMiniPillSurface = Color(0xE6E7ECEB)

/** The paper of a saijiki preview picture's frame (light); the dark one is [ServerCanvasPaperColor]. */
val LightSaijikiPreviewPaper = Color(0xFFFFFDF8)

// --- Borders and hairlines --------------------------------------------------

/** The hairline around a saijiki preview picture (light). */
val LightSaijikiPreviewBorder = Color(0xFFD4D0C8)

/** The hairline around a saijiki preview picture (dark). */
val SaijikiPreviewBorder = Color(0xFF38342F)

/** The hairline around a card, a settings card, and the model asset rows (dark). */
val CardHairline = Color(0xFF34474C)

/** The divider above the bottom navigation bar (dark). */
val BottomNavDivider = Color(0xFF34474C)

/** The hairline around the canvas panel (dark). */
val CanvasPanelHairline = Color(0xFF2C2925)

/** The hairline around the hero card (dark). */
val HeroCardHairline = Color(0x1A000000)

/** The hairline around a card, a settings card, and the model asset rows (light). */
val LightCardHairline = Color(0xFFD5DCDC)

/** The divider above the bottom navigation bar (light). */
val LightBottomNavDivider = Color(0xFFD5DCDC)

/** The hairline around the canvas panel (light). */
val LightCanvasPanelHairline = Color(0xFFD8D5CE)

/** The hairline around the hero card (light). */
val LightHeroCardHairline = Color(0x1F000000)

/** The hairline around a colour swatch, dark enough to read on a pale swatch. */
val SwatchHairline = Color(0x66000000)

/** The ring that marks a selected history tile or nav button (dark). */
val SelectionRing = Color(0x5264DACA)

/** The ring that marks a selected history tile or nav button (light). */
val LightSelectionRing = Color(0x660E7C74)

// --- Overlays and tints -----------------------------------------------------

/** The scrim over the hero card's artwork, behind the overlay buttons. */
val HeroOverlayScrim = Color(0xCC11100F)

/** The hairline around those overlay buttons. */
val HeroOverlayHairline = Color(0x55EDE7DE)

/** The label on those overlay buttons. */
val HeroOverlayInk = Color(0xFFEDE7DE)

/** The wash behind an active row in a selection dialog (dark). */
val ActiveRowTint = Color(0x3364DACA)

/** The wash behind an active settings row (dark). */
val ActiveSettingsRowTint = Color(0x3364DACA)

/** The unfilled part of a progress bar (dark). */
val ProgressTrack = Color(0x3324211E)

/** The wash behind an active row in a selection dialog (light). */
val LightActiveRowTint = Color(0x240E7C74)

/** The wash behind an active settings row (light). */
val LightActiveSettingsRowTint = Color(0x240E7C74)

/** The unfilled part of a progress bar (light). */
val LightProgressTrack = Color(0x33182022)

// --- The empty-canvas sketch ------------------------------------------------
// Three weights of a pale ink, drawn at 72% alpha, so the placeholder reads as a
// pencil study rather than as content.

val CanvasSketchInkLight = Color(0xFFCFC6B6)
val CanvasSketchInkMid = Color(0xFFDED6C9)
val CanvasSketchInkStrong = Color(0xFFD8CFC0)

val LightCanvasSketchInkLight = Color(0xFF6B655D)
val LightCanvasSketchInkMid = Color(0xFF57514A)
val LightCanvasSketchInkStrong = Color(0xFF47423B)

// --- Extended theme palette -------------------------------------------------

@Immutable
data class InkuExtendedColors(
    val isDark: Boolean,
    val onPrimary: Color,
    val onSecondary: Color,
    val serverCanvasArea: Color,
    val serverCanvasBox: Color,
    val statusFailed: Color,
    val statusReady: Color,
    val failureSummaryWash: Color,
    val inputWellSurface: Color,
    val settingsCardSurface: Color,
    val canvasPanelSurface: Color,
    val chipSurface: Color,
    val lineagePlaceholderSurface: Color,
    val historyBadgeSurface: Color,
    val miniPillSurface: Color,
    val cardHairline: Color,
    val bottomNavDivider: Color,
    val canvasPanelHairline: Color,
    val heroCardHairline: Color,
    val selectionRing: Color,
    val activeRowTint: Color,
    val activeSettingsRowTint: Color,
    val progressTrack: Color,
    val canvasSketchInkLight: Color,
    val canvasSketchInkMid: Color,
    val canvasSketchInkStrong: Color,
)

val DarkInkuExtendedColors = InkuExtendedColors(
    isDark = true,
    onPrimary = InkOnPrimary,
    onSecondary = InkOnSecondary,
    serverCanvasArea = ServerCanvasAreaColor,
    serverCanvasBox = ServerCanvasBoxColor,
    statusFailed = StatusFailed,
    statusReady = StatusReady,
    failureSummaryWash = FailureSummaryWash,
    inputWellSurface = InputWellSurface,
    settingsCardSurface = SettingsCardSurface,
    canvasPanelSurface = CanvasPanelSurface,
    chipSurface = ChipSurface,
    lineagePlaceholderSurface = LineagePlaceholderSurface,
    historyBadgeSurface = HistoryBadgeSurface,
    miniPillSurface = MiniPillSurface,
    cardHairline = CardHairline,
    bottomNavDivider = BottomNavDivider,
    canvasPanelHairline = CanvasPanelHairline,
    heroCardHairline = HeroCardHairline,
    selectionRing = SelectionRing,
    activeRowTint = ActiveRowTint,
    activeSettingsRowTint = ActiveSettingsRowTint,
    progressTrack = ProgressTrack,
    canvasSketchInkLight = CanvasSketchInkLight,
    canvasSketchInkMid = CanvasSketchInkMid,
    canvasSketchInkStrong = CanvasSketchInkStrong,
)

val LightInkuExtendedColors = InkuExtendedColors(
    isDark = false,
    onPrimary = InkLightOnPrimary,
    onSecondary = InkLightOnSecondary,
    serverCanvasArea = LightServerCanvasAreaColor,
    serverCanvasBox = LightServerCanvasBoxColor,
    statusFailed = LightStatusFailed,
    statusReady = LightStatusReady,
    failureSummaryWash = LightFailureSummaryWash,
    inputWellSurface = LightInputWellSurface,
    settingsCardSurface = LightSettingsCardSurface,
    canvasPanelSurface = LightCanvasPanelSurface,
    chipSurface = LightChipSurface,
    lineagePlaceholderSurface = LightLineagePlaceholderSurface,
    historyBadgeSurface = LightHistoryBadgeSurface,
    miniPillSurface = LightMiniPillSurface,
    cardHairline = LightCardHairline,
    bottomNavDivider = LightBottomNavDivider,
    canvasPanelHairline = LightCanvasPanelHairline,
    heroCardHairline = LightHeroCardHairline,
    selectionRing = LightSelectionRing,
    activeRowTint = LightActiveRowTint,
    activeSettingsRowTint = LightActiveSettingsRowTint,
    progressTrack = LightProgressTrack,
    canvasSketchInkLight = LightCanvasSketchInkLight,
    canvasSketchInkMid = LightCanvasSketchInkMid,
    canvasSketchInkStrong = LightCanvasSketchInkStrong,
)

fun inkuExtendedColors(darkTheme: Boolean): InkuExtendedColors =
    if (darkTheme) DarkInkuExtendedColors else LightInkuExtendedColors

val LocalInkuColors = staticCompositionLocalOf { DarkInkuExtendedColors }
