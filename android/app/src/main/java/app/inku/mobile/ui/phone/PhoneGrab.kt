package app.inku.mobile.ui.phone

import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.unit.IntSize
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.GrabDraft
import app.inku.mobile.pipeline.GrabFound
import app.inku.mobile.pipeline.GrabLayers
import app.inku.mobile.pipeline.GrabPiece
import app.inku.mobile.pipeline.GrabRefused
import app.inku.mobile.pipeline.GrabTo
import app.inku.mobile.pipeline.GrabUnit
import app.inku.mobile.ui.i18n.phoneDrawingStrings
import kotlin.math.abs
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.last
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** A work's things and the moves laid over it, in memory only. */
internal interface PhoneGrabDraft {
    val moveCount: Int
    suspend fun units(point: Pair<Double, Double>?, reach: Double?): GrabFound
    suspend fun layers(instructions: List<Int>): GrabLayers
    suspend fun shifted(lines: List<Int>, to: GrabTo): PhoneGrabMoved
}

/** The draft with one more move, and how far the thing really went. */
internal class PhoneGrabMoved(val draft: PhoneGrabDraft, val dx: Double, val dy: Double)

/** Where the drafts come from and go to. A test answers in its place. */
internal interface PhoneGrabStore {
    suspend fun open(workId: String): PhoneGrabDraft
    suspend fun save(draft: PhoneGrabDraft): HistoryItemEntity
}

internal class RepositoryPhoneGrabStore(private val repository: InkuRepository) : PhoneGrabStore {
    override suspend fun open(workId: String): PhoneGrabDraft = Draft(repository.grabDraft(workId))
    override suspend fun save(draft: PhoneGrabDraft): HistoryItemEntity = repository.saveGrab((draft as Draft).draft)

    private inner class Draft(val draft: GrabDraft) : PhoneGrabDraft {
        override val moveCount: Int get() = draft.moveCount
        override suspend fun units(point: Pair<Double, Double>?, reach: Double?) = repository.grabUnits(draft, point, reach)
        override suspend fun layers(instructions: List<Int>) = repository.grabLayers(draft, instructions)
        override suspend fun shifted(lines: List<Int>, to: GrabTo) =
            repository.shiftGrab(draft, lines, to).let { PhoneGrabMoved(Draft(it.draft), it.dx, it.dy) }
    }
}

/** The pictures of a hold: first the coarse one where there is one, then the fine one. */
internal interface PhoneGrabPainter {
    fun frames(svg: String, pixels: IntSize): Flow<ImageBitmap>
    suspend fun glow(image: ImageBitmap, pixels: IntSize, zoom: Float): PhoneGrabGlow?
}

/** Only the alpha counts: a rim outside a colored one, with the thing's own shape cut out of both. */
internal class PhoneGrabGlow(val rim: ImageBitmap, val color: ImageBitmap)

/** In fractions of the paper's width and height. */
internal data class PhoneGrabMove(val dx: Double = 0.0, val dy: Double = 0.0) {
    operator fun plus(other: PhoneGrabMove) = PhoneGrabMove(dx + other.dx, dy + other.dy)
    operator fun minus(other: PhoneGrabMove) = PhoneGrabMove(dx - other.dx, dy - other.dy)
}

/** Between the finger on the screen and the fractions of the paper the core moves things by. */
internal object PhoneGrabGeometry {
    /** Where [PhonePicture] shows a paper of [ratio] in [area], zoom and pan included, in pixels. */
    fun paper(area: Size, ratio: Float, zoom: PhoneZoom): Rect? {
        if (area.width <= 0 || area.height <= 0 || !ratio.isFinite() || ratio <= 0) return null
        val fitted = minOf(area.width, area.height * ratio)
        val width = fitted * zoom.scale
        val height = fitted / ratio * zoom.scale
        return Rect(Offset(area.width / 2 + zoom.x - width / 2, area.height / 2 + zoom.y - height / 2), Size(width, height))
    }

    /** Null beside the paper. */
    fun point(at: Offset, paper: Rect): Pair<Double, Double>? =
        if (!paper.contains(at)) null
        else (at.x - paper.left).toDouble() / paper.width to (at.y - paper.top).toDouble() / paper.height

    fun reach(finger: Float, paper: Rect): Double = finger.toDouble() / paper.minDimension

    fun distance(from: Offset, to: Offset, paper: Rect) =
        PhoneGrabMove((to.x - from.x).toDouble() / paper.width, (to.y - from.y).toDouble() / paper.height)

    fun bounded(move: PhoneGrabMove, piece: GrabPiece) = PhoneGrabMove(
        minOf(piece.dx.endInclusive, maxOf(piece.dx.start, move.dx)),
        minOf(piece.dy.endInclusive, maxOf(piece.dy.start, move.dy)),
    )
}

/**
 * Holding a thing of the picture and moving it, until the picture is kept or
 * put back (Swift `PhoneGrabSession`). Nothing is saved before [keep]. All of
 * it runs on the session's thread.
 */
internal class PhoneGrab(private val session: PhoneSession, private val painter: PhoneGrabPainter = ArtworkGrabPainter) {
    sealed interface Phase {
        data object Idle : Phase
        /** A finger has let go. */
        data object Placed : Phase
        data object Saving : Phase
        /** Until the new work's picture is on the page. */
        data class Saved(val workId: String) : Phase
    }

    sealed interface Message {
        data object CannotPlace : Message
        data object AlreadyThere : Message
        /** Another run is going. */
        data object Busy : Message
        data class Failed(val reason: String) : Message
    }

    /** Why a long press took nothing. */
    enum class Refusal { NothingHere, Fitted, Unrecorded }

    /** [base] is the draft without this thing's own move; the whole of that move is always asked of it. */
    data class Held(val unit: GrabUnit, val base: PhoneGrabDraft, val together: Boolean = true) {
        val piece: GrabPiece get() = if (together) unit.together else unit.alone
    }

    /**
     * [drawnAt]: the move [held] was drawn with. [rest]: where the held thing stays
     * while the pictures of another hold are drawn; null follows the finger.
     */
    data class Picture(val below: ImageBitmap?, val held: ImageBitmap, val above: ImageBitmap?, val glow: PhoneGrabGlow?,
        val drawnAt: PhoneGrabMove = PhoneGrabMove(), val rest: PhoneGrabMove? = null)

    /** A thing going back by itself, from [way] off its place. */
    class Return(val way: PhoneGrabMove)

    private class Finger(val id: Int) {
        var distance = PhoneGrabMove()
        /** The thing's move when this finger took it; null until the thing is known. */
        var start: PhoneGrabMove? = null
        var lifted = false
        var cancelled = false
    }

    var phase by mutableStateOf<Phase>(Phase.Idle)
        private set
    var held by mutableStateOf<Held?>(null)
        private set
    /** The held thing's whole move. It changes with every step of the finger: read it only where a layer is placed. */
    var move by mutableStateOf(PhoneGrabMove())
        private set
    var picture by mutableStateOf<Picture?>(null)
        private set
    var message by mutableStateOf<Message?>(null)
        private set
    /** Shown for a moment over the picture; null again by itself. */
    var refusal by mutableStateOf<Refusal?>(null)
        private set
    var returned by mutableStateOf<Return?>(null)
        private set
    /** From the long press until the finger lifts, whatever is under it. */
    var holding by mutableStateOf(false)
        private set
    private var current by mutableStateOf<PhoneGrabDraft?>(null)

    /** The pixels of the picture on the page. */
    var pixels = IntSize(1024, 1024)
    /** How the page shows the picture. Both outlive the work they were taken from, until the new one's picture is there. */
    var zoom = PhoneZoom()
    var ratio = 1f
        private set

    private var finger: Finger? = null
    private var fingers = 0
    private var refusalEnd: Job? = null
    /** Closing drops every answer still on its way. */
    private var epoch = 0
    /** Holds, moves and saves, one after another. */
    internal var work: Job? = null
        private set
    internal var drawing: Job? = null
        private set

    val isOpen: Boolean get() = held != null
    val showsBand: Boolean get() = phase != Phase.Idle
    /** Swipes, taps and the way back belong to the page again. */
    val leavesGestures: Boolean get() = !holding && !isOpen
    val canHold: Boolean get() = phase == Phase.Idle || phase == Phase.Placed
    val showsScope: Boolean get() = held?.unit?.let { it.alone != it.together } == true
    val canChange: Boolean get() = phase == Phase.Placed && !holding
    val canKeep: Boolean get() = canChange && (current?.moveCount ?: 0) > 0

    /** How the page shows the work that is about to be held. */
    fun look(ratio: Float, zoom: PhoneZoom) {
        if (!isOpen) this.ratio = ratio
        this.zoom = zoom
    }

    // The finger

    /** [point] is null beside the paper. */
    fun press(point: Pair<Double, Double>?, reach: Double, workId: String) {
        val mine = Finger(++fingers)
        holding = true
        finger = null
        if (point == null || !canHold) return
        finger = mine
        enqueue { epoch ->
            val draft: PhoneGrabDraft
            val unit: GrabUnit
            try {
                draft = opened(workId, epoch)
                val found = draft.units(point, reach)
                if (this.epoch != epoch || finger !== mine) return@enqueue
                unit = found.units.firstOrNull { it.id == found.picked } ?: return@enqueue refuse(Refusal.NothingHere)
            } catch (error: Exception) {
                currentCoroutineContext().ensureActive()
                if (this.epoch != epoch || finger !== mine) return@enqueue
                return@enqueue refuse(if ((error as? GrabRefused)?.reason == "fitted") Refusal.Fitted else Refusal.Unrecorded)
            }
            refusal = null
            message = null
            if (held?.unit?.id != unit.id) take(Held(unit, draft), draft)
            session.haptic()
            mine.start = move
            follow()
            if (mine.lifted) settle(epoch)
        }
    }

    fun drag(distance: PhoneGrabMove) {
        val finger = finger?.takeUnless { it.lifted } ?: return
        finger.distance = distance
        follow()
    }

    fun release(cancelled: Boolean = false) {
        holding = false
        val finger = finger ?: return
        finger.lifted = true
        finger.cancelled = cancelled
        // Otherwise the hold itself settles, once it knows its thing.
        if (finger.start != null) enqueue(::settle)
    }

    private fun refuse(reason: Refusal) {
        finger = null
        refusal = reason
        refusalEnd?.cancel()
        refusalEnd = session.scope.launch {
            delay(REFUSAL_MILLIS)
            refusal = null
        }
    }

    private fun follow() {
        val finger = finger ?: return
        val start = finger.start ?: return
        val piece = held?.piece ?: return
        returned = null
        move = PhoneGrabGeometry.bounded(start + finger.distance, piece)
    }

    private suspend fun settle(epoch: Int) {
        val finger = finger?.takeIf { it.lifted } ?: return
        val start = finger.start ?: return
        val held = held ?: return
        this.finger = null
        if (finger.cancelled) return if (phase == Phase.Idle) drop() else goBack(start)
        if (move != start) {
            try {
                val (draft, move) = shift(held, move)
                if (this.epoch != epoch) return
                current = draft
                this.move = move
                // What the paper's edge cut off is whole again, or cut off now.
                paint(draft, held.piece, move)
            } catch (error: Exception) {
                currentCoroutineContext().ensureActive()
                if (this.epoch != epoch) return
                goBack(start)
                message = said(error)
            }
        }
        phase = Phase.Placed
    }

    private fun goBack(to: PhoneGrabMove) {
        returned = Return(move - to)
        move = to
    }

    // What the band asks for

    /** The same move with, or without, what overlaps the thing. */
    fun setTogether(together: Boolean) {
        if (!canChange) return
        enqueue { epoch ->
            val next = held?.takeIf { phase == Phase.Placed && it.together != together }?.copy(together = together) ?: return@enqueue
            try {
                val (draft, move) = shift(next, move)
                if (this.epoch != epoch) return@enqueue
                message = null
                take(next, draft, move)
                current = draft
                this.move = move
            } catch (error: Exception) {
                currentCoroutineContext().ensureActive()
                if (this.epoch == epoch) message = said(error)
            }
        }
    }

    /**
     * One new work with every move, opened as soon as it is saved. The pictures
     * stay until [shown]; a failure leaves the draft as it was.
     */
    fun keep(entryOf: suspend (String) -> PhoneViewingOrder.Entry? = session.library::entryOf) {
        if (!canKeep) return
        message = null
        phase = Phase.Saving
        enqueue { epoch ->
            val draft = current ?: return@enqueue
            if (!session.begin()) {
                phase = Phase.Placed
                message = Message.Busy
                return@enqueue
            }
            val saved = try {
                // Closing the page or the app's own end does not cut a save.
                withContext(NonCancellable) { session.grabs.save(draft) }
            } catch (error: Exception) {
                currentCoroutineContext().ensureActive()
                if (this.epoch != epoch) return@enqueue
                phase = Phase.Placed
                message = said(error)
                return@enqueue
            } finally {
                session.end()
            }
            if (this.epoch != epoch) return@enqueue
            // Drawn ahead at the page's own size, the new picture is there as soon as the page asks for it.
            quietly { painter.frames(saved.displaySvg, pixels).collect {} }
            if (this.epoch != epoch) return@enqueue
            val entry = quietly { entryOf(saved.id) }
            if (this.epoch != epoch) return@enqueue
            if (entry == null) return@enqueue close()
            phase = Phase.Saved(saved.id)
            session.navigation.showWork(entry)
        }
    }

    /** The picture of [workId] is on the page, or cannot be shown. */
    fun shown(workId: String) {
        if (phase == Phase.Saved(workId)) close()
    }

    /** The page shows [workId] now. The work saved from here keeps the moved picture over it until its own is drawn. */
    fun viewing(workId: String?) {
        if (workId == null || phase != Phase.Saved(workId)) close()
    }

    /** The phone's back and the page's own. A save under way is waited for. */
    fun back() {
        if (phase != Phase.Saving) close()
    }

    /** Puts the saved picture back and lets the finger go. A save already under way still completes, but opens nothing. */
    fun close() {
        epoch++
        finger = null
        holding = false
        current = null
        message = null
        refusal = null
        refusalEnd?.cancel()
        work = null
        phase = Phase.Idle
        drop()
    }

    // TalkBack

    suspend fun things(workId: String): List<GrabUnit> {
        if (!canHold) return emptyList()
        return quietly { opened(workId, epoch).units(null, null).units }.orEmpty()
    }

    /** Moves a thing, with what overlaps it, to one of the nine places. True once it is there. */
    suspend fun place(unit: GrabUnit, at: String): Boolean {
        if (holding || !canHold) return false
        var done = false
        enqueue { epoch ->
            val draft = current ?: return@enqueue
            val same = held?.takeIf { it.unit.id == unit.id }
            val next = same ?: Held(unit, draft)
            message = null
            try {
                val moved = next.base.shifted(next.piece.lines, GrabTo.Place(at, next.unit.alone.lines))
                if (this.epoch != epoch) return@enqueue
                val to = PhoneGrabMove(moved.dx, moved.dy)
                if (same == null) take(next, moved.draft, to) else paint(moved.draft, next.piece, to)
                current = moved.draft
                move = to
                phase = Phase.Placed
                done = true
            } catch (error: Exception) {
                currentCoroutineContext().ensureActive()
                if (this.epoch == epoch) message = said(error)
            }
        }
        work?.join()
        return done
    }

    // Drafts

    private fun enqueue(step: suspend (epoch: Int) -> Unit) {
        val before = work
        val epoch = epoch
        work = session.scope.launch {
            before?.join()
            if (this@PhoneGrab.epoch == epoch) step(epoch)
        }
    }

    private suspend fun opened(workId: String, epoch: Int): PhoneGrabDraft {
        current?.let { return it }
        val draft = session.grabs.open(workId)
        if (this.epoch != epoch) return draft
        return current ?: draft.also { current = it }
    }

    private suspend fun shift(held: Held, move: PhoneGrabMove): Pair<PhoneGrabDraft, PhoneGrabMove> {
        // The core keeps four decimals; less than that is no move.
        if (abs(move.dx) < SMALLEST_MOVE && abs(move.dy) < SMALLEST_MOVE) return held.base to PhoneGrabMove()
        val moved = held.base.shifted(held.piece.lines, GrabTo.By(move.dx, move.dy))
        return moved.draft to PhoneGrabMove(moved.dx, moved.dy)
    }

    private fun said(error: Exception): Message {
        Log.w("PhoneGrab", "the picture could not be changed", error)
        return when ((error as? GrabRefused)?.reason) {
            "undrawable", "no_numeric_place" -> Message.CannotPlace
            "unchanged" -> Message.AlreadyThere
            else -> {
                val couldNot = phoneDrawingStrings(session.ui.value.uiLanguage).couldNotDraw
                // A refusal or a broken precondition speaks to the developer.
                Message.Failed(if (error is IllegalArgumentException) couldNot else phoneFailureText(error, session.strings, couldNot))
            }
        }
    }

    private suspend fun <T> quietly(block: suspend () -> T): T? = try {
        block()
    } catch (error: Exception) {
        currentCoroutineContext().ensureActive()
        Log.w("PhoneGrab", "left out", error)
        null
    }

    // The pictures

    /** [draft] already has [next] moved by [at]. */
    private fun take(next: Held, draft: PhoneGrabDraft, at: PhoneGrabMove = PhoneGrabMove()) {
        picture?.let { if (it.rest == null) picture = it.copy(rest = move) }
        if (held?.unit?.id != next.unit.id) move = PhoneGrabMove()
        returned = null
        held = next
        paint(draft, next.piece, at)
    }

    private fun paint(draft: PhoneGrabDraft, piece: GrabPiece, at: PhoneGrabMove) {
        drawing?.cancel()
        drawing = session.scope.launch {
            try {
                draw(draft.layers(piece.instructions), at)
            } catch (error: Exception) {
                currentCoroutineContext().ensureActive()
                message = said(error)
            }
        }
    }

    private fun drop() {
        drawing?.cancel()
        drawing = null
        held = null
        picture = null
        returned = null
        move = PhoneGrabMove()
    }

    /** The three replace the picture together, then each its own finer one. */
    private suspend fun draw(layers: GrabLayers, at: PhoneGrabMove) = coroutineScope {
        val parts = listOf(layers.below, layers.held, layers.above)
        val images = arrayOfNulls<ImageBitmap>(parts.size)
        var glow: PhoneGrabGlow? = null
        // The same thing is already on the page: a coarse picture would only blur it.
        val fineOnly = picture?.rest == null && picture != null
        parts.forEachIndexed { index, svg ->
            if (svg != null) launch {
                painter.frames(svg, pixels).let { if (fineOnly) flowOf(it.last()) else it }.collect { image ->
                    if (index == 1) glow = painter.glow(image, pixels, zoom.scale)
                    images[index] = image
                    val held = images[1]
                    if (held != null && parts.indices.all { parts[it] == null || images[it] != null })
                        picture = Picture(images[0], held, images[2], glow, at)
                }
            }
        }
    }

    private companion object {
        const val REFUSAL_MILLIS = 2_500L
        const val SMALLEST_MOVE = 0.00005
    }
}
