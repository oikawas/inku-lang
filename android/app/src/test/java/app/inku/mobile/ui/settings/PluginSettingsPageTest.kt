package app.inku.mobile.ui.settings

import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import app.inku.mobile.ui.pluginStatusText
import app.inku.mobile.ui.settingsPaneIcon
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Plan 2d-3: the plugin page's words and where it sits. */
class PluginSettingsPageTest {
    private fun problem(code: String, path: String = "", detail: String = "") =
        JSONObject().put("code", code).put("path", path).put("detail", detail)

    @Test
    fun problemsReadAsSwiftWritesThem() {
        assertEquals(97, PluginPackageProblems.size)
        assertEquals("words[0].preview 絵（preview）は zip の中の PNG を名指します。JSON だけのファイルでは使えません。",
            PluginPackageProblems.text(problem("preview_needs_zip", "words[0].preview"), english = false))
        assertEquals("The zip is too large.（16777216）",
            PluginPackageProblems.text(problem("archive_too_large", detail = "16777216"), english = true))
        assertEquals("some_new_code", PluginPackageProblems.text(problem("some_new_code"), english = true))
        assertEquals("package.json が UTF-8 ではありません。", PluginPackageProblems.failure("not_utf8", english = false))
        assertEquals("plugin_package_busy", PluginPackageProblems.failure("plugin_package_busy", english = false))
    }

    @Test
    fun statusLinesInBothLanguages() {
        assertEquals("Sky.nihonga を追加しました。新しい作品で使え、歳時記にも出ます。",
            pluginStatusText(PluginSettingsStatus.Installed("Sky.nihonga"), InkuStringsJa))
        assertEquals("Deleted Sky.nihonga.", pluginStatusText(PluginSettingsStatus.Deleted("Sky.nihonga"), InkuStringsEn))
        assertEquals("次に作る作品で無効にしました。", pluginStatusText(PluginSettingsStatus.Switched("Nature.leaves", false), InkuStringsJa))
        assertEquals("Enabled for new works.", pluginStatusText(PluginSettingsStatus.Switched("Nature.leaves", true), InkuStringsEn))
        assertEquals("収録プラグインはありません。", InkuStringsJa.settingsPluginsEmpty)
        assertEquals("No bundled plugins.", InkuStringsEn.settingsPluginsEmpty)
        assertEquals("語の一覧（4）", InkuStringsJa.settingsPluginWords(4))
    }

    @Test
    fun thePageHasItsIconsAndTheBundledCardMovedHere() {
        assertEquals("set-plugins", settingsPaneIcon(SettingsPane.Plugins))
        val app = File("src/main/java/app/inku/mobile/ui/InkuApp.kt").readText()
        val page = app.substringAfter("private fun PluginSettingsPanel(").substringBefore("\n}\n")
        assertTrue(page.contains("icon = \"btn-refresh\""))
        assertTrue(page.contains("viewModel.pluginSettings"))
        val misc = app.substringAfter("private fun MiscSettingsPanel(").substringBefore("\n}\n")
        assertFalse(misc.contains("Plugin"))
        assertFalse(app.contains("BundledPluginDetails"))
    }
}
