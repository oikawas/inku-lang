package app.inku.mobile.ui

import app.inku.mobile.data.db.productFile
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The image settings and the source note a chosen picture gives (2026-12-07,
 * Swift ImageProvenance.swift, Web provenance.ts). The Exif is the shared core's;
 * the cases are the shared fixture's.
 */
class ImageProvenanceTest {
    private val fixture by lazy { JSONObject(productFile("fixtures/image-provenance-cases.json").readText()) }

    private fun cases(key: String): List<JSONObject> =
        fixture.getJSONArray(key).let { array -> (0 until array.length()).map(array::getJSONObject) }

    private fun case(name: String): JSONObject = cases("facts_cases").single { it.getString("name") == name }

    private fun bytes(case: JSONObject): ByteArray = java.util.Base64.getDecoder().decode(case.getString("image_base64"))

    /** A JSON object as sorted keys and values, numbers as doubles, to compare two answers. */
    private fun canon(value: JSONObject?): Map<String, Any?>? = value?.let { obj ->
        obj.keys().asSequence().sorted().associateWith { key -> obj.get(key).let { if (it is Number) it.toDouble() else it.toString() } }
    }

    private fun JSONArray?.strings(): List<String> = this?.let { array -> (0 until array.length()).map(array::getString) }.orEmpty()

    @Test fun theSettingsHaveTheWebsShapeAndAreOnByDefault() {
        assertEquals("image_provenance_settings", SETTING_KEY_IMAGE_PROVENANCE)
        val off = ImageProvenanceOptions(includeFileName = false, includeExif = false)
        assertEquals("""{"includeFileName":false,"includeExif":false}""".let(::JSONObject).toString(), JSONObject(off.toJson()).toString())
        assertEquals(off, ImageProvenanceOptions.fromJson(off.toJson()))
        assertEquals(ImageProvenanceOptions(), ImageProvenanceOptions.fromJson(null))
        assertEquals(ImageProvenanceOptions(), ImageProvenanceOptions.fromJson("not json"))
        // A damaged field is on; the other keeps its value.
        assertEquals(ImageProvenanceOptions(includeFileName = true, includeExif = false),
            ImageProvenanceOptions.fromJson("""{"includeFileName":"yes","includeExif":false}"""))
    }

    /** The core reads every fixture image as the Web does, GPS never included. */
    @Test fun theCoreReadsTheFixturesFacts() {
        cases("facts_cases").forEach { case ->
            val facts = ImageProvenance.exifFacts(bytes(case))
            val expected = case.opt("facts")
            if (expected == null || expected == JSONObject.NULL) {
                assertNull(case.getString("name"), facts)
            } else {
                assertEquals(case.getString("name"), canon(expected as JSONObject), canon(facts))
            }
        }
    }

    @Test fun theCoreWordsTheFixturesLines() {
        cases("line_cases").forEach { case ->
            val (first, second) = ImageProvenance.lines(case.getJSONObject("facts"))
            assertEquals(case.getString("name"), case.getJSONArray("first").strings(), first)
            assertEquals(case.getString("name"), case.getJSONArray("second").strings(), second)
        }
    }

    /** Two lines: the file name and the time taken, then the camera and the exposure, each joined with " · ". */
    @Test fun theNoteIsTwoLinesJoinedWithDots() {
        val facts = ImageProvenance.exifFacts(bytes(case("png_big_endian")))
        assertEquals(
            "ファイル名: DSC0001.png · 2025:03:09 07:08:09\nSONY ILCE-7M4 · f/2.8 · 0.8 s · ISO 400 · 24 mm",
            ImageProvenance.text(" DSC0001.png ", facts, ImageProvenanceOptions(), InkuStringsJa.imageProvenanceFileName),
        )
        // The label is the display language's.
        assertEquals(
            "File name: DSC0001.png · 2025:03:09 07:08:09\nSONY ILCE-7M4 · f/2.8 · 0.8 s · ISO 400 · 24 mm",
            ImageProvenance.text("DSC0001.png", facts, ImageProvenanceOptions(), InkuStringsEn.imageProvenanceFileName),
        )
    }

    @Test fun eachSwitchLeavesItsPartOut() {
        val facts = ImageProvenance.exifFacts(bytes(case("png_big_endian")))
        assertEquals(
            "2025:03:09 07:08:09\nSONY ILCE-7M4 · f/2.8 · 0.8 s · ISO 400 · 24 mm",
            ImageProvenance.text("DSC0001.png", facts, ImageProvenanceOptions(includeFileName = false), "File name"),
        )
        assertEquals("File name: DSC0001.png", ImageProvenance.text("DSC0001.png", facts, ImageProvenanceOptions(includeExif = false), "File name"))
        assertEquals("", ImageProvenance.text("DSC0001.png", facts, ImageProvenanceOptions(false, false), "File name"))
        // No Exif: the name alone; a blank name: nothing.
        assertEquals("File name: a.jpg", ImageProvenance.text("a.jpg", null, ImageProvenanceOptions(), "File name"))
        assertEquals("", ImageProvenance.text("  ", null, ImageProvenanceOptions(), "File name"))
    }

    /** The camera's photo has no file name: only its Exif goes in. */
    @Test fun aPhotoFromTheCameraHasOnlyItsExif() {
        val facts = ImageProvenance.exifFacts(bytes(case("jpeg_with_gps")))
        assertEquals("2026:05:05 05:05:05\nGoogle Pixel 8 · f/1.7", ImageProvenance.text(null, facts, ImageProvenanceOptions(), "File name"))
    }

    /** Only what the core would walk is sent: the same facts, from the bytes before the scan. */
    @Test fun aJpegIsSentUpToItsScan() {
        cases("facts_cases").forEach { case ->
            val whole = bytes(case)
            val prefix = ImageProvenance.metadataPrefix(whole)
            assertTrue(case.getString("name"), prefix.size <= whole.size)
            val viaPrefix = ImageProvenance.exifFacts(prefix)
            val viaWhole = runCatching {
                SavedWorkCore.call(
                    JSONObject().put("action", "image_exif_facts").put("image_base64", java.util.Base64.getEncoder().encodeToString(whole)),
                ).optJSONObject("facts")
            }.getOrNull()
            assertEquals(case.getString("name"), viaWhole?.toString(), viaPrefix?.toString())
        }
        // A JPEG with a large scan sends only its header and metadata.
        val jpeg = bytes(case("jpeg_little_full"))
        val scan = jpeg.indexOfScan()
        val large = jpeg.copyOf(scan) + byteArrayOf(0xff.toByte(), 0xda.toByte()) + ByteArray(5_000_000) + byteArrayOf(0xff.toByte(), 0xd9.toByte())
        assertEquals(scan, ImageProvenance.metadataPrefix(large).size)
        assertEquals(canon(ImageProvenance.exifFacts(jpeg)), canon(ImageProvenance.exifFacts(large)))
        assertTrue(canon(ImageProvenance.exifFacts(jpeg))!!.isNotEmpty())
        // A PNG is sent whole.
        val png = bytes(case("png_big_endian"))
        assertEquals(png.size, ImageProvenance.metadataPrefix(png).size)
    }

    private fun ByteArray.indexOfScan(): Int {
        var at = 2
        while (at + 4 <= size) {
            val marker = this[at + 1].toInt() and 0xff
            if (marker == 0xda || marker == 0xd9) return at
            at += 2 + (((this[at + 2].toInt() and 0xff) shl 8) or (this[at + 3].toInt() and 0xff))
        }
        return size
    }

    @Test fun aPictureOver20MiBIsNotReadForExif() {
        assertTrue(ImageProvenance.readsExif(20L * 1024 * 1024))
        assertFalse(ImageProvenance.readsExif(20L * 1024 * 1024 + 1))
        assertFalse(ImageProvenance.readsExif(0))
    }

    /** Swift AppModel.swift:1337-1342 and the Web's `fillImageProvenance`. */
    @Test fun aTypedNoteIsKeptAndABlankOneFilledAgain() {
        assertEquals("自分の文" to true, provenanceAfterImageChosen("自分の文", typed = true, automatic = "ファイル名: a.jpg"))
        assertEquals("ファイル名: a.jpg" to false, provenanceAfterImageChosen("  \n", typed = true, automatic = "ファイル名: a.jpg"))
        assertEquals("ファイル名: b.jpg" to false, provenanceAfterImageChosen("ファイル名: a.jpg", typed = false, automatic = "ファイル名: b.jpg"))
        assertEquals("" to false, provenanceAfterImageChosen("old", typed = false, automatic = ""))
    }

    private val viewModel by lazy { productFile("android/app/src/main/java/app/inku/mobile/ui/InkuViewModel.kt").readText() }
    private val app by lazy { productFile("android/app/src/main/java/app/inku/mobile/ui/InkuApp.kt").readText() }

    private fun body(start: String): String = viewModel.substringAfter(start).substringBefore("\n    }\n")

    @Test fun typingRaisesTheMarkAndClearingOrTheCameraLowersIt() {
        assertTrue(body("fun setImageTabProvenance(").contains("imageTabProvenanceTyped = true"))
        assertTrue(body("fun clearImageTabSelection(").contains("imageTabProvenanceTyped = false"))
        val camera = body("fun onCameraCaptureResult(")
        assertTrue(camera.contains("imageTabProvenance = \"\",\n            imageTabProvenanceTyped = false"))
        assertTrue(camera.contains("imageProvenanceOf(file, fileName = null,"))
        // The settings change only the next picture.
        assertFalse(body("fun setImageProvenanceOptions(").contains("imageTabProvenance"))
    }

    @Test fun aChosenPictureIsReadForItsNameAndExifBeforeItsCopyIsDeleted() {
        val select = viewModel.substringAfter("fun selectImageFromUri(").substringBefore("\n    private fun displayNameOf(")
        val read = select.indexOf("imageProvenanceOf(copied, fileName, provenanceOptions, fileNameLabel)")
        assertTrue(read > 0)
        assertTrue(select.contains("displayNameOf(uri)"))
        assertTrue(read < select.indexOf("loadPreparedImageIntoTab("))
        assertTrue(read < select.indexOf("cameraFiles.delete(tempFile)"))
        assertTrue(select.contains("automaticProvenance = provenance"))
        assertTrue(body("private fun displayNameOf(").contains("OpenableColumns.DISPLAY_NAME"))
        val load = body("private suspend fun loadPreparedImageIntoTab(")
        assertTrue(load.contains("provenanceAfterImageChosen(current.imageTabProvenance, current.imageTabProvenanceTyped, automaticProvenance)"))
        val restore = body("private suspend fun restorePersistedSettings()")
        assertTrue(restore.contains("settings[SETTING_KEY_IMAGE_PROVENANCE]?.let(ImageProvenanceOptions::fromJson)"))
    }

    @Test fun theSettingsPageAndTheNoteField() {
        assertEquals("tab-image", settingsPaneIcon(SettingsPane.Image))
        val page = app.substringAfter("private fun ImageSettingsPanel(").substringBefore("\n}\n")
        assertTrue(page.contains("includeFileName = it"))
        assertTrue(page.contains("includeExif = it"))
        assertTrue(page.contains("S.settingsImageProvenanceExifNote"))
        // Right after the making group, in a group of its own.
        val list = app.substringAfter("SettingsListItem(pane = SettingsPane.Demo").substringBefore("CompactLabel(S.settingsConnectionsAndModels)")
        assertTrue(list.contains("SettingsListItem(pane = SettingsPane.Image, title = S.imageTab, sub = S.settingsImageHint"))
        assertFalse(list.contains("CompactLabel("))
        val field = productFile("android/app/src/main/java/app/inku/mobile/ui/studio/ImageDrawPanel.kt").readText()
            .substringAfter("value = state.imageTabProvenance,").substringBefore("modifier = Modifier.fillMaxWidth()")
        assertFalse(field.contains("singleLine = true"))
        assertTrue(field.contains("minLines = 2"))
    }
}
