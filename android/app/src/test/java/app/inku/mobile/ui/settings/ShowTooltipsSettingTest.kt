package app.inku.mobile.ui.settings

import app.inku.mobile.data.db.productFile
import app.inku.mobile.ui.SETTING_KEY_SHOW_TOOLTIPS
import app.inku.mobile.ui.parseShowTooltips
import app.inku.mobile.ui.showTooltipsSetting
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The tooltips switch (2026-12-07, Swift `showTooltips`, Web `tooltips_enabled`).
 * The screens need a device, so where the switch reaches is read in the sources,
 * as InkuIconWiringTest does.
 */
class ShowTooltipsSettingTest {
    private fun source(relative: String): String =
        productFile("android/app/src/main/java/app/inku/mobile/ui/$relative").readText()

    private val app by lazy { source("InkuApp.kt") }
    private val viewModel by lazy { source("InkuViewModel.kt") }

    @Test fun theSettingIsStoredAndReadBack() {
        assertEquals("show_tooltips", SETTING_KEY_SHOW_TOOLTIPS)
        assertEquals("""{"enabled":false}""", showTooltipsSetting(false))
        assertFalse(parseShowTooltips(showTooltipsSetting(false)))
        assertTrue(parseShowTooltips(showTooltipsSetting(true)))
        // One who never chose, or a value that cannot be read, has the tooltips on.
        assertTrue(parseShowTooltips(null))
        assertTrue(parseShowTooltips("{}"))
        assertTrue(parseShowTooltips("not json"))
    }

    @Test fun theViewModelSavesTheSwitchAndReadsItAtStart() {
        val setter = viewModel.substringAfter("fun setShowTooltips(").substringBefore("\n    }\n")
        assertTrue(setter.contains("showTooltips = enabled"))
        assertTrue(setter.contains("persistSetting(SETTING_KEY_SHOW_TOOLTIPS, showTooltipsSetting(enabled))"))
        val restore = viewModel.substringAfter("private suspend fun restorePersistedSettings()").substringBefore("\n    }\n")
        assertTrue(restore.contains("settings[SETTING_KEY_SHOW_TOOLTIPS]?.let(::parseShowTooltips)"))
        assertTrue(restore.contains("showTooltips = showTooltips,"))
    }

    /** Every tooltip in the app follows the switch, and none is taken out of the tree to do so. */
    @Test fun everyTooltipBoxFollowsTheSwitch() {
        assertTrue(app.contains("LocalShowTooltips provides state.showTooltips"))
        val root = productFile("android/app/src/main/java/app/inku/mobile")
        val boxes = root.walkTopDown().filter { it.extension == "kt" }.flatMap { file ->
            val text = file.readText()
            Regex("""\bTooltipBox\(""").findAll(text).map { match ->
                // A call's arguments end at the first line that closes it.
                file.name to text.substring(match.range.first, text.indexOf("\n    )", match.range.first).takeIf { it > 0 } ?: text.length)
            }
        }.toList()
        assertTrue("the four boxes are found", boxes.size >= 4)
        boxes.forEach { (file, call) ->
            assertTrue("$file: $call", call.contains("enableUserInput = LocalShowTooltips.current"))
        }
        assertFalse(Regex("""if \([^)]*showTooltips[^)]*\)\s*\{?\s*\w*TooltipBox""").containsMatchIn(app))
        assertFalse(Regex("""if \([^)]*LocalShowTooltips""").containsMatchIn(app))
    }

    @Test fun theDisplayPageHasTheSwitchWithItsIcon() {
        val page = app.substringAfter("private fun MiscSettingsPanel(").substringBefore("\n}\n")
        val card = page.substringAfter("SettingsCard(S.tooltipsSetting").substringBefore("\n        }\n")
        assertTrue(card.contains("checked = state.showTooltips"))
        assertTrue(card.contains("onCheckedChange = viewModel::setShowTooltips"))
        assertTrue(card.contains("""if (state.showTooltips) "rail-tooltips-on" else "rail-tooltips-off""""))
    }
}
