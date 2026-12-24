package app.inku.mobile.ui.phone

import android.graphics.Bitmap

data class PhoneAssemblyFrame(val image: Bitmap, val instructionCount: Int)

/** The picture being put together, line by line of the Score. */
object PhoneAssembly {
    /**
     * [request] is a `lineAnimation` request; [pixels] the longer side.
     * No frames means that the picture is shown as it is. Placeholder: stage B
     * calls `NativePipelineBridge.lineAnimation` and rasterizes its frames.
     */
    suspend fun frames(request: String, pixels: Int): List<PhoneAssemblyFrame> = emptyList()
}
