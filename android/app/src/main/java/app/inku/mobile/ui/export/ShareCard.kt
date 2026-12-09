package app.inku.mobile.ui.export

import android.content.Context
import android.graphics.Bitmap
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.render.NativeRasterOutput
import app.inku.mobile.render.RustArtworkRasterizer
import java.io.File
import java.nio.ByteBuffer
import org.json.JSONObject

/** The share card as the core composes it: an SVG of the card's own size. */
internal data class ShareCardSvg(val svg: String, val width: Int, val height: Int)

internal const val SHARE_CARD_FONT_FILE = "NotoSerifJP-Variable.ttf"
internal const val SHARE_CARD_FONT_ASSET_DIR = "sharecard-font"

/**
 * The headnote as the Server writes it (history.py): `sourceText` when it is not
 * empty, otherwise `originalInput`. Neither is trimmed.
 */
internal fun shareCardHeadnote(sourceText: String?, originalInput: String): String =
    if (sourceText.isNullOrEmpty()) originalInput else sourceText

internal fun composeShareCardSvg(
    workSvg: String,
    headnote: String,
    seal: Boolean = true,
    title: String = "",
    date: String = "",
    model: String = "",
): ShareCardSvg {
    val request = JSONObject()
        .put("action", "card_svg")
        .put("work_svg", workSvg)
        .put("headnote", headnote)
        .put("seal", seal)
    if (title.isNotBlank()) request.put("title", title.trim())
    if (date.isNotBlank()) request.put("date", date.trim())
    if (model.isNotBlank()) request.put("model", model.trim())
    val reply = SavedWorkCore.call(request)
    return ShareCardSvg(reply.getString("svg"), reply.getInt("width"), reply.getInt("height"))
}

/** Draw the card at its own width with the named font files (no machine fonts). */
internal fun rasterizeShareCard(
    card: ShareCardSvg,
    fontPaths: List<String>,
    rasterizer: RustArtworkRasterizer = RustArtworkRasterizer(),
): NativeRasterOutput =
    rasterizer.rasterizeRawWithFonts(card.svg, fontPaths, targetWidth = card.width, targetHeight = card.height)

internal fun NativeRasterOutput.toPngBytes(): ByteArray {
    val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    try {
        val tight = if (stride == width * 4) pixels else ByteArray(width * height * 4).also { out ->
            for (row in 0 until height) System.arraycopy(pixels, row * stride, out, row * width * 4, width * 4)
        }
        bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(tight))
        return java.io.ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    } finally {
        bitmap.recycle()
    }
}

/**
 * Write the bundled Noto Serif JP to `filesDir/fonts` on first use and return its path.
 * Blocking file work: callers run it off the main thread (the card runs on Dispatchers.IO).
 */
private val shareCardFontLock = Any()

internal fun ensureShareCardFont(context: Context): File = synchronized(shareCardFontLock) {
    val target = File(File(context.filesDir, "fonts").apply { mkdirs() }, SHARE_CARD_FONT_FILE)
    val assetPath = "$SHARE_CARD_FONT_ASSET_DIR/$SHARE_CARD_FONT_FILE"
    val assetLength = context.assets.openFd(assetPath).use { it.length }
    if (target.isFile && target.length() == assetLength) return@synchronized target
    val partial = File.createTempFile("$SHARE_CARD_FONT_FILE.", ".part", target.parentFile)
    try {
        context.assets.open(assetPath).use { input -> partial.outputStream().use { input.copyTo(it) } }
        check(partial.length() == assetLength) { "share card font copy is short" }
        check(partial.renameTo(target)) { "share card font could not be moved into place" }
    } finally {
        if (partial.exists()) partial.delete()
    }
    target
}

internal fun shareCardHeadnote(item: HistoryItemEntity): String = shareCardHeadnote(item.sourceText, item.originalInput)
