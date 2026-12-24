package app.inku.mobile.ui.phone

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.ImageBitmapConfig
import androidx.compose.ui.graphics.colorspace.ColorSpace
import androidx.compose.ui.graphics.colorspace.ColorSpaces
import androidx.compose.ui.unit.IntSize
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.GrabBox
import app.inku.mobile.pipeline.GrabFound
import app.inku.mobile.pipeline.GrabLayers
import app.inku.mobile.pipeline.GrabPiece
import app.inku.mobile.pipeline.GrabRefused
import app.inku.mobile.pipeline.GrabTo
import app.inku.mobile.pipeline.GrabUnit
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneGrabStrings
import app.inku.mobile.ui.phone.PhoneGrab.Message
import app.inku.mobile.ui.phone.PhoneGrab.Phase
import app.inku.mobile.ui.phone.PhoneGrab.Refusal
import app.inku.mobile.ui.phone.PhoneRunTest.Disk
import app.inku.mobile.ui.phone.PhoneRunTest.Phone
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Holding and moving the things of a picture, with the examples of Swift `PhoneGrabTests`. */
class PhoneGrabTest {
    private data class Move(val lines: List<Int>, val dx: Double, val dy: Double)

    private class Image(val name: String) : ImageBitmap {
        override val width = 1
        override val height = 1
        override val colorSpace: ColorSpace = ColorSpaces.Srgb
        override val hasAlpha = true
        override val config = ImageBitmapConfig.Argb8888
        override fun readPixels(buffer: IntArray, startX: Int, startY: Int, width: Int, height: Int, bufferOffset: Int, stride: Int) = Unit
        override fun prepareToDraw() = Unit
    }

    /** A picture cut into three by hand: a flower with its shadow on the left, a stone in the middle. */
    private class Board : PhoneGrabStore, PhoneGrabPainter {
        var opened = 0
        val shifts = mutableListOf<Pair<List<Int>, GrabTo>>()
        val drawn = mutableListOf<List<Int>>()
        val saved = mutableListOf<List<Move>>()
        val painted = mutableListOf<String>()
        var openError: Exception? = null
        var shiftError: Exception? = null
        var saveError: Exception? = null
        /** Stand still until they are completed. */
        var opening: CompletableDeferred<Unit>? = null
        var shifting: CompletableDeferred<Unit>? = null
        var saving: CompletableDeferred<Unit>? = null
        var layering: CompletableDeferred<Unit>? = null
        var finePictures: CompletableDeferred<Unit>? = null

        override suspend fun open(workId: String): PhoneGrabDraft {
            opened++
            opening?.await()
            openError?.let { throw it }
            return Draft(this, emptyList())
        }

        override suspend fun save(draft: PhoneGrabDraft): HistoryItemEntity {
            saved += (draft as Draft).moves
            saving?.await()
            saveError?.let { throw it }
            return HistoryItemEntity(id = "child", createdAt = 2, updatedAt = 2, originalInput = "", normalizedDdl = null, scoreJson = "{}",
                displaySvg = "child", stage1Model = null, stage2Model = null, renderMetadataJson = "{}", renderHash = "", renderHashShort = "",
                colorCatalogId = "default", canvasAspect = "square", starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)
        }

        override fun frames(svg: String, pixels: IntSize): Flow<ImageBitmap> = flow {
            painted += svg
            emit(Image("$svg coarse"))
            finePictures?.await()
            emit(Image(svg))
        }

        override suspend fun glow(image: ImageBitmap, pixels: IntSize, zoom: Float) = PhoneGrabGlow(image, image)
    }

    private class Draft(val board: Board, val moves: List<Move>) : PhoneGrabDraft {
        override val moveCount = moves.size

        private fun piece(lines: List<Int>, x: Double) = GrabPiece(lines, lines, GrabBox(x, 0.4, x + 0.2, 0.6), -0.1..0.5, -0.4..0.4)

        override suspend fun units(point: Pair<Double, Double>?, reach: Double?) = GrabFound(
            listOf(GrabUnit(0, "camellia", "a circle", piece(listOf(0), 0.1), piece(listOf(0, 1), 0.1)),
                GrabUnit(1, null, "a square", piece(listOf(2), 0.5), piece(listOf(2), 0.5))),
            point?.first?.let { if (it < 0.4) 0 else if (it < 0.8) 1 else null })

        override suspend fun layers(instructions: List<Int>): GrabLayers {
            board.drawn += instructions
            board.layering?.await()
            return GrabLayers("below", "held $instructions", "above")
        }

        override suspend fun shifted(lines: List<Int>, to: GrabTo): PhoneGrabMoved {
            board.shifting?.await()
            board.shiftError?.let { throw it }
            board.shifts += lines to to
            val move = when (to) {
                is GrabTo.By -> Move(lines, to.dx, to.dy)
                is GrabTo.Place -> Move(lines, 0.3, 0.0)
            }
            return PhoneGrabMoved(Draft(board, moves + move), move.dx, move.dy)
        }
    }

    private class Hand(val phone: Phone, val board: Board, val grab: PhoneGrab) {
        /** One hold: press, move and let go, until its answer is in. */
        suspend fun hold(x: Double, dx: Double, dy: Double) {
            grab.press(x to 0.5, 0.04, "work")
            grab.work?.join()
            grab.drag(PhoneGrabMove(dx, dy))
            grab.release()
            grab.work?.join()
        }

        suspend fun keep(entryOf: suspend (String) -> PhoneViewingOrder.Entry? = { PhoneViewingOrder.Entry("series", it) }) {
            grab.keep(entryOf)
            grab.work?.join()
        }

        val shown get() = phone.session.navigation.state.value.order?.currentId
    }

    private fun grab(test: suspend Hand.() -> Unit) = runBlocking {
        val scope = CoroutineScope(coroutineContext + SupervisorJob(coroutineContext[Job]))
        val board = Board()
        try {
            val phone = Phone(Disk(), scope, grabs = board)
            phone.session.navigation.showWork(PhoneViewingOrder.Entry("series", "work"))
            Hand(phone, board, PhoneGrab(phone.session, board)).test()
        } finally {
            scope.cancel()
        }
    }

    private fun assertMove(dx: Double, dy: Double, move: PhoneGrabMove) {
        assertEquals(dx, move.dx, 1e-9)
        assertEquals(dy, move.dy, 1e-9)
    }

    // Where the finger is

    @Test
    fun theFingerIsMeasuredOnTheZoomedPaper() {
        val area = Size(400f, 300f)
        val fitted = PhoneGrabGeometry.paper(area, 1f, PhoneZoom())!!
        assertEquals(Rect(50f, 0f, 350f, 300f), fitted)
        assertEquals(0.25 to 0.5, PhoneGrabGeometry.point(Offset(125f, 150f), fitted))
        assertNull(PhoneGrabGeometry.point(Offset(40f, 150f), fitted))
        assertEquals(14.0 / 300, PhoneGrabGeometry.reach(14f, fitted), 1e-9)

        // Twice the size, moved 30 right and 20 up.
        val zoomed = PhoneGrabGeometry.paper(area, 1f, PhoneZoom(2f, 30f, -20f))!!
        assertEquals(Rect(-70f, -170f, 530f, 430f), zoomed)
        assertEquals(0.25 to 0.5, PhoneGrabGeometry.point(Offset(80f, 130f), zoomed))
        assertMove(0.1, -0.05, PhoneGrabGeometry.distance(Offset(80f, 130f), Offset(140f, 100f), zoomed))
        assertEquals(14.0 / 600, PhoneGrabGeometry.reach(14f, zoomed), 1e-9)

        assertEquals(Rect(0f, 50f, 400f, 250f), PhoneGrabGeometry.paper(area, 2f, PhoneZoom()))
        assertNull(PhoneGrabGeometry.paper(Size.Zero, 1f, PhoneZoom()))
    }

    // The page's own gestures

    @Test
    fun theOtherGesturesWaitUntilTheFingerIsGone() = grab {
        assertTrue(grab.leavesGestures)
        grab.press(0.9 to 0.5, 0.04, "work")
        assertTrue(grab.holding)
        grab.work?.join()
        assertFalse("nothing is there", grab.isOpen)
        assertEquals(Refusal.NothingHere, grab.refusal)
        assertEquals(0, phone.session.haptics.value)
        assertFalse(grab.leavesGestures)
        grab.release()
        assertTrue(grab.leavesGestures)

        hold(0.2, 0.1, 0.0)
        assertFalse(grab.holding)
        assertFalse("a swipe would lose the draft", grab.leavesGestures)
        assertEquals("felt once", 1, phone.session.haptics.value)
        grab.close()
        assertTrue(grab.leavesGestures)

        grab.press(null, 0.0, "work")
        assertTrue("beside the paper too", grab.holding)
        assertNull(grab.work)
    }

    // Moving

    @Test
    fun aFingerGoneBeforeTheThingIsKnownStillMovesIt() = grab {
        grab.press(0.2 to 0.5, 0.04, "work")
        grab.drag(PhoneGrabMove(0.9, 0.1))
        grab.release()
        assertFalse(grab.showsBand)
        grab.work?.join()
        assertTrue(grab.showsBand)
        assertMove(0.5, 0.1, grab.move)
        assertEquals(listOf(listOf(0, 1)), board.shifts.map { it.first })
    }

    @Test
    fun theSameThingKeepsItsOneMoveAndIsDrawnAgainWhereItWasLet() = grab {
        hold(0.2, 0.1, 0.0)
        grab.drawing?.join()
        assertNotNull(grab.picture?.glow)
        assertMove(0.1, 0.0, grab.picture!!.drawnAt)
        hold(0.2, 0.1, 0.1)
        grab.drawing?.join()
        assertMove(0.2, 0.1, grab.move)
        assertMove(0.2, 0.1, grab.picture!!.drawnAt)
        assertEquals(setOf(listOf(0, 1)), board.drawn.toSet())

        hold(0.6, 0.0, 0.1)
        grab.drawing?.join()
        assertEquals(listOf(2), board.drawn.last())
        assertFalse("nothing comes along with it", grab.showsScope)
        keep()
        assertEquals(listOf(listOf(Move(listOf(0, 1), 0.2, 0.1), Move(listOf(2), 0.0, 0.1))), board.saved)
        assertEquals(1, board.opened)
    }

    @Test
    fun theThreePicturesComeTogetherAndTheLastThingRestsUntilTheNextIsDrawn() = grab {
        board.finePictures = CompletableDeferred()
        hold(0.2, 0.1, 0.0)
        phone.until { grab.picture != null }
        val coarse = grab.picture!!
        assertEquals(listOf("below coarse", "held [0, 1] coarse", "above coarse"), listOf(coarse.below, coarse.held, coarse.above).map { (it as Image).name })
        board.finePictures!!.complete(Unit)
        grab.drawing?.join()
        val fine = grab.picture!!
        assertEquals(listOf("below", "held [0, 1]", "above"), listOf(fine.below, fine.held, fine.above).map { (it as Image).name })
        assertNull(fine.rest)

        board.layering = CompletableDeferred()
        grab.press(0.6 to 0.5, 0.04, "work")
        phone.until { grab.held?.unit?.id == 1 }
        assertMove(0.1, 0.0, grab.picture!!.rest!!)
        assertMove(0.0, 0.0, grab.move)
        board.layering!!.complete(Unit)
        grab.drawing?.join()
        assertNull(grab.picture!!.rest)
    }

    @Test
    fun theChoiceOfWhatMovesMakesTheDraftAgain() = grab {
        hold(0.2, 0.1, 0.0)
        assertTrue(grab.showsScope)
        grab.setTogether(false)
        grab.work?.join()
        grab.drawing?.join()
        assertEquals(false, grab.held?.together)
        assertMove(0.1, 0.0, grab.move)
        assertEquals(listOf(0), board.drawn.last())
        assertNull(grab.picture?.rest)
        keep()
        assertEquals("the first move is replaced, not added to", listOf(listOf(Move(listOf(0), 0.1, 0.0))), board.saved)
    }

    @Test
    fun aRefusedPlaceSendsTheThingBack() = grab {
        hold(0.2, 0.1, 0.0)
        board.shiftError = GrabRefused("undrawable")
        hold(0.2, 0.2, 0.0)
        assertMove(0.1, 0.0, grab.move)
        assertMove(0.2, 0.0, grab.returned!!.way)
        assertEquals(Message.CannotPlace, grab.message)
        assertTrue(grab.canKeep)
        grab.setTogether(false)
        grab.work?.join()
        assertEquals(true, grab.held?.together)
    }

    @Test
    fun aFingerTheSystemTakesPutsTheThingBack() = grab {
        grab.press(0.2 to 0.5, 0.04, "work")
        grab.work?.join()
        grab.drag(PhoneGrabMove(0.1, 0.0))
        grab.release(cancelled = true)
        grab.work?.join()
        assertFalse(grab.isOpen)
        assertEquals(Phase.Idle, grab.phase)

        hold(0.2, 0.1, 0.0)
        grab.press(0.2 to 0.5, 0.04, "work")
        grab.work?.join()
        grab.drag(PhoneGrabMove(0.2, 0.0))
        grab.release(cancelled = true)
        grab.work?.join()
        assertMove(0.1, 0.0, grab.move)
        assertEquals(Phase.Placed, grab.phase)
        assertEquals("the draft keeps its one move", 1, board.shifts.size)
    }

    // Ending

    @Test
    fun cancelPutsEverythingBackAndSavesNothing() = grab {
        hold(0.2, 0.1, 0.0)
        grab.back()
        assertEquals(Phase.Idle, grab.phase)
        assertFalse(grab.isOpen)
        assertNull(grab.picture)
        assertMove(0.0, 0.0, grab.move)
        assertTrue(board.saved.isEmpty())
        // A hold that has not moved anything has nothing to keep.
        hold(0.2, 0.0, 0.0)
        assertTrue(grab.showsBand)
        assertFalse(grab.canKeep)
    }

    @Test
    fun aFailedSaveLeavesTheDraftAndASavedOneItsPictures() = grab {
        hold(0.2, 0.1, 0.0)
        grab.drawing?.join()
        board.saveError = IllegalStateException("The disk is full.")
        grab.keep { error("nothing was saved") }
        assertEquals(Phase.Saving, grab.phase)
        grab.back()
        assertEquals("back waits for the save", Phase.Saving, grab.phase)
        grab.work?.join()
        assertEquals(Phase.Placed, grab.phase)
        assertEquals(Message.Failed("The disk is full."), grab.message)
        assertMove(0.1, 0.0, grab.move)
        assertEquals("work", shown)
        assertFalse(phone.ui.value.isRunning)

        board.saveError = null
        keep()
        assertEquals("child", shown)
        assertEquals(Phase.Saved("child"), grab.phase)
        assertTrue("drawn ahead", "child" in board.painted)
        assertFalse(phone.ui.value.isRunning)
        grab.viewing("child")
        grab.shown("work")
        assertNotNull(grab.picture)
        grab.shown("child")
        assertNull(grab.picture)
        assertEquals(Phase.Idle, grab.phase)
    }

    @Test
    fun aSaveHoldsTheOneRunAndDoesNotBeginBesideAnother() = grab {
        hold(0.2, 0.1, 0.0)
        assertTrue(phone.session.begin())
        keep()
        assertEquals(Message.Busy, grab.message)
        assertEquals(Phase.Placed, grab.phase)
        assertTrue(board.saved.isEmpty())
        assertTrue("the other run goes on", phone.ui.value.isRunning)
        phone.session.end()

        board.saving = CompletableDeferred()
        grab.keep { PhoneViewingOrder.Entry("series", it) }
        phone.until { board.saved.isNotEmpty() }
        assertTrue(phone.ui.value.isRunning)
        board.saving!!.complete(Unit)
        grab.work?.join()
        assertFalse(phone.ui.value.isRunning)
    }

    @Test
    fun leavingDuringASaveOpensNothing() = grab {
        hold(0.2, 0.1, 0.0)
        board.saving = CompletableDeferred()
        grab.keep { error("it is not asked for") }
        phone.until { board.saved.isNotEmpty() }
        val saving = grab.work
        grab.close()
        board.saving!!.complete(Unit)
        saving?.join()
        assertEquals("work", shown)
        assertEquals(Phase.Idle, grab.phase)
        assertFalse(phone.ui.value.isRunning)
    }

    @Test
    fun answersThatComeAfterTheEndAreDropped() = grab {
        board.opening = CompletableDeferred()
        grab.press(0.2 to 0.5, 0.04, "work")
        phone.until { board.opened == 1 }
        val opening = grab.work
        // Another work is on view, with the finger still down.
        grab.viewing("other")
        assertFalse(grab.holding)
        board.opening!!.complete(Unit)
        opening?.join()
        grab.drag(PhoneGrabMove(0.1, 0.0))
        grab.release()
        assertFalse(grab.isOpen)
        hold(0.2, 0.0, 0.0)
        assertEquals("the draft of the work before is not used", 2, board.opened)

        board.shifting = CompletableDeferred()
        grab.press(0.2 to 0.5, 0.04, "other")
        grab.work?.join()
        grab.drag(PhoneGrabMove(0.1, 0.0))
        grab.release()
        val shift = grab.work
        yield()
        grab.close()
        board.shifting!!.complete(Unit)
        shift?.join()
        assertEquals(Phase.Idle, grab.phase)
        assertMove(0.0, 0.0, grab.move)
    }

    // TalkBack

    @Test
    fun aThingGoesToANamedPlace() = grab {
        val units = grab.things("work")
        assertEquals(listOf("camellia", null), units.map { it.title })
        assertTrue(grab.place(units.first(), "center"))
        assertTrue(grab.canKeep)
        assertMove(0.3, 0.0, grab.move)
        assertEquals(listOf(0, 1) to GrabTo.Place("center", listOf(0)), board.shifts.last())
        board.shiftError = GrabRefused("unchanged")
        assertFalse(grab.place(units.first(), "center"))
        assertEquals(Message.AlreadyThere, grab.message)
    }

    // The words

    @Test
    fun everyRefusalHasItsOwnWords() = grab {
        val ja = phoneGrabStrings(UiLanguage.Ja)
        suspend fun said(error: Exception): String {
            board.openError = error
            grab.press(0.2 to 0.5, 0.04, "work")
            grab.work?.join()
            grab.release()
            return phoneGrabText(grab.refusal!!, ja)
        }
        assertEquals("別の紙にはめ込んだ作品では、物を動かせません。", said(GrabRefused("fitted")))
        assertEquals("この作品では、物を動かせません。", said(GrabRefused("saved_performance_context_unavailable")))
        assertEquals("この作品では、物を動かせません。", said(IllegalStateException("broken")))
        assertEquals("ここに動かせる物はありません。", phoneGrabText(Refusal.NothingHere, ja))

        board.openError = null
        suspend fun refused(reason: String): String {
            board.shiftError = GrabRefused(reason)
            hold(0.2, 0.1, 0.0)
            return phoneGrabText(grab.message!!, ja)
        }
        assertEquals("そこには置けません。", refused("undrawable"))
        assertEquals("そこには置けません。", refused("no_numeric_place"))
        assertEquals("もうそこにあります。", refused("unchanged"))
        assertEquals("a machine code is not shown", "描画できませんでした。もう一度お試しください。", refused("unknown_line"))
    }

    @Test
    fun aSessionWithoutAStoreSaysThatTheWorkCannotBeMoved() = runBlocking {
        val scope = CoroutineScope(coroutineContext + SupervisorJob(coroutineContext[Job]))
        val grab = Phone(Disk(), scope).session.grab
        grab.press(0.2 to 0.5, 0.04, "work")
        grab.work?.join()
        assertEquals(Refusal.Unrecorded, grab.refusal)
        assertEquals(emptyList<GrabUnit>(), grab.things("work"))
        scope.cancel()
    }

    @Test
    fun everyPlaceHasItsNameInBothLanguages() {
        assertEquals(9, PHONE_GRAB_PLACES.toSet().size)
        for (language in listOf("ja", "en")) {
            val names = PhoneCompositionNames(NativePipelineBridge.compositionNames(), language)
            PHONE_GRAB_PLACES.forEach { assertNotNull("$language $it", names.place(it)) }
        }
    }
}
