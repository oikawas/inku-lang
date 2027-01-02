package app.inku.mobile.ui.phone

import app.inku.mobile.ui.sourceSection
import app.inku.mobile.data.db.ModelAssetEntity
import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.camera.CameraCaptureState
import app.inku.mobile.ui.camera.CameraFailure
import app.inku.mobile.ui.i18n.InkuStringsJa
import app.inku.mobile.ui.settings.DrawDefaultEntry
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.settings.DrawDefaultsState
import app.inku.mobile.ui.stopsOnpu
import app.inku.mobile.ui.withPhoneRun
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The run flag, the exhibit's Onpu, the notice and 「描く準備」 as plain functions of the state. */
class PhoneSeamStateTest {
    @Test
    fun oneRunAtATimeOverTheWholeApp() {
        val running = InkuUiState().withPhoneRun()
        assertEquals(true, running?.isRunning)
        assertNull(running?.withPhoneRun())
        assertNull(InkuUiState(isDrawing = true).withPhoneRun())
        assertNull(InkuUiState(refinementBusy = true).withPhoneRun())
        assertNotNull(running?.copy(phoneRunning = false)?.withPhoneRun())
    }

    @Test
    fun theExhibitsOnpuStopsOnlyBehindAnotherAppOrForARun() {
        assertTrue("no screen shows the work", InkuUiState().stopsOnpu("w", foreground = true))
        val exhibit = InkuUiState(phoneExhibitId = "w")
        assertFalse(exhibit.stopsOnpu("w", foreground = true))
        assertTrue(exhibit.stopsOnpu("other", foreground = true))
        assertTrue(exhibit.stopsOnpu("w", foreground = false))
        assertTrue(exhibit.copy(phoneRunning = true).stopsOnpu("w", foreground = true))
    }

    @Test
    fun aFailureOfTheOnpuTheRestoreOrTheCameraIsSaid() {
        assertNull(phoneNotice(InkuUiState(message = null), InkuStringsJa))
        assertEquals("曲", phoneNotice(InkuUiState(message = "曲"), InkuStringsJa))
        assertEquals("棚", phoneNotice(InkuUiState(message = "曲", workNotice = "棚"), InkuStringsJa))
        assertEquals(InkuStringsJa.cameraCaptureUnavailable,
            phoneNotice(InkuUiState(message = null, cameraCaptureState = CameraCaptureState.Failed(CameraFailure.CaptureUnavailable)), InkuStringsJa))
    }

    private fun kinds(guide: PhoneDrawGuide) = guide.steps.map { it.kind to it.done }

    @Test
    fun theGuideNamesTheFirstThingMissing() {
        val other = PhoneModel("chatgpt:m", "m", ready = true)
        fun guide(facts: PhoneDrawGuide.Facts) = PhoneDrawGuide.of(DrawDefaultPurpose.Describe, facts, other)
        val none = guide(PhoneDrawGuide.Facts())
        assertEquals(listOf(PhoneDrawGuide.Kind.Chosen to false), kinds(none))
        val key = guide(PhoneDrawGuide.Facts(modelId = "openai:x", reason = "model_not_offered", keyMissing = true))
        assertEquals(PhoneDrawGuide.Kind.Key, key.problem?.kind)
        assertEquals(other, key.shortcut)
        assertEquals(PhoneDrawGuide.Kind.Connection, guide(PhoneDrawGuide.Facts(modelId = "x:y", reason = "provider_not_found")).problem?.kind)
        assertEquals(PhoneDrawGuide.Kind.SignIn, guide(PhoneDrawGuide.Facts(modelId = "chatgpt:x", chatGpt = true, reason = "chatgpt_not_connected")).problem?.kind)
        assertEquals(PhoneDrawGuide.Kind.Model, guide(PhoneDrawGuide.Facts(modelId = "openai:x", reason = "model_not_offered")).problem?.kind)
        val local = guide(PhoneDrawGuide.Facts(modelId = "local-litert-lm:x", local = true, downloaded = false))
        assertEquals(PhoneDrawGuide.Kind.Download, local.problem?.kind)
        val ready = guide(PhoneDrawGuide.Facts(modelId = "openai:x"))
        assertTrue(ready.ready)
        assertNull(ready.shortcut)
        assertNull(guide(PhoneDrawGuide.Facts(modelId = "chatgpt:m", chatGpt = true, reason = "chatgpt_unpublished")).shortcut)
    }

    private fun openAi(key: String?) = ProviderSettingEntity("openai", "OpenAI", "openai", "https://api.openai.com/v1", key,
        """["gpt-6.1-terra"]""", isEnabled = true, isDefaultLocal = false, updatedAt = 0)
    private val local = ProviderSettingEntity("local-litert-lm", "LiteRT-LM", "litert-lm", null, null, """["local-litert-lm:gemma"]""",
        isEnabled = true, isDefaultLocal = true, updatedAt = 0)
    private fun asset(state: String) = ModelAssetEntity(id = "a", providerId = "local-litert-lm", modelId = "local-litert-lm:gemma",
        displayName = "Gemma", qualityTier = "", downloadUrl = null, licenseUrl = null, licenseAcceptedAt = null, localPath = null,
        expectedSha256 = null, downloadState = state, bytesDownloaded = 0, bytesTotal = null, updatedAt = 0)

    private fun state(key: String?, download: String, model: String) = InkuUiState(
        providerSettings = listOf(openAi(key), local), modelAssets = listOf(asset(download)),
        drawDefaults = DrawDefaultsState(describe = DrawDefaultEntry(modelId = model)))

    @Test
    fun aServiceWithoutAKeyOffersNoModelAndTheOnDeviceOnesStay() {
        val without = state(key = null, download = "license_required", model = "openai:gpt-6.1-terra")
        assertEquals(listOf("local-litert-lm"), phoneUsableModels(without, DrawDefaultPurpose.Describe).map { it.providerId })
        val guide = phoneDrawGuide(without, DrawDefaultPurpose.Describe)
        assertEquals(PhoneDrawGuide.Kind.Key, guide.problem?.kind)
        assertNull("nothing can draw now", guide.shortcut)
        assertEquals(PhoneMakeTarget.Guide, phoneMakeTarget(running = false, needsReview = false, guide = guide))

        val with = state(key = "kept", download = "ready", model = "openai:gpt-6.1-terra")
        assertEquals(setOf("local-litert-lm", "openai"), phoneUsableModels(with, DrawDefaultPurpose.Describe).map { it.providerId }.toSet())
        val ready = phoneDrawGuide(with, DrawDefaultPurpose.Describe)
        assertTrue(ready.toString(), ready.ready)
        assertEquals(PhoneMakeTarget.Words, phoneMakeTarget(running = false, needsReview = false, guide = ready))
        assertEquals(PhoneMakeTarget.Review, phoneMakeTarget(running = false, needsReview = true, guide = guide))
        assertEquals(PhoneMakeTarget.Unavailable, phoneMakeTarget(running = true, needsReview = true, guide = ready))
    }

    @Test
    fun anOnDeviceModelNotDownloadedIsAStepOfTheGuide() {
        val guide = phoneDrawGuide(state(key = "kept", download = "ready_to_download", model = "local-litert-lm:gemma"), DrawDefaultPurpose.Describe)
        assertEquals(PhoneDrawGuide.Kind.Download, guide.problem?.kind)
        assertEquals("openai:gpt-6.1-terra", guide.shortcut?.id)
    }

    /** The window of the settings and of 「描く準備」 offers what the make page offers. */
    @Test
    fun theWindowThatChoosesAModelLeavesOutAServiceWithoutAKey() {
        fun shown(key: String?, purpose: DrawDefaultPurpose) =
            usableModelGroups(state(key, "license_required", "openai:gpt-6.1-terra"), purpose).associate { (row, models) -> row.providerId to models.map { it.qualifiedId } }
        assertEquals(mapOf("local-litert-lm" to listOf("local-litert-lm:gemma")), shown(null, DrawDefaultPurpose.Describe))
        assertEquals(listOf("openai:gpt-6.1-terra"), shown("kept", DrawDefaultPurpose.Describe)["openai"])
        val with = state("kept", "ready", "")
        assertEquals(phoneUsableModels(with, DrawDefaultPurpose.Image).flatMap { group -> group.models.map { it.id } },
            usableModelGroups(with, DrawDefaultPurpose.Image).flatMap { group -> group.second.map { it.qualifiedId } })
        val app = java.io.File("src/main/java/app/inku/mobile/ui/InkuApp.kt").readText()
        val picker = sourceSection(app, "internal fun DrawDefaultModelPickerSheet(", "\n@Composable")

        assertTrue(picker.contains("usableModelGroups("))
        assertFalse(picker.contains("drawDefaultModelGroups("))
    }
}
