package app.inku.mobile.ui.settings

import app.inku.mobile.data.db.productFile
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.svgLimitDraftAfterRestore
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The limits page's "Restore defaults" (2026-12-07, Swift OperationalLimitsView.swift:65-66,
 * Web RenderLimitsSettings.svelte:86-90): the field goes back to the default, and nothing is saved.
 */
class LimitsRestoreDefaultsTest {
    private val app by lazy { productFile("android/app/src/main/java/app/inku/mobile/ui/InkuApp.kt").readText() }

    /** The default is the core's, the same value Swift's `SVGGenerationLimit.recommendedMiB` reads. */
    @Test fun theFieldGoesBackToTheCoresDefault() {
        val core = SavedWorkCore.call(JSONObject().put("action", "pipeline_defaults")).getJSONObject("svg").getInt("default_mib")
        assertEquals(core.toString(), svgLimitDraftAfterRestore())
    }

    @Test fun restoringFillsTheFieldAndSavesNothing() {
        val page = app.substringAfter("private fun LimitsSettingsPanel(").substringBefore("\n}\n")
        val reset = page.substringAfter("InkuTooltip(S.tooltipRenderLimitsReset)").substringBefore("\n                }\n")
        assertTrue(reset.contains("text = S.settingsRenderLimitsReset, icon = \"btn-discard\""))
        assertTrue(reset.contains("onClick = { value = svgLimitDraftAfterRestore() }"))
        // Only Save writes the setting.
        assertFalse(reset.contains("viewModel."))
        assertEquals(1, Regex("""viewModel\.setMaxSvgMiB\(""").findAll(page).count())
        assertTrue(page.contains("text = S.save, icon = \"btn-save\""))
        // The tooltip follows the tooltips switch.
        val tooltip = app.substringAfter("internal fun InkuTooltip(").substringBefore("\n}\n")
        assertTrue(tooltip.contains("enableUserInput = LocalShowTooltips.current"))
    }
}
