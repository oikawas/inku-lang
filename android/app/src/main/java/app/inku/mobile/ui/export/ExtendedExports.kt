package app.inku.mobile.ui.export

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Typeface
import androidx.core.content.FileProvider
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.renderingCatalogId
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.render.RustArtworkRasterizer
import java.io.File
import kotlin.math.ceil
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal data class ContactSheetLayout(
    val columns: Int,
    val rows: Int,
    val cellPx: Int,
    val marginPx: Int,
    val widthPx: Int,
    val heightPx: Int,
)

internal fun computeContactSheetLayout(itemCount: Int, cellPx: Int = 360, marginPx: Int = 24): ContactSheetLayout {
    val count = itemCount.coerceIn(1, 24)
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

internal suspend fun shareWorkCardPng(context: Context, item: HistoryItemEntity) {
    val file = withContext(Dispatchers.IO) {
        val artwork = RustArtworkRasterizer().rasterize(item.displaySvg, targetHeight = 1080)
        try {
            val pad = 64
            val footerHeight = 240
            val cardW = artwork.width + pad * 2
            val cardH = artwork.height + pad * 2 + footerHeight
            val card = Bitmap.createBitmap(cardW, cardH, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(card)
            canvas.drawColor(Color.rgb(248, 246, 241))

            // Subtle frame around artwork
            val framePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = Color.rgb(218, 214, 206)
                style = Paint.Style.STROKE
                strokeWidth = 2f
            }
            val artRect = RectF(pad.toFloat(), pad.toFloat(), (pad + artwork.width).toFloat(), (pad + artwork.height).toFloat())
            canvas.drawBitmap(artwork, null, artRect, Paint(Paint.FILTER_BITMAP_FLAG))
            canvas.drawRect(artRect, framePaint)

            val captionPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = Color.rgb(34, 34, 34)
                textSize = 34f
                typeface = Typeface.create(Typeface.SERIF, Typeface.NORMAL)
            }
            val metaPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = Color.rgb(110, 110, 110)
                textSize = 24f
                typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.NORMAL)
            }

            val caption = item.originalInput.trim().replace("\n", " ").take(48)
            val textY = artRect.bottom + 76f
            if (caption.isNotEmpty()) {
                canvas.drawText(caption, pad.toFloat(), textY, captionPaint)
            }
            val catalogName = ColorCatalogs.all.firstOrNull { it.id == item.renderingCatalogId }?.name ?: item.renderingCatalogId
            val hashLabel = if (item.renderHash != null) "F${item.renderHashShort}  ·  " else ""
            val metaLine = "${hashLabel}${catalogName}  ·  inku"
            canvas.drawText(metaLine, pad.toFloat(), artRect.bottom + 146f, metaPaint)

            val outDir = File(context.cacheDir, "exports").apply { mkdirs() }
            val outFile = File(outDir, "inku-card-${item.renderHashShort.ifBlank { item.id.take(8) }}.png")
            outFile.outputStream().use { card.compress(Bitmap.CompressFormat.PNG, 100, it) }
            card.recycle()
            outFile
        } finally {
            artwork.recycle()
        }
    }
    sharePngFile(context, file, "inku share card")
}

internal suspend fun shareContactSheetPng(context: Context, items: List<HistoryItemEntity>) {
    val capped = items.take(24)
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
        outFile.outputStream().use { sheet.compress(Bitmap.CompressFormat.PNG, 100, it) }
        sheet.recycle()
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
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    context.startActivity(Intent.createChooser(intent, subject))
}
