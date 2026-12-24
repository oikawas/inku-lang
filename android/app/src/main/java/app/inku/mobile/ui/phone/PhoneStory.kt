package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.HistoryItemEntity
import org.json.JSONObject

/** The four scenes of a drawing, in order. */
enum class PhoneScene { Source, Phrases, Instructions, Picture }

/**
 * What the phone shows of a drawing (Swift `PhoneDrawingStory`): the running
 * drawing makes it from its material, ▶ from the saved records. Neither sends
 * anything. Placeholder: stage B fills the phrases and the scenes' parts.
 */
data class PhoneStory(
    val words: String,
    val fromPhoto: Boolean,
    val phrases: List<String>,
    val instructions: String,
    val scenes: List<PhoneScene>,
) {
    companion object {
        fun of(state: PhoneDrawingState): PhoneStory =
            PhoneStory(state.source, state.photo != null, emptyList(), state.material?.instructions.orEmpty(),
                listOf(PhoneScene.Source, PhoneScene.Instructions, PhoneScene.Picture))

        /** [context] is the saved work's record; without it only the phrases are missing. */
        fun of(work: HistoryItemEntity, context: JSONObject?, fromPhoto: Boolean): PhoneStory =
            PhoneStory(work.sourceText ?: work.originalInput, fromPhoto, emptyList(), work.normalizedDdl.orEmpty(), listOf(PhoneScene.Picture))
    }
}
