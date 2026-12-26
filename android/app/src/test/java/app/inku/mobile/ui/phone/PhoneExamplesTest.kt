package app.inku.mobile.ui.phone

import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneExamplesStrings
import app.inku.mobile.ui.i18n.phoneSettingsStrings
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The example descriptions over the native core (with Web `examples.test.ts`), and what choosing one does to 「作る」. */
class PhoneExamplesTest {
    private val ja = UiLanguage.Ja
    private val en = UiLanguage.En

    private val defaults = SavedWorkCore.call(JSONObject().put("action", "settings_defaults"))
    private val limits = defaults.getJSONObject("limits").getJSONObject("example_descriptions")
    private fun first(language: UiLanguage) = defaults.getJSONObject("example_descriptions").getJSONArray(language.code).strings()
    private fun JSONArray.strings() = List(length(), ::getString)

    /** The phone's setting; [gate] holds an answer back. */
    private class Store(var kept: String? = null) : PhoneExampleStore {
        var readFails = false
        var writeFails = false
        var gate: CompletableDeferred<Unit>? = null
        override suspend fun read(): String? {
            gate?.await()
            if (readFails) error("no database")
            return kept
        }
        override suspend fun write(json: String) {
            if (writeFails) error("disk full")
            kept = json
        }
    }

    private fun examples(store: Store) = PhoneExamples(CoroutineScope(Dispatchers.Unconfined), store)
    private val PhoneExamples.now get() = state.value
    private val PhoneExamples.lists get() = state.value.lists!!
    private fun PhoneExamples.texts(language: UiLanguage) = lists.rows.getValue(language).map { it.text }
    private fun PhoneExamples.id(language: UiLanguage, index: Int) = lists.rows.getValue(language)[index].id
    private fun Store.languages() = JSONObject(kept!!).keys().asSequence().toSet()

    @Test
    fun textsAreRewrittenOrderedAndRemovedAndKeptOnlyBySaving() {
        val store = Store()
        val examples = examples(store)
        assertNull("nothing to edit before the lists arrive", examples.add(ja))
        examples.load()
        assertEquals(first(ja), examples.texts(ja))
        assertEquals(first(en), examples.lists.saved[en])
        assertFalse(examples.now.canSave)

        examples.setText(ja, examples.id(ja, 1), " 椿\r\n ")
        examples.move(ja, examples.id(ja, 1), -1)
        examples.move(ja, examples.id(ja, 0), -1)
        examples.remove(ja, examples.id(ja, 1))
        assertEquals(listOf(" 椿\r\n ") + first(ja).drop(2), examples.texts(ja))
        assertEquals(listOf(true, false), listOf(ja, en).map(examples.lists::changed))
        assertNull(store.kept)

        val edited = examples.id(ja, 0)
        examples.save()
        assertTrue(examples.now.justSaved)
        assertFalse(examples.lists.dirty)
        assertEquals("only the language that was changed", setOf("ja"), store.languages())
        assertEquals(listOf("椿") + first(ja).drop(2), examples.texts(ja))
        assertNotEquals("the field is made again over the kept text", edited, examples.id(ja, 0))

        // The app started again.
        val again = examples(store).also { it.load() }
        assertEquals(listOf("椿") + first(ja).drop(2), again.lists.saved[ja])
        assertEquals(first(en), again.lists.saved[en])
    }

    @Test
    fun aLanguagePutBackFollowsTheFirstTextsAgain() {
        val store = Store("""{"ja":["椿"],"en":["plum"]}""")
        val examples = examples(store).also { it.load() }
        assertFalse(examples.lists.isFirst(ja))
        examples.putBack(ja)
        assertTrue(examples.lists.isFirst(ja) && examples.now.canSave)
        examples.save()
        assertEquals("the other language keeps what was saved", setOf("en"), store.languages())
        assertEquals(first(ja), examples.lists.saved[ja])
        assertEquals(listOf("plum"), examples.lists.saved[en])
    }

    @Test
    fun aListMayBeEmptyAndEmptyFieldsAreNotKept() {
        val examples = examples(Store()).also { it.load() }
        while (examples.texts(en).isNotEmpty()) examples.remove(en, examples.id(en, 0))
        examples.save()
        assertEquals(emptyList<String>(), examples.lists.saved[en])
        assertNotNull(examples.add(en))
        examples.setText(en, examples.id(en, 0), " \n")
        assertFalse("an empty field is not a change", examples.lists.dirty)
    }

    @Test
    fun nothingIsAddedOverTheLimit() {
        val examples = examples(Store("""{"ja":[]}""")).also { it.load() }
        repeat(limits.getInt("count")) { assertEquals(examples.add(ja), examples.id(ja, it)) }
        assertNull(examples.add(ja))
        assertEquals(limits.getInt("count"), examples.texts(ja).size)
    }

    @Test
    fun aTextOverTheLimitIsNotSaved() {
        val store = Store()
        val examples = examples(store).also { it.load() }
        val most = "𠮷".repeat(limits.getInt("text"))
        examples.setText(en, examples.id(en, 0), most + "x")
        assertTrue(examples.lists.tooLong(examples.lists.rows.getValue(en)[0]))
        assertFalse(examples.now.canSave)
        examples.save()
        assertNull(store.kept)
        examples.setText(en, examples.id(en, 0), " $most ")
        assertTrue("counted by character, without the space around it", examples.now.canSave)
        examples.save()
        assertEquals(most, examples.lists.saved.getValue(en)[0])
    }

    @Test
    fun aSaveThatFailsKeepsTheWriting() {
        val store = Store().apply { writeFails = true }
        val examples = examples(store).also { it.load() }
        examples.setText(ja, examples.id(ja, 0), "梅")
        examples.save()
        assertTrue(examples.now.saveFailed && examples.now.canSave)
        assertFalse(examples.now.justSaved)
        // Opening the page again leaves what is being written.
        examples.load()
        assertEquals("梅", examples.texts(ja)[0])
        assertEquals(first(ja), examples.lists.saved[ja])
        val edited = examples.id(ja, 0)
        examples.discard()
        assertEquals(first(ja), examples.texts(ja))
        assertNotEquals(edited, examples.id(ja, 0))
        assertFalse(examples.now.saveFailed)
    }

    @Test
    fun nothingChangesWhileItIsSaved() {
        val store = Store()
        val examples = examples(store).also { it.load() }
        examples.setText(ja, examples.id(ja, 0), "梅")
        val written = examples.lists
        store.gate = CompletableDeferred()
        examples.save()
        assertTrue(examples.now.saving)
        examples.setText(ja, examples.id(ja, 0), "桜")
        examples.move(ja, examples.id(ja, 0), 1)
        examples.remove(ja, examples.id(ja, 0))
        examples.putBack(ja)
        examples.discard()
        examples.load()
        assertNull(examples.add(ja))
        assertEquals(written, examples.lists)
        store.gate!!.complete(Unit)
        assertFalse(examples.now.saving)
        assertEquals("梅", examples.lists.saved.getValue(ja)[0])
    }

    @Test
    fun whatCannotBeReadSaysSoAndCanBeReadAgain() {
        val store = Store("""{"ja":["椿"]}""").apply { readFails = true }
        val examples = examples(store).also { it.load() }
        assertTrue(examples.now.loadFailed)
        assertNull("the first texts do not stand in", examples.now.lists)
        store.readFails = false
        examples.load()
        assertFalse(examples.now.loadFailed)
        assertEquals(listOf("椿"), examples.lists.saved[ja])
    }

    @Test
    fun aBrokenSettingIsNothingKept() {
        for (kept in listOf("not json", "[]", """{"ja":"椿"}""")) {
            val examples = examples(Store(kept)).also { it.load() }
            assertEquals(kept, first(ja), examples.lists.saved[ja])
            examples.setText(ja, examples.id(ja, 0), "梅")
            examples.save()
            assertTrue(kept, examples.now.justSaved)
        }
    }

    @Test
    fun theLanguageOfTheScreenComesFirstAndTheWordsAreItsOwn() {
        assertEquals(listOf(ja, en), phoneExampleLanguages(ja))
        assertEquals(listOf(en, ja), phoneExampleLanguages(en))
        val texts = phoneExamplesStrings(en).run {
            listOf(title, pickerHint, settingsHint, settingsNote, unsavedTab(languageName(ja)), close, edit, empty, loading, loadFailed, loadAgain,
                count(languageName(en), 1, 2), textLabel(1), up(1), down(1), delete, remove(1), tooLong(1), none, add, putBack(languageName(ja)), save,
                discard, unsaved, saved, saveFailed, replaceQuestion, replaceBody, replaceConfirm, keepWriting)
        }
        assertEquals(emptyList<String>(), texts.filter { text -> text.any { it > '\u2fff' } })
        assertEquals("例文 3 を上へ", phoneExamplesStrings(ja).up(3))
        assertEquals("日本語の例文（9 / 10件）", phoneExamplesStrings(ja).run { count(languageName(ja), 9, 10) })
        for (language in UiLanguage.entries) assertEquals(phoneExamplesStrings(language).title, phoneSettingsStrings(language).examples)
    }

    // --- Choosing one -----------------------------------------------------------

    init { CanvasAspects.installRegistry(NativePipelineBridge.canvasRegistry()) }

    private fun phone(model: PhoneRunTest.Model = PhoneRunTest.Model.Draws, test: suspend (PhoneRunTest.Phone) -> Unit) = runBlocking {
        val scope = CoroutineScope(coroutineContext + SupervisorJob(coroutineContext[Job]) + CoroutineExceptionHandler { _, _ -> })
        try { test(PhoneRunTest.Phone(PhoneRunTest.Disk(), scope, model)) } finally { scope.cancel() }
    }

    private val PhoneRunTest.Phone.sheet get() = session.navigation.state.value.sheet

    @Test
    fun aChosenTextGoesIntoTheWordsAndNothingIsDrawn() = phone { phone ->
        phone.session.navigation.openSheet(PhoneSheet.Examples)
        assertTrue(phone.session.chooseExample("a red circle"))
        assertEquals(PhoneSheet.Make, phone.sheet)
        assertEquals("a red circle", phone.session.drawing.words.value)
        assertTrue(phone.session.drawing.exampleArrived)
        assertTrue(phone.drawn.isEmpty() && phone.asked.isEmpty())
        // Another takes its place without a question.
        phone.session.navigation.openSheet(PhoneSheet.Examples)
        assertTrue(phone.session.chooseExample("a blue circle"))
        phone.session.drawing.draw(phone.session.drawing.words.value)
        phone.settled()
        val sent = phone.drawn.single()
        assertEquals("a blue circle", sent.description)
        assertNull(sent.parentHistoryId)
        assertEquals(phone.ui.value.drawDefaults.describe.modelId, sent.stage1Model)
        phone.drawsNext()
    }

    @Test
    fun theAuthorsWritingIsThrownAwayOnlyWhenSaid() = phone { phone ->
        val drawing = phone.session.drawing
        drawing.setWords("  \n")
        assertFalse(drawing.hasWriting)
        drawing.setWords("my own words")
        phone.session.navigation.openSheet(PhoneSheet.Examples)
        assertFalse(phone.session.chooseExample("an example"))
        assertEquals("the window and the words stay", PhoneSheet.Examples to "my own words", phone.sheet to drawing.words.value)
        assertTrue(phone.session.chooseExample("an example", discard = true))
        assertEquals("an example", drawing.words.value)
        drawing.setWords(" an example\n")
        assertFalse(drawing.hasWriting)
        drawing.setWords("an example, changed")
        assertTrue(drawing.hasWriting)
    }

    @Test
    fun anExampleThatComesBackFromAFailureOrAStopIsNotWriting() {
        phone(PhoneRunTest.Model.Fails) { phone ->
            phone.session.chooseExample("orange circles")
            phone.session.drawing.draw(phone.session.drawing.words.value)
            phone.settled()
            assertNotNull(phone.session.drawing.state.value.failure)
            assertEquals("orange circles", phone.session.drawing.words.value)
            assertFalse(phone.session.drawing.hasWriting)
        }
        phone(PhoneRunTest.Model.Waits) { phone ->
            phone.session.chooseExample("orange circles")
            phone.session.drawing.draw(phone.session.drawing.words.value)
            phone.until { phone.asked.isNotEmpty() }
            phone.session.drawing.stop()
            phone.settled()
            assertEquals("orange circles", phone.session.drawing.words.value)
            assertFalse(phone.session.drawing.hasWriting)
        }
    }

    @Test
    fun anExampleThatComesBackFromAReviewIsNotWriting() = phone(PhoneRunTest.Model.Fails) { phone ->
        phone.direct = "qwzx."
        phone.session.chooseExample("orange circles\n")
        phone.session.drawing.draw(phone.session.drawing.words.value)
        phone.settled()
        assertNotNull(phone.session.review.state.value)
        // Emptied meanwhile, the window gets the words of the run back.
        phone.session.drawing.setWords("")
        phone.session.review.finishReview(redraw = true)
        phone.until { phone.session.review.state.value == null }
        assertEquals("orange circles", phone.session.drawing.words.value)
        assertFalse(phone.session.drawing.hasWriting)
        phone.drawsNext()
    }

    @Test
    fun editingTheExamplesOpensTheSettingsOnceAndLeavesTheWords() = phone { phone ->
        val turned = mutableListOf<SettingsPane>()
        val navigation = phone.session.navigation
        phone.session.drawing.setWords("my own words")
        navigation.openSheet(PhoneSheet.Examples)
        phone.session.openSettings(SettingsPane.Examples, turned::add)
        assertEquals(PhoneNavigationState(path = listOf(PhoneRoute.Settings(SettingsPane.Examples))), navigation.state.value)
        assertTrue(turned.isEmpty())
        // From a window over the settings themselves.
        navigation.openSheet(PhoneSheet.Examples)
        phone.session.openSettings(SettingsPane.Models, turned::add)
        assertEquals(PhoneNavigationState(path = listOf(PhoneRoute.Settings(SettingsPane.Examples))), navigation.state.value)
        assertEquals(listOf(SettingsPane.Models), turned)
        assertEquals("my own words", phone.session.drawing.words.value)
    }
}
