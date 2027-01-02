package app.inku.mobile.ui.export

import android.content.Context
import android.content.Intent
import androidx.core.content.FileProvider
import app.inku.mobile.data.db.HistoryItemEntity
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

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
