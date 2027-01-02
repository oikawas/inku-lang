package app.inku.mobile.ui.phone

import app.inku.mobile.ui.sourceSection
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneSettingsStrings
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PhoneSettingsPageTest {
    /** Swift `PhoneSettingsTests`: the pages, their order and their names. */
    @Test
    fun theListHasTheIPhonesPagesInItsOrder() {
        val ja = phoneSettingsStrings(UiLanguage.Ja)
        val en = phoneSettingsStrings(UiLanguage.En)
        assertEquals(listOf("文字の大きさと描画の動き", "描くときのデフォルト", "例文", "モデル設定", "ChatGPT でサインイン", "共有カードと電子透かし", "データ", "inkuについて"),
            PHONE_SETTINGS_PAGES.map { phoneSettingsTitle(it, ja, InkuStringsJa) })
        assertEquals(PHONE_SETTINGS_PAGES.size, PHONE_SETTINGS_PAGES.map { phoneSettingsTitle(it, en, InkuStringsEn) }.toSet().size)
        assertEquals(listOf(DrawDefaultPurpose.Describe, DrawDefaultPurpose.Image), PHONE_DRAW_PURPOSES)
    }

    /** The demo above all: nothing on these screens could stop it. */
    @Test
    fun aPageTheseScreensDoNotHaveIsTheList() {
        for (pane in listOf(SettingsPane.Demo, SettingsPane.Plugins, SettingsPane.Limits, SettingsPane.Image, SettingsPane.Saijiki, null)) {
            assertEquals(SettingsPane.Home, phoneSettingsPane(pane))
        }
        for (pane in PHONE_SETTINGS_PAGES + SettingsPane.DrawingLog) assertEquals(pane, phoneSettingsPane(pane))
        val sources = File("src/main/java/app/inku/mobile/ui/phone").walk().filter { it.extension == "kt" }.map { it.readText() }.toList()
        assertTrue(sources.isNotEmpty())
        for (name in listOf("DemoSettingsPanel", "PluginSettingsPanel", " SettingsPanel(", "startDemo")) {
            assertFalse(name, sources.any { name in it })
        }
    }

    /** The two `when`s of the page end in `else`: a page missing there would show the list under its name. */
    @Test
    fun everyPageOfTheListHasItsOwnContentAndTitle() {
        val page = File("src/main/java/app/inku/mobile/ui/phone/PhoneSettingsPage.kt").readText()
        val content = sourceSection(sourceSection(page, "fun PhoneSettingsPage(", "\n}\n"), "when (pane) {", "else -> SettingsList(")
        val list = phoneSettingsTitle(SettingsPane.Home, phoneSettingsStrings(UiLanguage.Ja), InkuStringsJa)
        for (pane in PHONE_SETTINGS_PAGES) {
            assertTrue("$pane", "SettingsPane.$pane ->" in content)
            assertNotEquals("$pane", list, phoneSettingsTitle(pane, phoneSettingsStrings(UiLanguage.Ja), InkuStringsJa))
        }
    }

    @Test
    fun backGoesFromAPageToTheListAndOut() {
        assertEquals(SettingsPane.DataManagement, phoneSettingsParent(SettingsPane.DrawingLog))
        PHONE_SETTINGS_PAGES.forEach { assertEquals(SettingsPane.Home, phoneSettingsParent(it)) }
        assertNull(phoneSettingsParent(SettingsPane.Home))
    }
}
