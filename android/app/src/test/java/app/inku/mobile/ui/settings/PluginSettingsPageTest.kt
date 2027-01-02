package app.inku.mobile.ui.settings

import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.settingsPaneIcon
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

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
    fun pluginSettingsIcon() {
        assertEquals("set-plugins", settingsPaneIcon(SettingsPane.Plugins))
    }
}
