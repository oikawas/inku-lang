package app.inku.mobile.ui.phone

import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONObject

/** Words of a description, as UTF-16 positions, and the section of the instructions they became. */
data class PhonePhrase(val range: IntRange, val section: String)

/** [names] in source order, each once; [phrases] in the description's order, never overlapping. */
data class PhoneSections(val names: List<String>, val phrases: List<PhonePhrase>)

/** Which words each titled section came from, as the core answers it (`instruction_sections`). */
fun phoneSections(description: String, ddl: String): PhoneSections {
    val answer = SavedWorkCore.call(JSONObject().put("action", "instruction_sections")
        .put("description", description).put("ddl", ddl))
    val names = answer.getJSONArray("sections")
    val phrases = answer.getJSONArray("phrases")
    return PhoneSections(
        names = (0 until names.length()).map(names::getString),
        phrases = (0 until phrases.length()).map(phrases::getJSONObject).map {
            PhonePhrase(it.getInt("start_utf16") until it.getInt("end_utf16"), it.getString("section"))
        },
    )
}
