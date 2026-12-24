package app.inku.mobile.ui.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RectF
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.unit.IntSize
import app.inku.mobile.ui.ArtworkBitmapCache
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext

/** Draws as the page draws the work itself, so its pictures come from the same store. */
internal object ArtworkGrabPainter : PhoneGrabPainter {
    override fun frames(svg: String, pixels: IntSize): Flow<ImageBitmap> =
        ArtworkBitmapCache.frames(svg, pixels, 0).map { it.bitmap.asImageBitmap() }

    override suspend fun glow(image: ImageBitmap, pixels: IntSize, zoom: Float): PhoneGrabGlow = withContext(Dispatchers.Default) {
        phoneGrabGlow(image.asAndroidBitmap(), pixels, zoom)
    }
}

/**
 * The held thing's own shape, widened twice: a light rim outside a colored one
 * shows on any ground. The shape itself is cut out, so that thin paint keeps
 * its color while it is held. The widths stay the same on the screen at any
 * [zoom]. [pixels] gives the paper's proportions; a coarse [image] is square.
 */
internal fun phoneGrabGlow(image: Bitmap, pixels: IntSize, zoom: Float): PhoneGrabGlow {
    val near = maxOf(1f, zoom)
    val scale = minOf(1f, SIDE * minOf(near, 2f) / maxOf(pixels.width, pixels.height))
    val size = IntSize(maxOf(1, (pixels.width * scale).roundToInt()), maxOf(1, (pixels.height * scale).roundToInt()))
    // The shape with even its thinnest paint made opaque: each pass lays the picture over itself.
    var solid = spread(image, size)
    repeat(SOLID_PASSES) { solid = spread(solid, size, twice = true) }
    return PhoneGrabGlow(
        rim = spread(solid, size, RIM / near, cut = solid).asImageBitmap(),
        color = spread(solid, size, COLOR / near, cut = solid).asImageBitmap(),
    )
}

private fun spread(image: Bitmap, size: IntSize, radius: Float = 0f, twice: Boolean = false, cut: Bitmap? = null): Bitmap {
    val result = Bitmap.createBitmap(size.width, size.height, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(result)
    val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    val frame = RectF(0f, 0f, size.width.toFloat(), size.height.toFloat())
    canvas.drawBitmap(image, null, frame, paint)
    if (twice) canvas.drawBitmap(image, null, frame, paint)
    val distance = maxOf(size.width, size.height) * radius
    if (distance > 0) repeat(STEPS) { step ->
        val angle = step * 2 * PI / STEPS
        val reach = if (step % 2 == 0) distance else distance * 0.6f
        canvas.drawBitmap(image, null, RectF(frame).apply { offset(cos(angle).toFloat() * reach, sin(angle).toFloat() * reach) }, paint)
    }
    cut?.let {
        paint.xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_OUT)
        canvas.drawBitmap(it, null, frame, paint)
    }
    return result
}

/** The longer side the light is made at; twice that in an enlarged picture. */
private const val SIDE = 640f
private const val SOLID_PASSES = 7
private const val STEPS = 16
/** Widths in parts of the longer side. */
private const val COLOR = 0.006f
private const val RIM = 0.011f
