package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.ui.ddlTitleLineSpans
import app.inku.mobile.ui.trimDescription
import org.json.JSONObject

/** The four scenes of a drawing, in order. */
enum class PhoneScene { Source, Phrases, Instructions, Picture }

/** A line of the instructions as a scene shows it; [index] is its line in the source. */
data class PhoneStoryLine(val index: Int, val text: String, val isTitle: Boolean)

/**
 * What the phone shows of a drawing (Swift `PhoneDrawingStory`): the running
 * drawing makes it from its material, ▶ from the saved records. Neither sends
 * anything.
 */
data class PhoneStory(
    val words: String,
    val fromPhoto: Boolean,
    val phrases: List<String>,
    val instructions: String,
    val scenes: List<PhoneScene>,
) {
    companion object {
        fun of(state: PhoneDrawingState): PhoneStory {
            val phrases = phrases(state.material?.answer, state.source)
            return PhoneStory(state.source, state.photo != null, phrases, state.material?.instructions.orEmpty(),
                listOfNotNull(PhoneScene.Source, PhoneScene.Phrases.takeIf { phrases.isNotEmpty() }, PhoneScene.Instructions, PhoneScene.Picture))
        }

        /** [context] is the saved work's record; without it only the phrases are missing. */
        fun of(work: HistoryItemEntity, context: JSONObject?, fromPhoto: Boolean): PhoneStory {
            val photo = fromPhoto || context?.optJSONObject("image_ddl") != null
            // A photo's words are only the note of where it was taken.
            val words = if (photo) "" else trimDescription(work.sourceText ?: work.originalInput)
            val phrases = phrases(context?.optJSONObject("description_ddl")?.optJSONObject("composition")?.optJSONObject("answer"), words)
            val instructions = work.normalizedDdl.orEmpty()
            return PhoneStory(words, photo, phrases, instructions, listOfNotNull(
                PhoneScene.Source.takeIf { words.isNotEmpty() || photo },
                PhoneScene.Phrases.takeIf { phrases.isNotEmpty() },
                PhoneScene.Instructions.takeIf { instructions.isNotBlank() },
                PhoneScene.Picture,
            ))
        }

        /** The author's own words behind each thing, in the order they were written. */
        internal fun phrases(answer: JSONObject?, words: String): List<String> {
            val things = answer?.optJSONArray("things") ?: return emptyList()
            fun JSONObject.words(name: String) = (opt(name) as? String).orEmpty().trim()
            return (0 until things.length()).mapNotNull { things.optJSONObject(it) }
                .map { thing -> thing.words("quote").ifEmpty { thing.words("what") } }
                .filter(String::isNotEmpty).distinct()
                .sortedBy { text -> words.indexOf(text).takeIf { it >= 0 } ?: Int.MAX_VALUE }
        }

        /** The instructions that fit one scene: the start of every titled part, or of the text without titles. */
        fun excerpt(source: String, limit: Int = 16): List<PhoneStoryLine> {
            val titles = ddlTitleLineSpans(source).associateBy { it.first }
            val parts = mutableListOf(mutableListOf<PhoneStoryLine>())
            var offset = 0
            source.split('\n').forEachIndexed { index, raw ->
                val title = titles.containsKey(offset)
                offset += raw.length + 1
                val text = raw.trim()
                if (text.isEmpty()) return@forEachIndexed
                if (title) parts += mutableListOf(PhoneStoryLine(index, titleName(text), isTitle = true))
                else parts.last() += PhoneStoryLine(index, text, isTitle = false)
            }
            val shown = parts.filter { it.isNotEmpty() }
            val share = maxOf(2, limit / maxOf(1, shown.size))
            return shown.flatMap { it.take(share) }.take(limit)
        }

        /** A title line without its marks: 「月」 is shown as 月. */
        internal fun titleName(line: String): String = line.trim().let { text ->
            if (text.length > 2 && text.first() in "「\"“『" && text.last() in "」\"”』") text.substring(1, text.length - 1) else text
        }

        /**
         * How long ▶ stays on a scene. With the picture's frames
         * ([PhoneAssembly.interval]) and its last pause it takes about ten seconds.
         */
        fun millis(scene: PhoneScene): Long = when (scene) {
            PhoneScene.Source -> 1_700
            PhoneScene.Phrases -> 2_000
            PhoneScene.Instructions -> 2_900
            PhoneScene.Picture -> 1_200
        }
    }
}
