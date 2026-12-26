package app.inku.mobile.ui.phone

import android.util.Log
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.trimDescription
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/** Where the changed languages are kept, as the core's JSON; null while none was ever changed. */
internal interface PhoneExampleStore {
    suspend fun read(): String?
    suspend fun write(json: String)
}

internal class RepositoryPhoneExampleStore(private val repository: InkuRepository) : PhoneExampleStore {
    override suspend fun read(): String? = repository.getSetting(KEY)
    override suspend fun write(json: String) = repository.saveSetting(KEY, json)

    private companion object {
        const val KEY = "example_descriptions"
    }
}

/** Two sets, not translations of each other. */
internal typealias PhoneExampleTexts = Map<UiLanguage, List<String>>

/** The language of the screen comes first. */
internal fun phoneExampleLanguages(screen: UiLanguage): List<UiLanguage> = UiLanguage.entries.sortedByDescending { it == screen }

/** One text being edited. The id keeps its field when the order changes; a text put there from outside gets a new one. */
internal data class PhoneExampleRow(val id: Int, val text: String)

/** What the core says: the first texts, how many of them and how long. */
internal data class PhoneExampleRules(val first: PhoneExampleTexts, val count: Int, val length: Int)

internal data class PhoneExampleLists(val rules: PhoneExampleRules, val saved: PhoneExampleTexts, val rows: Map<UiLanguage, List<PhoneExampleRow>>) {
    fun kept(language: UiLanguage): List<String> = rows.getValue(language).map { keptText(it.text) }.filter(String::isNotEmpty)
    fun changed(language: UiLanguage): Boolean = kept(language) != saved[language]
    fun isFirst(language: UiLanguage): Boolean = kept(language) == rules.first[language]
    fun tooLong(row: PhoneExampleRow): Boolean = keptText(row.text).let { it.codePointCount(0, it.length) } > rules.length
    val dirty: Boolean get() = rows.keys.any(::changed)

    /** What the core keeps of a text. */
    private fun keptText(text: String) = trimDescription(text.replace("\r\n", "\n").replace('\r', '\n'))
}

internal data class PhoneExamplesState(
    /** Null until they are read: the first texts never stand in for the author's. */
    val lists: PhoneExampleLists? = null,
    val loadFailed: Boolean = false,
    val saving: Boolean = false,
    val saveFailed: Boolean = false,
    val justSaved: Boolean = false,
) {
    val canSave: Boolean get() = !saving && lists != null && lists.dirty && lists.rows.values.flatten().none(lists::tooLong)
}

/**
 * The example descriptions 「作る」 offers, and the copy of them the settings
 * edit (Web `examples.svelte.ts`). The copy outlives the page; nothing is kept
 * on the phone before [save].
 */
internal class PhoneExamples(private val scope: CoroutineScope, private val store: PhoneExampleStore) {
    private val mutableState = MutableStateFlow(PhoneExamplesState())
    val state: StateFlow<PhoneExamplesState> = mutableState.asStateFlow()

    /** Counts what replaces the lists, so that an older answer does not. */
    private var turn = 0
    private var nextId = 0

    /** Reads the kept texts. What is being written stays; a language left alone follows them. */
    fun load() {
        if (state.value.saving) return
        val mine = ++turn
        mutableState.update { it.copy(loadFailed = false, justSaved = false) }
        scope.launch {
            try {
                val rules = rules()
                val texts = texts(normalized(stored(), "round").getJSONObject("examples"))
                if (mine == turn) mutableState.update { it.copy(lists = lists(rules, texts, it.lists)) }
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                Log.w("PhoneExamples", "the examples could not be read", error)
                if (mine == turn) mutableState.update { it.copy(loadFailed = true) }
            }
        }
    }

    fun setText(language: UiLanguage, id: Int, text: String) = edit(language) { rows, _ -> rows.map { if (it.id == id) it.copy(text = text) else it } }

    /** An empty text at the end: its id, or null at the limit. */
    fun add(language: UiLanguage): Int? {
        val row = row("")
        edit(language) { rows, rules -> if (rows.size < rules.count) rows + row else rows }
        return row.id.takeIf { state.value.lists?.rows?.get(language)?.lastOrNull() == row }
    }

    fun remove(language: UiLanguage, id: Int) = edit(language) { rows, _ -> rows.filter { it.id != id } }

    /** One place up (-1) or down (1). */
    fun move(language: UiLanguage, id: Int, step: Int) = edit(language) { rows, _ ->
        val from = rows.indexOfFirst { it.id == id }
        if (from < 0 || from + step !in rows.indices) rows else rows.toMutableList().apply { add(from + step, removeAt(from)) }
    }

    /** The first texts of one language, put in the fields and saved with the rest. */
    fun putBack(language: UiLanguage) = edit(language) { _, rules -> rules.first.getValue(language).map(::row) }

    fun discard() = mutableState.update {
        if (it.saving || it.lists == null) it
        else it.copy(lists = lists(it.lists.rules, it.lists.saved, null), saveFailed = false, justSaved = false)
    }

    fun save() {
        val lists = state.value.takeIf { it.canSave }?.lists ?: return
        turn++
        mutableState.update { it.copy(saving = true, saveFailed = false, justSaved = false) }
        scope.launch {
            try {
                // Only what was changed here goes over what is kept.
                val request = normalized(stored(), "round").getJSONObject("saved")
                lists.rows.keys.filter(lists::changed).forEach { request.put(it.code, JSONArray(lists.kept(it))) }
                val answer = normalized(request, "refuse")
                store.write(answer.getJSONObject("saved").toString())
                val texts = texts(answer.getJSONObject("examples"))
                mutableState.update { it.copy(lists = lists(lists.rules, texts, null), loadFailed = false, saving = false, justSaved = true) }
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                Log.w("PhoneExamples", "the examples could not be saved", error)
                mutableState.update { it.copy(saving = false, saveFailed = true) }
            }
        }
    }

    private fun edit(language: UiLanguage, change: (List<PhoneExampleRow>, PhoneExampleRules) -> List<PhoneExampleRow>) {
        val now = state.value
        val lists = now.lists?.takeIf { !now.saving } ?: return
        mutableState.value = now.copy(lists = lists.copy(rows = lists.rows + (language to change(lists.rows.getValue(language), lists.rules))))
    }

    private fun row(text: String) = PhoneExampleRow(nextId++, text)

    /** The fields of [before] stay where they were changed, and where nothing new is kept. */
    private fun lists(rules: PhoneExampleRules, saved: PhoneExampleTexts, before: PhoneExampleLists?) = PhoneExampleLists(rules, saved,
        saved.mapValues { (language, texts) ->
            before?.takeIf { it.changed(language) || it.saved[language] == texts }?.rows?.get(language) ?: texts.map(::row)
        })

    /** A value that cannot be read is nothing kept. */
    private suspend fun stored(): JSONObject = store.read()?.let {
        try { JSONObject(it) } catch (_: JSONException) { null }
    } ?: JSONObject()

    private fun normalized(examples: JSONObject, mode: String): JSONObject =
        SavedWorkCore.call(JSONObject().put("action", "normalize_example_descriptions").put("examples", examples).put("mode", mode))

    private fun rules(): PhoneExampleRules {
        val defaults = SavedWorkCore.call(JSONObject().put("action", "settings_defaults"))
        val limits = defaults.getJSONObject("limits").getJSONObject("example_descriptions")
        return PhoneExampleRules(texts(defaults.getJSONObject("example_descriptions")), limits.getInt("count"), limits.getInt("text"))
    }

    private fun texts(value: JSONObject): PhoneExampleTexts = UiLanguage.entries.associateWith { language ->
        value.getJSONArray(language.code).let { list -> List(list.length(), list::getString) }
    }
}

/**
 * Puts [text] in 「作る」 and goes back to it; nothing is drawn. False, with
 * nothing changed, while that would throw away what the author wrote.
 */
internal fun PhoneSession.chooseExample(text: String, discard: Boolean = false): Boolean {
    if (!discard && drawing.hasWriting) return false
    drawing.putExample(text)
    navigation.closeExamples()
    return true
}
