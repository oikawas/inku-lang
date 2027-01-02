package app.inku.mobile.ui.settings

import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.svgLimitDraftAfterRestore
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The limits page's "Restore defaults" (2026-12-07, Swift OperationalLimitsView.swift:65-66,
 * Web RenderLimitsSettings.svelte:86-90): the field goes back to the default, and nothing is saved.
 */
class LimitsRestoreDefaultsTest {

    /** The default is the core's, the same value Swift's `SVGGenerationLimit.recommendedMiB` reads. */
    @Test fun theFieldGoesBackToTheCoresDefault() {
        val core = SavedWorkCore.call(JSONObject().put("action", "pipeline_defaults")).getJSONObject("svg").getInt("default_mib")
        assertEquals(core.toString(), svgLimitDraftAfterRestore())
    }
}
