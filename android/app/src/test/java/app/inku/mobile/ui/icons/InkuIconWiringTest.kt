package app.inku.mobile.ui.icons

import app.inku.mobile.data.db.productFile
import app.inku.mobile.data.model.DerivationKindRegistry
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.DERIVATION_KIND_ICON
import app.inku.mobile.ui.SAIJIKI_CATEGORY_ICON
import app.inku.mobile.ui.derivationKindIcon
import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import app.inku.mobile.ui.saijikiCategoryIcon
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.WORK_CONDITION_ICON
import app.inku.mobile.ui.settingsPaneIcon
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Where the Inku icons are placed (the author, 2026-12-07): the screens need a
 * device to run, so the sources are read, as NavigationReviewWiringTest does.
 * Only the main places are held: the star, the ‹ › and × buttons, and the
 * settings list and headings.
 */
class InkuIconWiringTest {
    private fun source(relative: String): String =
        productFile("android/app/src/main/java/app/inku/mobile/ui/$relative").readText()

    private val app by lazy { source("InkuApp.kt") }

    private val names: Set<String> by lazy {
        val raw = JSONObject(File(checkNotNull(System.getProperty("inku.icons"))).readText())
        listOf("icons16", "icons22").flatMap { raw.getJSONObject(it).keys().asSequence().toList() }.toSet()
    }

    private fun body(text: String, start: String, end: String): String {
        val from = text.indexOf(start)
        val to = text.indexOf(end, from + start.length)
        assertTrue("$start not found", from >= 0 && to > from)
        return text.substring(from, to)
    }

    @Test fun theStarIsAnIconNotACharacter() {
        listOf("InkuApp.kt", "home/LibraryHome.kt", "viewer/WorkViewer.kt").forEach { file ->
            val text = source(file)
            assertFalse(file, text.contains("\"★\" else \"☆\""))
            assertFalse(file, Regex("""Text\("★"""").containsMatchIn(text))
            assertTrue(file, text.contains("\"btn-star-filled\""))
        }
    }

    @Test fun theFullScreensArrowsAndCloseAreIcons() {
        val controls = body(app, "PresentationControlButton(S.close", "PresentationControlButton(S.description")
        assertTrue(controls.contains("icon = \"btn-close\""))
        assertTrue(controls.contains("icon = \"nav-chevron-left\""))
        assertTrue(controls.contains("icon = \"nav-chevron-right\""))
        assertFalse(Regex("""PresentationControlButton\("[×‹›]"""").containsMatchIn(app))
        // The work viewer's close and the close buttons that were a × or ✕.
        assertFalse(source("viewer/WorkViewer.kt").contains("Text(\"‹\""))
        listOf("home/QuickDrawViews.kt", "home/LibraryHome.kt").forEach { file ->
            assertFalse(file, Regex("""Text\("[×✕]"""").containsMatchIn(source(file)))
        }
        assertFalse(app.contains("Text(\"✕\")"))
    }

    @Test fun theSettingsListAndHeadingsDrawTheirIcons() {
        val item = body(app, "private fun SettingsListItem(", "\n}\n")
        assertFalse(item.contains("mark"))
        assertTrue(item.contains("InkuIcon("))
        assertFalse(Regex("""SettingsListItem\(\s*mark""").containsMatchIn(app))
        assertTrue(body(app, "private fun SettingsHeader(", "\n}\n").contains("SettingsHeadingTitle("))
        assertTrue(body(app, "internal fun SettingsHeadingTitle(", "\n}\n").contains("heading = true"))
        listOf("settings/DrawDefaultsPanel.kt", "settings/DrawingLogPanel.kt").forEach { file ->
            assertTrue(file, source(file).contains("SettingsHeadingTitle(SettingsPane."))
        }
        SettingsPane.entries.filter { it != SettingsPane.Home }.forEach { pane ->
            val icon = settingsPaneIcon(pane)
            // A heading draws only a 22 shape, and every page has one.
            val raw = JSONObject(File(checkNotNull(System.getProperty("inku.icons"))).readText())
            assertTrue("$pane: $icon", icon != null && raw.getJSONObject("icons22").has(icon))
        }
    }

    @Test fun theStripDrawsWebsGlyphsAndKeepsTheWords() {
        assertEquals(
            mapOf(
                "canvas_aspect" to "canvas", "models" to "drawing-model", "catalog" to "color-catalog", "route" to "draw-route",
                "sketch" to "sketch", "composition" to "composition", "wild" to "lift-stroke-limit", "svg_size" to "svg-size", "created" to "created",
            ),
            WORK_CONDITION_ICON,
        )
        assertTrue(source("WorkConditionStrip.kt").contains("InkuIcon(icon, contentDescription = label"))
    }

    /**
     * The bottom navigation draws all four destinations as Inku icons (extra-v5
     * btn-camera for the camera), none by hand, and the library's camera button
     * is btn-camera instead of a ◎, its name kept on the button.
     */
    @Test fun theBottomNavigationAndTheCameraButtonAreIcons() {
        val nav = body(app, "private fun NavButton(", "\n}\n")
        assertTrue(nav.contains("InkuIcon("))
        assertTrue(nav.contains("bottomNavigationIcon(destination)"))
        assertFalse(app.contains("NavigationMark"))
        val icons = body(app, "private fun bottomNavigationIcon(", "\n}\n")
        assertTrue(icons.contains("BottomNavigationDestination.Write -> \"tab-describe\""))
        assertTrue(icons.contains("BottomNavigationDestination.Camera -> \"btn-camera\""))
        assertTrue(icons.contains("BottomNavigationDestination.History -> \"lib-thumbs\""))
        assertTrue(icons.contains("BottomNavigationDestination.Settings -> \"rail-settings\""))
        assertTrue("btn-camera" in names)

        val home = source("home/LibraryHome.kt")
        val camera = body(home, ".testTag(HOME_CAMERA_BUTTON_TAG)", "\n                }\n")
        assertTrue(camera.contains("contentDescription = cameraLabel"))
        assertTrue(camera.contains("InkuIcon(\"btn-camera\""))
        assertFalse(home.contains("Text(\"◎\""))
    }

    /**
     * The extra-v6 buttons (the author, 2026-12-09): the four "⋯" are btn-more,
     * the export and full-screen marks ⬆ and ⛶ became pictures beside the
     * words, the caption toggles draw btn-caption, and the model filter has the
     * funnel, filled while a model is chosen.
     */
    @Test fun theExtraV6ButtonsAreIcons() {
        val home = source("home/LibraryHome.kt")
        val viewer = source("viewer/WorkViewer.kt")
        listOf("InkuApp.kt" to app, "home/LibraryHome.kt" to home, "viewer/WorkViewer.kt" to viewer).forEach { (file, text) ->
            assertFalse(file, text.contains("Text(\"⋯\""))
            assertTrue(file, text.contains("InkuIcon(\"btn-more\"") || text.contains("icon = \"btn-more\""))
        }
        assertFalse(app.contains("PresentationControlButton(\"⋯\""))
        assertTrue(app.contains("PresentationControlButton(S.libraryMenuDescription, icon = \"btn-more\""))
        assertTrue(app.contains("PresentationControlButton(S.description, icon = \"btn-caption\""))
        assertTrue(app.contains("MiniPill(text = S.exportButton, icon = \"btn-export\""))
        assertTrue(app.contains("IconBeside(\"btn-presentation\") { Text(S.fullScreen) }"))
        assertTrue(app.contains("leadingIcon = { InkuIconSlot(\"btn-export\") }"))
        assertTrue(viewer.contains("leadingIcon = { InkuIconSlot(\"btn-export\") }"))
        assertTrue(viewer.contains("leadingIcon = { InkuIconSlot(\"btn-caption\") }"))
        val filter = body(home, "private fun LibraryModelFilterMenu(", "\n}\n")
        assertTrue(filter.contains("InkuIcon(if (active) \"btn-filter-active\" else \"btn-filter\", tint = color)"))
        listOf(InkuStringsJa, InkuStringsEn).forEach { strings ->
            listOf(strings.exportButton, strings.fullScreen).forEach { words ->
                assertFalse(words, words.contains("⬆") || words.contains("⛶"))
            }
        }
    }

    /**
     * The change badge of a lineage edge (extra-v6, 2026-12-09, author: "Swift
     * と同じに全種"): Swift's `LineageChange.icon(_:)` with the eight extra-v6
     * kinds on their `change-*`, the origin a flag and every other kind the
     * circled question mark.
     */
    @Test fun everyDerivationKindHasAChangeBadgeInTheTable() {
        assertEquals(
            mapOf(
                "catalog_change" to "color-catalog", "color_arrangement_change" to "label-color-scheme",
                "ground_change" to "menu-ground", "tool_change" to "menu-tool", "touch_change" to "menu-tool",
                "layout_change" to "btn-change-layout", "ddl_edit" to "btn-ddl-editor", "description_edit" to "tab-describe",
                "composition_form_change" to "btn-change-comp", "sketch_grain_change" to "sketch",
                "model_comparison" to "drawing-model", "replay" to "btn-replay-ddl", "canvas_aspect_change" to "canvas",
                "laws_change" to "label-laws", "reinterpretation" to "change-reinterpretation",
                "language_comparison" to "change-language", "canvas_fit" to "change-canvas-fit",
                "chunk_move" to "change-chunk-move", "render_engine_change" to "change-render-engine",
                "external_seed_change" to "change-seed", "renga_reply" to "change-renga", "variation" to "change-variation",
            ),
            DERIVATION_KIND_ICON,
        )
        val kinds = DerivationKindRegistry.allKinds
        assertEquals(24, kinds.size)
        // Every kind the core knows draws a glyph the table has; only the two
        // with no glyph of their own fall to the question mark.
        kinds.forEach { kind -> assertTrue("$kind: ${derivationKindIcon(kind)}", derivationKindIcon(kind) in names) }
        assertEquals(setOf("age_change", "hacho_change"), kinds.filter { derivationKindIcon(it) == "change-unknown" }.toSet())
        assertEquals(emptySet<String>(), DERIVATION_KIND_ICON.keys - kinds.toSet())
        // The origin is the node no edge points at, as derivationKindLabel has it.
        assertEquals("change-origin", derivationKindIcon(null))
        assertEquals("change-origin", derivationKindIcon(""))
        assertEquals("change-unknown", derivationKindIcon("a_kind_from_a_newer_server"))
        assertTrue("change-origin" in names && "change-unknown" in names)
    }

    /** The lineage card and the detail sheet's three places draw the same badge and name. */
    @Test fun theCardAndTheDetailSheetShareTheBadge() {
        assertTrue(app.contains("IconBeside(derivationKindIcon(derivationKind)) {"))
        val sheet = source("lineage/LineageEnhancements.kt")
        assertTrue(sheet.contains("derivationKindLabel(parentEdge?.derivationKind), icon = derivationKindIcon(parentEdge?.derivationKind)"))
        assertTrue(sheet.contains("IconBeside(derivationKindIcon(kind)"))
        assertTrue(sheet.contains("Text(derivationKindLabel(kind)"))
        assertFalse(sheet.contains("subtitle = parentEdge.derivationKind"))
        assertFalse(sheet.contains("subtitle = edge.derivationKind"))
    }

    /**
     * The saijiki's category headings (the author, 2026-12-10): the design data
     * 2026-12-10-saijiki-v2 `category_mapping`, 18 categories, each drawing a
     * 16 shape the table has; both lists, and the settings page's Saijiki tab
     * (2026-12-11), draw the heading through one place.
     */
    @Test fun everySaijikiCategoryHeadingHasItsIcon() {
        assertEquals(
            mapOf(
                "katachi" to "saijiki-katachi", "katamuki" to "saijiki-katamuki", "tezawari" to "menu-tool",
                "tsuranari" to "saijiki-tsuranari", "omote" to "saijiki-omote", "sabaki" to "saijiki-sabaki",
                "kime" to "saijiki-kime", "ji" to "menu-ground", "iro" to "saijiki-iro", "yuragi" to "saijiki-yuragi",
                "basho" to "saijiki-basho", "ugoki" to "saijiki-ugoki", "jun" to "saijiki-jun", "wariai" to "saijiki-wariai",
                "futosa" to "saijiki-futosa", "ookisa" to "saijiki-ookisa", "kotei" to "saijiki-kotei", "aida" to "saijiki-aida",
            ),
            SAIJIKI_CATEGORY_ICON,
        )
        val icons16 = JSONObject(File(checkNotNull(System.getProperty("inku.icons"))).readText()).getJSONObject("icons16")
        SAIJIKI_CATEGORY_ICON.values.forEach { assertTrue(it, icons16.has(it)) }
        // Every category Android lists, aida among them, has its icon; an unknown one has none.
        assertEquals(SAIJIKI_CATEGORY_ICON.keys, SaijikiGenerated.CATEGORIES.map { it.key }.toSet())
        assertEquals(null, saijikiCategoryIcon("a_category_from_a_newer_server"))
        val heading = body(app, "internal fun SaijikiCategoryHeading(", "\n}\n")
        assertTrue(heading.contains("IconBeside(icon)"))
        assertTrue(body(app, "private fun DdlVocabularyBar(", "\n}\n").contains("SaijikiCategoryHeading(\n"))
        assertTrue(body(app, "private fun SaijikiPanel(", "\n}\n").contains("SaijikiCategoryHeading(group.key, "))
        // The settings page's Saijiki tab keeps its card heading's type, the name and count in one line.
        val settingsTab = body(source("settings/ManagementPanels.kt"), "internal fun SaijikiAndUnreadPanel(", "\n}\n")
        assertTrue(settingsTab.contains("SaijikiCategoryHeading(\n                                    cat.key,\n"))
        assertTrue(settingsTab.contains("style = MaterialTheme.typography.titleSmall,\n                                    color = Color.Unspecified,\n                                    fontWeight = FontWeight.Medium,"))
    }

    /** Every icon name the screens pass is one the table has. */
    @Test fun everyNameUsedIsInTheTable() {
        val root = productFile("android/app/src/main/java/app/inku/mobile/ui")
        val literal = Regex(""""([a-z]+(?:-[a-z0-9]+)+)"""")
        val prefixes = listOf("tab-", "label-", "btn-", "menu-", "lib-", "set-", "rail-", "history-", "nav-", "route-", "drawing-", "color-catalog", "lift-", "svg-", "change-", "saijiki-")
        val used = root.walkTopDown().filter { it.extension == "kt" && it.name != "InkuIcon.kt" }.flatMap { file ->
            file.readLines().filter { line -> listOf("InkuIcon", "IconBeside", "icon", "Icon(", " -> \"", " to \"").any(line::contains) }
                .flatMap { line -> literal.findAll(line).map { it.groupValues[1] } }
                .filter { name -> prefixes.any(name::startsWith) }
        }.toSet()
        assertTrue(used.size > 60)
        assertEquals(emptySet<String>(), used - names)
    }
}
