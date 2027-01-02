package app.inku.mobile.ui.icons

import app.inku.mobile.ui.sourceSection
import app.inku.mobile.data.db.productFile
import app.inku.mobile.data.model.DerivationKindRegistry
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.DERIVATION_KIND_ICON
import app.inku.mobile.ui.SAIJIKI_CATEGORY_ICON
import app.inku.mobile.ui.derivationKindIcon
import app.inku.mobile.ui.saijikiCategoryIcon
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.settingsPaneIcon
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class InkuIconWiringTest {
    private fun source(relative: String): String =
        productFile("android/app/src/main/java/app/inku/mobile/ui/$relative").readText()

    private val app by lazy { source("InkuApp.kt") }

    private val names: Set<String> by lazy {
        val raw = JSONObject(File(checkNotNull(System.getProperty("inku.icons"))).readText())
        listOf("icons16", "icons22").flatMap { raw.getJSONObject(it).keys().asSequence().toList() }.toSet()
    }

    @Test fun settingsIconsExistInTheTable() {
        SettingsPane.entries.filter { it != SettingsPane.Home }.forEach { pane ->
            val icon = settingsPaneIcon(pane)
            // A heading draws only a 22 shape, and every page has one.
            val raw = JSONObject(File(checkNotNull(System.getProperty("inku.icons"))).readText())
            assertTrue("$pane: $icon", icon != null && raw.getJSONObject("icons22").has(icon))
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
                "placement_change" to "btn-change-layout",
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
        assertEquals(25, kinds.size)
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

    @Test fun everySaijikiCategoryHeadingHasItsIcon() {
        assertEquals(
            mapOf(
                "katachi" to "saijiki-katachi", "tezawari" to "menu-tool",
                "tsuranari" to "saijiki-tsuranari", "omote" to "saijiki-omote", "sabaki" to "saijiki-sabaki",
                "kime" to "saijiki-kime", "ji" to "menu-ground", "iro" to "saijiki-iro", "yuragi" to "saijiki-yuragi",
                "ugoki" to "saijiki-ugoki", "jun" to "saijiki-jun",
                "futosa" to "saijiki-futosa", "kotei" to "saijiki-kotei", "aida" to "saijiki-aida",
            ),
            SAIJIKI_CATEGORY_ICON,
        )
        val icons16 = JSONObject(File(checkNotNull(System.getProperty("inku.icons"))).readText()).getJSONObject("icons16")
        SAIJIKI_CATEGORY_ICON.values.forEach { assertTrue(it, icons16.has(it)) }
        // Every category Android lists, aida among them, has its icon; an unknown one has none.
        assertEquals(SAIJIKI_CATEGORY_ICON.keys, SaijikiGenerated.CATEGORIES.map { it.key }.toSet())
        assertEquals(null, saijikiCategoryIcon("a_category_from_a_newer_server"))
        val heading = sourceSection(app, "internal fun SaijikiCategoryHeading(", "\n}\n")
        assertTrue(heading.contains("IconBeside(icon)"))
        val window = sourceSection(source("phone/PhoneWordWindow.kt"), "internal fun PhoneWordWindow(", "\n}\n")
        assertTrue(window.contains("SaijikiCategoryHeading(group.key,"))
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
