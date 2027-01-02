package app.inku.mobile.ui.home

import org.junit.Assert.assertEquals
import org.junit.Test

class QuickDrawTest {

    @Test
    fun countDescriptionMeterCountsNonWhitespaceCharsAndNonBlankLines() {
        assertEquals(DescriptionMeter(0, 0), countDescriptionMeter("   \n  "))
        assertEquals(DescriptionMeter(5, 2), countDescriptionMeter("春 の\n\n風 が 吹"))
        assertEquals(DescriptionMeter(0, 0), countDescriptionMeter("\ufeff\u0085\u2028\u3000\u2029"))
        assertEquals(DescriptionMeter(4, 4), countDescriptionMeter("\ufeff雪\r\n海\u0085山\u2028\ufeff\u2029空\ufeff"))
        assertEquals(DescriptionMeter(4, 1), countDescriptionMeter("\ufeff\u001c\u200b\u180e\u2060\ufeff"))
        assertEquals(DescriptionMeter(2, 1), countDescriptionMeter("🌸\uD83F\uDEFF"))
    }
}
