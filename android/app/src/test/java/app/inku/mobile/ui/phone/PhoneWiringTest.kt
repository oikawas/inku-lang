package app.inku.mobile.ui.phone

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The phone's screens draw, review and refine by themselves (plan §2.1). Each
 * name here leads through the studio's state -- its selected work, its tab,
 * its waiting run -- where a drawing after a photo once stopped without a word.
 */
class PhoneWiringTest {
    private fun source(relative: String): File =
        listOf(File("src/main/java/app/inku/mobile/$relative"), File("app/src/main/java/app/inku/mobile/$relative")).first(File::exists)

    private val studio = Regex("""\b(startQuickDraw|runSubmit|presentPipelineView|openHistoryPresentation|enterWorkContext|openRefinement|setTab|selectedModelId)\b""")

    private fun names(text: String) = studio.findAll(text).map { it.value }.toList()

    @Test
    fun noPhoneScreenGoesThroughTheStudio() {
        val files = source("ui/phone").walkTopDown().filter { it.extension == "kt" }.toList()
        assertTrue("the phone's sources were not found", files.size > 10)
        assertEquals(emptyList<String>(), files.flatMap { file -> names(file.readText()).map { "${file.name}: $it" } })
    }

    @Test
    fun theCheckSeesEachName() {
        assertEquals(listOf("setTab", "selectedModelId"), names("viewModel.setTab(x); state.selectedModelId; setTable()"))
    }

    @Test
    fun theAppOpensThePhoneAndTheStartMovesNoScreen() {
        assertTrue(source("MainActivity.kt").readText().contains("{ InkuApp() }"))
        assertTrue(source("ui/InkuApp.kt").readText().contains("legacy: Boolean = false"))
        val start = source("ui/InkuViewModel.kt").readText().substringAfter("repository.restoreActivePipeline() }").substringBefore(".onFailure")
        assertTrue(start.contains("phone.review.present(view)"))
        assertEquals(emptyList<String>(), names(start))
    }
}
