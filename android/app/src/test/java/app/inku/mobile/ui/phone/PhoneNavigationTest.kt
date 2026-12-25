package app.inku.mobile.ui.phone

import app.inku.mobile.ui.SettingsPane
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PhoneNavigationTest {
    private fun entry(series: String, workId: String = series + "1") = PhoneViewingOrder.Entry(series, workId)
    private val acted = mutableListOf<PhoneRunBand>()
    private val navigation = PhoneNavigation(listed = { listOf(entry("a"), entry("b"), entry("c")) }, act = acted::add)
    private val state get() = navigation.state.value

    @Test
    fun aPageClosesOnceWithWhatItOpened() {
        val sky = PhoneRoute.Instructions("a1", "空")
        navigation.openWork(entry("a"))
        navigation.open(sky); navigation.open(sky); navigation.open(PhoneRoute.Saijiki)
        assertEquals(listOf(PhoneRoute.Work, sky, PhoneRoute.Saijiki), state.path)
        navigation.close(sky); navigation.close(sky)
        assertEquals(listOf(PhoneRoute.Work), state.path)
        navigation.open(PhoneRoute.Series("a", "a1"))
        navigation.showWork(entry("a", "a2"))
        assertEquals(listOf(PhoneRoute.Work), state.path)
        navigation.close(PhoneRoute.Work)
        assertEquals(PhoneNavigationState(), state)
    }

    @Test
    fun backClosesTheWindowThenTheCoverThenThePageAndThenLeaves() {
        navigation.open(PhoneRoute.Settings(SettingsPane.Models))
        navigation.openCover(PhoneCover.Replay)
        assertNull("only the work has covers", state.cover)
        navigation.home()
        navigation.openWork(entry("b"))
        navigation.openCover(PhoneCover.Picture)
        navigation.openSheet(PhoneSheet.Review)
        assertTrue(navigation.back()); assertNull(state.sheet); assertEquals(PhoneCover.Picture, state.cover)
        assertTrue(navigation.back()); assertNull(state.cover); assertEquals(listOf(PhoneRoute.Work), state.path)
        assertTrue(navigation.back()); assertTrue(state.path.isEmpty())
        assertFalse(state.canGoBack)
        assertFalse(navigation.back())
    }

    @Test
    fun theExamplesGoBackToTheWordsAndNothingElseDoes() {
        navigation.open(PhoneRoute.Saijiki)
        navigation.openSheet(PhoneSheet.Examples)
        assertTrue(navigation.back()); assertEquals(PhoneSheet.Make, state.sheet)
        assertTrue(navigation.back()); assertNull(state.sheet)
        assertEquals(listOf(PhoneRoute.Saijiki), state.path)
        // The dismissal of a window that has already gone.
        navigation.closeExamples()
        assertNull(state.sheet)
        navigation.openSheet(PhoneSheet.Review)
        navigation.closeExamples()
        assertEquals(PhoneSheet.Review, state.sheet)
        navigation.openSheet(PhoneSheet.Examples)
        navigation.closeSheet()
        assertNull("closing for the settings leaves no window", state.sheet)
    }

    @Test
    fun aWorkKeepsTheOrderOfItsViewingAndANewSeriesComesFirst() {
        navigation.openWork(entry("b"))
        navigation.move(1)
        assertEquals("c1", state.order?.currentId)
        navigation.showWork(entry("new"))
        assertEquals(listOf("new1", "a1", "b1", "c1"), state.order?.ids)
        assertEquals("new1", state.order?.currentId)
        navigation.home()
        navigation.showWork(entry("late"))
        assertEquals(listOf("late1", "a1", "b1", "c1"), state.order?.ids)
    }

    @Test
    fun aTrashedWorkGivesWayToItsSeriesThenToTheNextThenToTheLibrary() {
        navigation.openWork(entry("b"))
        navigation.leaveTrashed("b1", entry("b", "b0"))
        assertEquals("b0", state.order?.currentId)
        navigation.leaveTrashed("b0", null)
        assertEquals("c1", state.order?.currentId)
        navigation.leaveTrashed("c1", null)
        navigation.leaveTrashed("a1", null)
        assertEquals(PhoneNavigationState(), state)
    }

    @Test
    fun eachBandLeadsToItsOwnPlace() {
        navigation.openBand(PhoneRunBand.OtherRun)
        assertEquals(PhoneNavigationState(), state)
        assertTrue(acted.isEmpty())
        navigation.openBand(PhoneRunBand.Drawing)
        assertEquals(listOf(PhoneRoute.Drawing), state.path)
        navigation.openBand(PhoneRunBand.Refining("a", "a1"))
        assertEquals(listOf(PhoneRoute.Drawing, PhoneRoute.Series("a", "a1")), state.path)
        navigation.openBand(PhoneRunBand.Review)
        assertEquals(PhoneSheet.Review, state.sheet)
        navigation.closeSheet()
        navigation.openBand(PhoneRunBand.Failed("x", photo = true))
        assertNull(state.sheet)
        navigation.openBand(PhoneRunBand.Failed("x", photo = false))
        assertEquals(PhoneSheet.Make, state.sheet)
        assertEquals(PhoneRunBand.Failed("x", photo = true), acted[acted.size - 2])
    }

    @Test
    fun theSettingsCloseFromTheirOwnHeader() {
        navigation.closeSettings()
        assertEquals(PhoneNavigationState(), state)
        navigation.open(PhoneRoute.Settings(SettingsPane.ChatGpt))
        navigation.closeSettings()
        assertTrue(state.path.isEmpty())
    }
}
