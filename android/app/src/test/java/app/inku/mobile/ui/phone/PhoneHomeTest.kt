package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneHomeStrings
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The library's menu and names, the way to the camera and the place of 「元に戻す」 (with Swift `PhoneHomeTests`). */
class PhoneHomeTest {
    private val ja = phoneHomeStrings(UiLanguage.Ja)
    private val en = phoneHomeStrings(UiLanguage.En)

    private fun enabled(running: Boolean, sharing: Boolean = false) =
        phoneHomeActions(starred = false, running, sharing).filter { it.enabled }.map { it.kind }

    @Test
    fun aRunTakesTheRefinementAndTheTrashAwayAndLeavesTheStarAndTheShare() {
        assertEquals(PhoneHomeAction.Kind.entries.minus(PhoneHomeAction.Kind.Unstar), enabled(running = false))
        assertEquals(listOf(PhoneHomeAction.Kind.Star, PhoneHomeAction.Kind.Share), enabled(running = true))
        assertFalse(PhoneHomeAction.Kind.Share in enabled(running = false, sharing = true))
        assertEquals("スターを外す", phoneHomeActions(starred = true, running = false, sharing = false).first().label(ja))
    }

    private fun series(count: Int, starred: Boolean) = PhoneSeries("k",
        HistoryListItem("w", 1, 1, "雪の朝", null, null, null, null, "", null, null, starred, false, null, null, null),
        count, PhoneTileTitle("雪の朝", isWords = true), fromPhoto = false)

    @Test
    fun theTileIsReadWithItsNumberAndItsStar() {
        assertEquals("雪の朝", phoneTileName(series(1, starred = false), ja))
        assertEquals("雪の朝、3 枚、スター付き", phoneTileName(series(3, starred = true), ja))
        assertEquals("雪の朝, 3 works, Starred", phoneTileName(series(3, starred = true), en))
        assertEquals("Moved 1 work to the trash", en.moved(1))
    }

    @Test
    fun theCameraWaitsForAReviewAndForAModel() {
        val missing = PhoneDrawGuide.of(DrawDefaultPurpose.Image, PhoneDrawGuide.Facts(), null)
        val ready = PhoneDrawGuide.of(DrawDefaultPurpose.Image, PhoneDrawGuide.Facts(modelId = "openai:x"), null)
        assertEquals(PhoneSheet.Review, phoneBeforePhoto(needsReview = true, guide = missing))
        assertEquals(PhoneSheet.Guide(DrawDefaultPurpose.Image), phoneBeforePhoto(needsReview = false, guide = missing))
        assertNull(phoneBeforePhoto(needsReview = false, guide = ready))
    }

    @Test
    fun undoStandsOverThePagesAWorkCanBeTrashedFromAndNotTwiceInTheLibrary() {
        assertFalse("the library has it in its foot", phoneUndoOverPage(null))
        assertFalse(phoneUndoOverPage(PhoneRoute.Drawing))
        assertFalse(phoneUndoOverPage(PhoneRoute.Exhibit("w")))
        listOf(PhoneRoute.Work, PhoneRoute.Series("k", "w"), PhoneRoute.Settings(), PhoneRoute.Saijiki, PhoneRoute.Instructions("w"))
            .forEach { assertTrue(it.toString(), phoneUndoOverPage(it)) }
    }
}
