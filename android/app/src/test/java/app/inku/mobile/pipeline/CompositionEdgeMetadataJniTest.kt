package app.inku.mobile.pipeline

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

/**
 * What the two composition refinements record, written by the core through
 * the production JNI entry (composition_rules.rs, action `metadata`).
 */
class CompositionEdgeMetadataJniTest {
    private val parentAnswer = JSONObject().put("form", "diagonal").put("main_law", "rhythm")

    private fun ask(kind: String, settings: JSONObject, locked: Boolean = false): Map<String, Any?> =
        CompositionEdgeMetadata.ask(
            NativePipelineBridge::compositionRules,
            CompositionEdgeMetadata.request(kind, settings, "node-parent", parentAnswer, historyFound = true, descriptionLocked = locked),
        )

    private fun canonical(value: Any?) = CoreIdentityJson.canonical(value)

    @Test
    fun aChangedMainLawRecordsBothLawsAndTheNewForm() {
        val metadata = ask(
            "composition_form_change",
            JSONObject().put("composition_form", "centered").put("composition_main_law", "balance"),
        )
        assertEquals(
            canonical(mapOf("main_law_from" to "rhythm", "main_law_to" to "balance", "form" to "centered")),
            canonical(metadata),
        )
    }

    @Test
    fun aChangedFormAloneRecordsBothForms() {
        val metadata = ask("composition_form_change", JSONObject().put("composition_form", "centered"))
        assertEquals(canonical(mapOf("form_from" to "diagonal", "form_to" to "centered")), canonical(metadata))
    }

    @Test
    fun aMovedPlaceRecordsTheCorePlace() {
        val place = JSONObject().put("title", "月").put("thing", 1).put("at_from", "center").put("at", "upper_left")
        val metadata = ask("layout_change", JSONObject().put("derivation_metadata", JSONObject().put("place", place)))
        assertEquals(canonical(mapOf("place" to place)), canonical(metadata))
    }

    @Test
    fun aParentHeldByItsDdlRefusesACompositionChangeButNotAMove() {
        val refused = assertThrows(PipelineHostException::class.java) {
            ask("composition_form_change", JSONObject().put("composition_form", "centered"), locked = true)
        }
        assertEquals("description_locked", refused.message)
        val place = JSONObject().put("title", "月").put("thing", 1).put("at_from", "center").put("at", "upper_left")
        ask("layout_change", JSONObject().put("derivation_metadata", JSONObject().put("place", place)), locked = true)
    }
}
