package app.inku.mobile.render

import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SvgOutputLimitRefusalTest {
    @Test
    fun savedRenderLimitKeepsTheExistingMessageForBothCoreCodes() {
        for (code in listOf("svg_output_too_large", "output_too_large")) {
            val failure = SvgOutputLimit.renderRefusal(code, SvgOutputLimit.CONSUMER_BYTES, generatedWork = false)
            assertNull(failure.detail)
            assertEquals(InkuStringsJa.savedRenderRefused("output_too_large"), failure.text(InkuStringsJa))
            assertEquals(InkuStringsEn.savedRenderRefused("output_too_large"), failure.text(InkuStringsEn))
        }
    }
}
