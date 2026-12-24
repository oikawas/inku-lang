package app.inku.mobile.ui.export

import android.content.Context
import android.graphics.Bitmap
import app.inku.mobile.data.catalogRequest
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.render.NativeRasterOutput
import app.inku.mobile.render.RustArtworkRasterizer
import java.io.File
import java.nio.ByteBuffer
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale
import org.json.JSONObject

/** The share card as the core composes it: an SVG of the card's own size. */
internal data class ShareCardSvg(val svg: String, val width: Int, val height: Int)

const val SETTING_KEY_SHARE_CARD = "share_card_settings"

/** What the share card prints beside the work and its words (Swift `ExportOptions.card*`). A work has no title here. */
data class ShareCardSettings(val seal: Boolean = true, val includeDate: Boolean = false, val includeModel: Boolean = false) {
    fun toJson(): JSONObject = JSONObject().put("seal", seal).put("include_date", includeDate).put("include_model", includeModel)

    companion object {
        fun fromJson(raw: String?): ShareCardSettings {
            if (raw.isNullOrBlank()) return ShareCardSettings()
            return runCatching {
                val saved = JSONObject(raw)
                ShareCardSettings(saved.optBoolean("seal", true), saved.optBoolean("include_date", false), saved.optBoolean("include_model", false))
            }.getOrDefault(ShareCardSettings())
        }
    }
}

/** The day the work was made, as every host's card writes it. */
internal fun shareCardDate(createdAt: Long): String =
    if (createdAt <= 0) "" else CARD_DATE.format(Instant.ofEpochMilli(createdAt))

private val CARD_DATE = DateTimeFormatter.ofPattern("yyyy.MM.dd", Locale.ROOT).withZone(ZoneOffset.UTC)

/** The model that wrote the instructions, without its service (Swift `cardModelLabel`). */
internal fun shareCardModel(stage1Model: String?, stage2Model: String?): String {
    val model = listOf(stage2Model, stage1Model).firstNotNullOfOrNull { it?.trim()?.ifEmpty { null } } ?: return ""
    val name = model.substringAfter(':', "").trim()
    return if (name.isNotEmpty() && model.substringBefore(':').trim().lowercase(Locale.ROOT) in modelServices) name else model
}

private val modelServices: Set<String> by lazy {
    fun ids(answer: JSONObject) = answer.getJSONArray("providers").let { rows -> (0 until rows.length()).map { rows.getJSONObject(it).getString("id") } }
    // The vendor names the other hosts' cards strip too, and this device's own service.
    setOf("azure", "bedrock", "cohere", "deepseek", "fireworks", "google", "groq", "local", "mistral", "mlx", "openrouter",
        "together", "vertex", "xai", "chatgpt", "local-litert-lm") +
        ids(catalogRequest("providers", JSONObject().put("host", "android"))) + ids(catalogRequest("retired_providers"))
}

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

internal fun composeShareCardSvg(item: HistoryItemEntity, settings: ShareCardSettings): ShareCardSvg = composeShareCardSvg(
    item.displaySvg,
    shareCardHeadnote(item),
    seal = settings.seal,
    date = if (settings.includeDate) shareCardDate(item.createdAt) else "",
    model = if (settings.includeModel) shareCardModel(item.stage1Model, item.stage2Model) else "",
)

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
