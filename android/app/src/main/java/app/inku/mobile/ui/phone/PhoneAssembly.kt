package app.inku.mobile.ui.phone

import android.graphics.Bitmap
import android.util.Log
import app.inku.mobile.pipeline.ASSEMBLY_FRAMES
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.render.NativeDisplayBridge
import app.inku.mobile.render.NativeDisplayException
import app.inku.mobile.render.RustArtworkRasterizer
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONObject

data class PhoneAssemblyFrame(
    val image: Bitmap,
    val instructionCount: Int,
    /** The source lines this frame adds, from 1. */
    val lines: List<IntRange> = emptyList(),
)

/** One picture of the core's answer before it is drawn. */
internal data class PhoneVectorFrame(val svg: String, val instructionCount: Int, val lines: List<IntRange>)

/** The picture being put together, line by line of the Score. */
object PhoneAssembly {
    /** The longer side of a frame; the finished picture replaces the last one. */
    const val PIXELS = 600
    /** How long a finished drawing waits for its frames, from its save. */
    const val FINISHED_LIMIT_MILLIS = 1_500L
    /** How long ▶ stays on the instructions for its frames, after its scenes. */
    const val REPLAY_LIMIT_MILLIS = 3_000L
    private const val PLAYBACK_MILLIS = 6_000L
    private const val INTERVAL_MILLIS = 260L

    // The core call cannot be interrupted, so whoever stops waiting leaves it to end by itself.
    private val background = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    fun interval(count: Int): Long = minOf(INTERVAL_MILLIS, PLAYBACK_MILLIS / maxOf(1, count))

    /**
     * [request] is a `lineAnimation` request; [pixels] the longer side.
     * No frames means that the picture is shown as it is.
     */
    suspend fun frames(request: String, pixels: Int): List<PhoneAssemblyFrame> = withContext(Dispatchers.Default) {
        try {
            val answer = NativePipelineBridge.lineAnimation(request.encodeToByteArray()).decodeToString()
            chosen(vectors(answer)).map { frame ->
                currentCoroutineContext().ensureActive()
                PhoneAssemblyFrame(raster(frame.svg, pixels), frame.instructionCount, frame.lines)
            }
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            Log.w("InkuDrawing", "line animation skipped: ${error.message}")
            emptyList()
        }
    }

    /** Starts the frames ahead of the moment they are shown; [ready] waits for them. */
    fun begin(request: String, pixels: Int): Deferred<List<PhoneAssemblyFrame>> = background.async { frames(request, pixels) }

    /** The frames if they are there within [limitMillis]; none, and no more work on them, when they are late. */
    suspend fun ready(frames: Deferred<List<PhoneAssemblyFrame>>?, limitMillis: Long): List<PhoneAssemblyFrame> {
        frames ?: return emptyList()
        if (limitMillis <= 0 && !frames.isCompleted) {
            frames.cancel()
            return emptyList()
        }
        return withTimeoutOrNull(maxOf(1, limitMillis)) { frames.await() } ?: emptyList<PhoneAssemblyFrame>().also { frames.cancel() }
    }

    internal fun vectors(answer: String): List<PhoneVectorFrame> {
        val json = JSONObject(answer)
        val rows = json.optJSONArray("frames") ?: throw IllegalStateException("${json.optString("error")} ${json.optString("message")}".trim())
        return (0 until rows.length()).map { index ->
            val row = rows.getJSONObject(index)
            val lines = row.optJSONArray("lines")
            PhoneVectorFrame(row.getString("svg"), row.getInt("instruction_count"), (0 until (lines?.length() ?: 0)).mapNotNull {
                val range = lines?.optJSONArray(it)?.takeIf { pair -> pair.length() == 2 } ?: return@mapNotNull null
                (range.getInt(0)..range.getInt(1)).takeUnless(IntRange::isEmpty)
            })
        }
    }

    /** At most [ASSEMBLY_FRAMES] of [all], each with the lines of the ones left out before it. Fewer than three show nothing being made. */
    internal fun chosen(all: List<PhoneVectorFrame>): List<PhoneVectorFrame> {
        if (all.size <= 2) return emptyList()
        val count = minOf(all.size, ASSEMBLY_FRAMES)
        var begin = 0
        return (0 until count).map { index ->
            val end = index * (all.size - 1) / (count - 1)
            all[end].copy(lines = all.subList(begin, end + 1).flatMap { it.lines }).also { begin = end + 1 }
        }
    }

    private fun raster(svg: String, pixels: Int): Bitmap = try {
        val scene = NativeDisplayBridge.prepare(svg)
        try {
            NativeDisplayBridge.rasterize(scene.handle, pixels, pixels)
        } finally {
            NativeDisplayBridge.close(scene.handle)
        }
    } catch (failure: NativeDisplayException) {
        if (failure.kind != "unsupported") throw failure
        RustArtworkRasterizer().rasterize(svg, pixels, pixels)
    }
}
