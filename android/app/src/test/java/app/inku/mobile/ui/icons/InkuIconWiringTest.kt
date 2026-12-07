package app.inku.mobile.ui.icons

import app.inku.mobile.data.db.productFile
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

    /** Every icon name the screens pass is one the table has. */
    @Test fun everyNameUsedIsInTheTable() {
        val root = productFile("android/app/src/main/java/app/inku/mobile/ui")
        val literal = Regex(""""([a-z]+(?:-[a-z0-9]+)+)"""")
        val prefixes = listOf("tab-", "label-", "btn-", "menu-", "lib-", "set-", "rail-", "history-", "nav-", "route-", "drawing-", "color-catalog", "lift-", "svg-")
        val used = root.walkTopDown().filter { it.extension == "kt" && it.name != "InkuIcon.kt" }.flatMap { file ->
            file.readLines().filter { line -> listOf("InkuIcon", "IconBeside", "icon", "Icon(", " -> \"", " to \"").any(line::contains) }
                .flatMap { line -> literal.findAll(line).map { it.groupValues[1] } }
                .filter { name -> prefixes.any(name::startsWith) }
        }.toSet()
        assertTrue(used.size > 60)
        assertEquals(emptySet<String>(), used - names)
    }
}
