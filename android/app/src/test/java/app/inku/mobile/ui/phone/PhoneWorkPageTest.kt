package app.inku.mobile.ui.phone

import android.content.pm.ActivityInfo
import androidx.compose.ui.text.LinkAnnotation
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.i18n.InkuStringsJa
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The work page, ▶ and the exhibit as plain functions, with the examples of Swift `PhoneWorkPageTests` and `PhoneViewingTests`. */
class PhoneWorkPageTest {
    private fun links(description: String, ddl: String): List<String> {
        val text = phoneLinkedWords(description, phoneSections(description, ddl).phrases) {}
        assertEquals(description, text.text)
        return text.getLinkAnnotations(0, text.length).sortedBy { it.start }.map {
            "${text.text.substring(it.start, it.end)}>${(it.item as LinkAnnotation.Clickable).tag}"
        }
    }

    @Test
    fun underlinedWordsOpenTheirSection() {
        assertEquals(listOf("月>月", "月>月2", "丘>丘"),
            links("山の月と、水の月。\n静かな丘", "「月」\n円を置く。\n\n「月2」\n円を置く。\n\n「海」\n線を引く。\n\n「丘」\n円を置く。"))
        assertEquals(listOf("A small boat>a small boat", "Sun>sun"),
            links("A small boat under the Sun", "\"sun\"\nplace one circle.\n\n\"a small boat\"\nplace one square."))
        assertEquals(emptyList<String>(), links("静かな朝", "中央に円を置く。"))
        val opened = mutableListOf<String>()
        val text = phoneLinkedWords("静かな丘", listOf(PhonePhrase(3..3, "丘")), opened::add)
        val link = text.getLinkAnnotations(0, text.length).single().item
        link.linkInteractionListener?.onClick(link)
        assertEquals(listOf("丘"), opened)
    }

    @Test
    fun swipesOverThePicture() {
        assertEquals(PhoneWorkSwipe.Move(1), PhoneWorkSwipe.of(-90f, 20f, 1f))
        assertEquals(PhoneWorkSwipe.Move(-1), PhoneWorkSwipe.of(90f, -20f, 1f))
        assertEquals(PhoneWorkSwipe.Back, PhoneWorkSwipe.of(20f, 120f, 1f))
        assertNull(PhoneWorkSwipe.of(20f, -120f, 1f))
        assertNull(PhoneWorkSwipe.of(90f, 90f, 1f))
        assertNull(PhoneWorkSwipe.of(-200f, 0f, 2f))
    }

    @Test
    fun thePictureLeavesRoomForTheWords() {
        assertEquals(393f, phonePictureHeight(393f, 759f, 1f))
        assertEquals(375f, phonePictureHeight(375f, 647f, 1f))
        assertEquals(196.5f, phonePictureHeight(393f, 759f, 2f))
        assertEquals(759 * 0.6f, phonePictureHeight(393f, 759f, 0.4f), 0.001f)
        assertEquals(393f, phonePictureHeight(393f, 759f, 0f))
    }

    @Test
    fun aPinchKeepsTheMiddleAndOnlyAnEnlargedPictureMoves() {
        assertEquals(PhoneZoom(), PhoneZoom().moved(30f, 0f))
        assertEquals(PhoneZoom(4f, 60f, -20f), PhoneZoom(2f).moved(30f, -10f).pinched(2f))
        assertEquals(10f, PhoneZoom(8f).pinched(3f).scale)
        assertEquals(0.25f, PhoneZoom(0.5f).pinched(0.1f).scale)
        assertEquals(PhoneZoom(), PhoneZoom(0.5f, 8f, 8f).towardsFit(1f))
    }

    @Test
    fun aRunLeavesTheStarAndTheShareCard() {
        val running = PhoneWorkPermissions(running = true)
        assertTrue(running.canStar && running.canShare)
        assertFalse(running.canWrite)
        assertTrue(PhoneWorkPermissions(running = false).canWrite)
        assertFalse(PhoneWorkPermissions(running = false, sharing = true).canShare)
        val trashed = PhoneWorkPermissions(running = false, trashed = true)
        assertFalse(trashed.canStar || trashed.canShare || trashed.canWrite)
    }

    @Test
    fun thePictureStaysAloneFromWorkToWorkAndAtTheEnds() {
        val entries = listOf("a", "b").map { PhoneViewingOrder.Entry(it, it + "1") }
        val navigation = PhoneNavigation(listed = { entries })
        navigation.openWork(entries[0])
        navigation.moveKeepingPicture(-1)
        assertNull(navigation.state.value.cover)
        navigation.openCover(PhoneCover.Picture)
        listOf(1 to "b1", 1 to "b1", -1 to "a1").forEach { (delta, id) ->
            navigation.moveKeepingPicture(delta)
            assertEquals(id, navigation.state.value.order?.currentId)
            assertEquals(PhoneCover.Picture, navigation.state.value.cover)
        }
    }

    @Test
    fun theExhibitSaysWhyThereIsNoMusic() {
        assertNull(phoneExhibitLine(InkuUiState(message = null), InkuStringsJa))
        assertEquals(InkuStringsJa.onpuUnavailable, phoneExhibitLine(InkuUiState(message = InkuStringsJa.onpuUnavailable), InkuStringsJa))
        assertEquals(InkuStringsJa.tooltipCanvasListenDrawing, phoneExhibitLine(InkuUiState(message = null, phoneRunning = true), InkuStringsJa))
    }

    @Test
    fun theScreenIsUprightAgainUnlessTheNextPageAlsoTurns() {
        val turns = mutableListOf<Int>()
        val waiting = mutableListOf<() -> Unit>()
        val turning = PhoneTurning(waiting::add)
        fun settle() = waiting.toList().also { waiting.clear() }.forEach { it() }
        val user = ActivityInfo.SCREEN_ORIENTATION_USER
        val upright = ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
        val work = turning.allow(turns::add)
        work()
        val exhibit = turning.allow(turns::add)
        settle()
        assertEquals("from the work to its exhibit", listOf(user, user), turns)
        exhibit()
        settle()
        assertEquals("to any other page", listOf(user, user, upright), turns)
    }

    private val all = listOf(PhoneScene.Source, PhoneScene.Phrases, PhoneScene.Instructions, PhoneScene.Picture)
    private fun story(scenes: List<PhoneScene>) = PhoneStory("words", false, emptyList(), "", scenes)

    private fun replay(first: PhoneStory, recorded: PhoneStory, frames: List<String>): List<String> = runBlocking {
        val seen = mutableListOf<String>()
        playPhoneReplay(first, { recorded }, { frames }, { seen += "drawn" }, pause = {}) { seen += it.frame ?: it.scene.name }
        seen
    }

    @Test
    fun aReplayGoesThroughTheScenesAndPutsThePictureTogether() {
        assertEquals(listOf("Source", "Phrases", "Instructions", "1", "2", "3", "drawn", "Picture"),
            replay(story(all - PhoneScene.Phrases), story(all), listOf("1", "2", "3")))
    }

    @Test
    fun aReplayWithoutMaterialShowsThePictureAsItIs() {
        assertEquals(listOf("Source", "Instructions", "drawn", "drawn", "Picture"),
            replay(story(all - PhoneScene.Phrases), story(all - PhoneScene.Phrases), emptyList()))
        assertEquals(listOf("Picture", "drawn", "drawn", "Picture"),
            replay(story(listOf(PhoneScene.Picture)), story(listOf(PhoneScene.Picture)), emptyList()))
        assertEquals("an earlier scene of the records is passed over", listOf("Instructions", "drawn", "drawn", "Picture"),
            replay(story(all.drop(2)), story(all), emptyList()))
    }

    @Test
    fun motionIsOnUntilItIsTurnedOffAndARefusalHasNoFrames() = runBlocking {
        assertTrue(InkuUiState().drawMotionEnabled)
        assertEquals(emptyList<PhoneAssemblyFrame>(), PhoneAssembly.frames("{}", 10))
    }
}
