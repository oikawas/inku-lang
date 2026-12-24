package app.inku.mobile.ui.export

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import androidx.core.content.FileProvider
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.render.RustArtworkRasterizer
import java.io.ByteArrayOutputStream
import java.io.File
import kotlin.math.ceil
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val CONTACT_SHEET_WORK_LIMIT = 24

internal suspend fun loadContactSheetWorks(
    ids: Collection<String>,
    load: suspend (String) -> HistoryItemEntity?,
): List<HistoryItemEntity> {
    val works = ArrayList<HistoryItemEntity>(minOf(ids.size, CONTACT_SHEET_WORK_LIMIT))
    for (id in ids) {
        val work = load(id) ?: continue
        works.add(work)
        if (works.size == CONTACT_SHEET_WORK_LIMIT) break
    }
    return works
}

internal data class ContactSheetLayout(
    val columns: Int,
    val rows: Int,
    val cellPx: Int,
    val marginPx: Int,
    val widthPx: Int,
    val heightPx: Int,
)

internal fun computeContactSheetLayout(itemCount: Int, cellPx: Int = 360, marginPx: Int = 24): ContactSheetLayout {
    val count = itemCount.coerceIn(1, CONTACT_SHEET_WORK_LIMIT)
    val columns = when {
        count <= 1 -> 1
        count <= 4 -> 2
        count <= 9 -> 3
        else -> 4
    }
    val rows = ceil(count.toDouble() / columns.toDouble()).toInt().coerceAtLeast(1)
    val widthPx = marginPx * (columns + 1) + cellPx * columns
    val heightPx = marginPx * (rows + 1) + cellPx * rows
    return ContactSheetLayout(columns, rows, cellPx, marginPx, widthPx, heightPx)
}

internal suspend fun shareWorkCardPng(
    context: Context,
    item: HistoryItemEntity,
    watermarkSettings: WatermarkSettings = WatermarkSettings(),
    cardSettings: ShareCardSettings = ShareCardSettings(),
) {
    // Everything here runs on Dispatchers.IO: the font is written out to filesDir
    // and the card is drawn off the main thread.
    val file = withContext(Dispatchers.IO) {
        val card = composeShareCardSvg(item, cardSettings)
        val font = ensureShareCardFont(context)
        val rawPng = rasterizeShareCard(card, listOf(font.absolutePath)).toPngBytes()
        val png = WatermarkCore.applyPng(
            rawPng,
            settings = watermarkSettings,
            context = WatermarkContext.fromItem(item, "card"),
        )
        val outDir = File(context.cacheDir, "exports").apply { mkdirs() }
        File(outDir, "inku-card-${item.renderHashShort.ifBlank { item.id.take(8) }}.png").also { it.writeBytes(png) }
    }
    sharePngFile(context, file, "inku share card")
}

internal suspend fun shareContactSheetPng(
    context: Context,
    items: List<HistoryItemEntity>,
    watermarkSettings: WatermarkSettings = WatermarkSettings(),
) {
    val capped = items.take(CONTACT_SHEET_WORK_LIMIT)
    if (capped.isEmpty()) return
    val file = withContext(Dispatchers.IO) {
        val layout = computeContactSheetLayout(capped.size)
        val sheet = Bitmap.createBitmap(layout.widthPx, layout.heightPx, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(sheet)
        canvas.drawColor(Color.rgb(245, 244, 240))
        val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.rgb(210, 208, 202)
            style = Paint.Style.STROKE
            strokeWidth = 2f
        }
        val bitmapPaint = Paint(Paint.FILTER_BITMAP_FLAG)

        capped.forEachIndexed { index, item ->
            val col = index % layout.columns
            val row = index / layout.columns
            val left = layout.marginPx + col * (layout.cellPx + layout.marginPx)
            val top = layout.marginPx + row * (layout.cellPx + layout.marginPx)
            val bmp = runCatching { RustArtworkRasterizer().rasterize(item.displaySvg, targetHeight = layout.cellPx) }.getOrNull()
            if (bmp != null) {
                try {
                    val scale = min(layout.cellPx.toFloat() / bmp.width, layout.cellPx.toFloat() / bmp.height)
                    val dstW = (bmp.width * scale).toInt()
                    val dstH = (bmp.height * scale).toInt()
                    val dstLeft = left + (layout.cellPx - dstW) / 2
                    val dstTop = top + (layout.cellPx - dstH) / 2
                    canvas.drawBitmap(bmp, null, Rect(dstLeft, dstTop, dstLeft + dstW, dstTop + dstH), bitmapPaint)
                } finally {
                    bmp.recycle()
                }
            }
            canvas.drawRect(left.toFloat(), top.toFloat(), (left + layout.cellPx).toFloat(), (top + layout.cellPx).toFloat(), borderPaint)
        }

        val outDir = File(context.cacheDir, "exports").apply { mkdirs() }
        val outFile = File(outDir, "inku-contact-sheet-${capped.size}.png")
        val rawBytes = ByteArrayOutputStream().use { out ->
            sheet.compress(Bitmap.CompressFormat.PNG, 100, out)
            out.toByteArray()
        }
        sheet.recycle()
        val stamped = WatermarkCore.applyPng(
            rawBytes,
            settings = watermarkSettings,
            context = WatermarkContext(exportKind = "contact_sheet"),
        )
        outFile.writeBytes(stamped)
        outFile
    }
    sharePngFile(context, file, "inku contact sheet")
}

private fun sharePngFile(context: Context, file: File, subject: String) {
    val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
    val intent = Intent(Intent.ACTION_SEND).apply {
        type = "image/png"
        putExtra(Intent.EXTRA_STREAM, uri)
        putExtra(Intent.EXTRA_SUBJECT, subject)
        // The share sheet reads its preview through this.
        clipData = android.content.ClipData.newRawUri(subject, uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    context.startActivity(Intent.createChooser(intent, subject))
}
