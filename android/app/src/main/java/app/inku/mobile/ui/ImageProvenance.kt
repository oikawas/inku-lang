package app.inku.mobile.ui

import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONObject

/**
 * The image settings ([SETTING_KEY_IMAGE_PROVENANCE]): what a chosen picture
 * writes into the image tab's source note. The Web's
 * `inku-image-provenance-settings` shape, `{"includeFileName": bool,
 * "includeExif": bool}`; each missing or damaged field is on, as the Web's
 * `parseImageProvenanceOptions` and Swift's `imageIncludeFileName ?? true`.
 */
data class ImageProvenanceOptions(
    val includeFileName: Boolean = true,
    val includeExif: Boolean = true,
) {
    fun toJson(): String = JSONObject().put("includeFileName", includeFileName).put("includeExif", includeExif).toString()

    companion object {
        fun fromJson(raw: String?): ImageProvenanceOptions {
            val value = raw?.let { runCatching { JSONObject(it) }.getOrNull() } ?: return ImageProvenanceOptions()
            fun flag(key: String) = (value.opt(key) as? Boolean) ?: true
            return ImageProvenanceOptions(includeFileName = flag("includeFileName"), includeExif = flag("includeExif"))
        }
    }
}

const val SETTING_KEY_IMAGE_PROVENANCE = "image_provenance_settings"

/**
 * The source note a chosen picture gives (Swift ImageProvenance.swift:14-48, Web
 * provenance.ts:56-79): the file name and the time taken on the first line, the
 * camera and the exposure on the second, each line joined with " · ". The Exif
 * is read and worded by the shared core (`image_exif_facts`,
 * `image_provenance_lines`); only the file name label is the host's. The core
 * reads JPEG, PNG `eXIf` and TIFF; GPS is never read.
 */
object ImageProvenance {
    /** A picture larger than this is not read for Exif (its file name still goes in). */
    const val MAX_EXIF_BYTES: Long = 20L * 1024L * 1024L

    /** Whether a picture of [size] bytes is read for Exif at all. */
    fun readsExif(size: Long): Boolean = size in 1..MAX_EXIF_BYTES

    /**
     * The note. [fileName] is null for a photo from the camera, which has none.
     * [facts] is the core's `image_exif_facts` answer, null when there is none.
     */
    fun text(fileName: String?, facts: JSONObject?, options: ImageProvenanceOptions, fileNameLabel: String): String {
        val first = mutableListOf<String>()
        val second = mutableListOf<String>()
        val name = fileName?.trim().orEmpty()
        if (options.includeFileName && name.isNotEmpty()) first += "$fileNameLabel: $name"
        if (options.includeExif && facts != null) {
            runCatching { lines(facts) }.getOrNull()?.let { (taken, camera) ->
                first += taken
                second += camera
            }
        }
        return listOf(first, second).filter { it.isNotEmpty() }.joinToString("\n") { it.joinToString(" · ") }
    }

    /** The core's `image_provenance_lines`: `first` (time taken) and `second` (camera and exposure). */
    fun lines(facts: JSONObject): Pair<List<String>, List<String>> {
        val answer = SavedWorkCore.call(JSONObject().put("action", "image_provenance_lines").put("facts", facts))
        fun strings(key: String) = answer.optJSONArray(key)?.let { array -> (0 until array.length()).map(array::getString) }.orEmpty()
        return strings("first") to strings("second")
    }

    /**
     * The shooting facts of a picture's original bytes (not the prepared JPEG,
     * which carries none), or null when there are none or they cannot be read.
     */
    fun exifFacts(bytes: ByteArray): JSONObject? = runCatching {
        val encoded = java.util.Base64.getEncoder().encodeToString(metadataPrefix(bytes))
        SavedWorkCore.call(JSONObject().put("action", "image_exif_facts").put("image_base64", encoded)).optJSONObject("facts")
    }.getOrNull()

    /**
     * The part of the bytes the core reads. A JPEG's metadata segments all come
     * before its scan, and the core's walk stops at the scan (`jpeg_exif`), so
     * only the bytes before it are sent: a photo's few hundred kilobytes rather
     * than its megabytes, three times over as base64 and JSON. The walk is the
     * core's own; anything it would not walk through is sent whole. PNG and TIFF
     * are sent whole.
     */
    internal fun metadataPrefix(bytes: ByteArray): ByteArray {
        if (bytes.size < 8 || bytes[0] != 0xff.toByte() || bytes[1] != 0xd8.toByte()) return bytes
        var at = 2
        while (at + 4 <= bytes.size) {
            if (bytes[at] != 0xff.toByte()) return bytes
            val marker = bytes[at + 1].toInt() and 0xff
            if (marker == 0xda || marker == 0xd9) return bytes.copyOf(at)
            val length = ((bytes[at + 2].toInt() and 0xff) shl 8) or (bytes[at + 3].toInt() and 0xff)
            at += 2 + length
        }
        return bytes
    }
}

/**
 * The source note after a picture is chosen (Swift AppModel.swift:1337-1342, Web
 * `fillImageProvenance`): a note the author typed stays, and the typed mark with
 * it; a typed note that is only spaces is filled again, and the mark comes down.
 * Returns the note and the mark.
 */
internal fun provenanceAfterImageChosen(current: String, typed: Boolean, automatic: String): Pair<String, Boolean> =
    if (typed && current.isNotBlank()) current to true else automatic to false
