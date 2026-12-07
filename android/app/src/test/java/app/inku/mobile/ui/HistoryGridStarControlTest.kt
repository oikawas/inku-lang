package app.inku.mobile.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class HistoryGridStarControlTest {
    @Test
    fun starredWorkShowsFilledStar() {
        assertEquals("btn-star-filled", historyGridStarIcon(starred = true))
    }

    @Test
    fun unstarredWorkShowsEmptyStar() {
        assertEquals("btn-star", historyGridStarIcon(starred = false))
    }
}
