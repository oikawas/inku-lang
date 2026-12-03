package app.inku.mobile.ui.export

import app.inku.mobile.pipeline.SavedWorkCore
import java.time.Instant
import java.time.ZoneId
import java.util.Base64
import org.json.JSONObject

/**
 * The work's capture date in an exported PNG. The chunks are written by the
 * core's `png_stamp_capture_date`, byte for byte as web's `pngMetadata.ts`.
 *
 * A PNG written by `Bitmap.compress` carries no date, so the file would show
 * the day it was shared rather than the day the work was made. Two chunks go
 * right after IHDR, which is where the PNG spec wants eXIf: an `eXIf` chunk
 * (PNG 1.5.0 / ISO 15948:2004+, read as EXIF by Finder, Preview, Lightroom,
 * exiftool) and a `tEXt` "Creation Time" entry for viewers that ignore eXIf.
 */
object PngCaptureDate {
    /**
     * [png] carrying [epochMillis], read in [zone], as its capture date. Input
     * that is not a PNG, or is too short to hold an IHDR, comes back unchanged
     * rather than corrupted.
     */
    fun stamp(png: ByteArray, epochMillis: Long, zone: ZoneId): ByteArray {
        val offsetMinutes = zone.rules.getOffset(Instant.ofEpochMilli(epochMillis)).totalSeconds / 60
        val answer = SavedWorkCore.call(
            JSONObject().put("action", "png_stamp_capture_date")
                .put("png_base64", Base64.getEncoder().encodeToString(png))
                .put("epoch_ms", epochMillis)
                .put("utc_offset_minutes", offsetMinutes),
        )
        if (!answer.optBoolean("stamped", false)) return png
        return Base64.getDecoder().decode(answer.getString("png_base64"))
    }
}
