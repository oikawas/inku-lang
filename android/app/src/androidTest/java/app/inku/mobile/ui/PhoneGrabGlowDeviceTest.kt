package app.inku.mobile.ui

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.unit.IntSize
import androidx.test.ext.junit.runners.AndroidJUnit4
import app.inku.mobile.ui.phone.phoneGrabGlow
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** The light around a held thing, with the example of Swift `testTheGlowLeavesThinPaintAsItIs`. */
@RunWith(AndroidJUnit4::class)
class PhoneGrabGlowDeviceTest {
    @Test
    fun theGlowLeavesThinPaintAsItIs() {
        val image = Bitmap.createBitmap(200, 200, Bitmap.Config.ARGB_8888)
        Canvas(image).drawRect(60f, 60f, 140f, 140f, Paint().apply { color = Color.argb(15, 128, 77, 26) })
        val glow = phoneGrabGlow(image, IntSize(200, 200), 1f)
        for (light in listOf(glow.color, glow.rim).map { it.asAndroidBitmap() }) {
            assertTrue("inside the thing", Color.alpha(light.getPixel(100, 100)) < 8)
            assertTrue("beside it", Color.alpha(light.getPixel(100, 59)) > 100)
        }
    }
}
