package app.inku.mobile.ui.phone

import app.inku.mobile.data.PhoneLibraryStore
import app.inku.mobile.data.db.DescriptionGroupFacts
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.data.db.HostSqlite
import app.inku.mobile.data.db.PhoneLibraryRows
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.i18n.UiLanguage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.take
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The library by series, over the production SQL (the examples of Swift `LibrarySeriesTests` and `PhoneHomeTests`). */
class PhoneLibraryTest {
    private class Fixture(val rows: PhoneLibraryRows, scope: CoroutineScope) {
        val works = MutableStateFlow<List<HistoryListItem>>(emptyList())
        val trashed = MutableStateFlow<List<HistoryListItem>>(emptyList())
        val ui = MutableStateFlow(InkuUiState(uiLanguage = UiLanguage.Ja))
        val photos = mutableSetOf<String>()
        val asked = mutableListOf<String>()
        val store = PhoneLibraryStore(rows) { ids ->
            asked += ids
            ids.associateWith { DescriptionGroupFacts(it, null, it in photos) }
        }
        val library: PhoneLibrary = PhoneLibrary(works, trashed, { store }, ui, scope, { navigation })
        val navigation: PhoneNavigation = PhoneNavigation(listed = { library.listed() })

        fun read() {
            works.value = rows.summaries()
            trashed.value = rows.summaries(trashed = true)
        }

        suspend fun series(starred: Boolean = false) = library.series(starred).first()
    }

    private fun library(block: suspend CoroutineScope.(Fixture) -> Unit) = HostSqlite().use { host ->
        runBlocking { withTimeout(30_000) { block(Fixture(PhoneLibraryRows(host), this@runBlocking)) } }
    }

    @Test
    fun eachSeriesShowsItsNewestWorkWithTheCountOutsideTheTrash() = library { at ->
        at.rows.fixture()
        at.read()
        val series = at.series()
        assertEquals(listOf("node-a1", "node-b1", "node-c1"), series.map { it.key })
        assertEquals(listOf("a3", "b1", "c1"), series.map { it.representative.id })
        assertEquals(listOf(3, 1, 1), series.map { it.count })
        assertEquals(series.map { it.entry }, at.library.listed())
    }

    @Test
    fun starredShowsTheNewestStarredWorkAndKeepsTheWholeCountAndPlace() = library { at ->
        at.rows.fixture()
        at.rows.execute("UPDATE history_items SET starred = 1 WHERE id IN ('b1', 'd1')")
        at.read()
        // a2 (5) is older than b1 (7), but its series was drawn in last.
        val series = at.series(starred = true)
        assertEquals(listOf("a2", "b1"), series.map { it.representative.id })
        assertEquals(listOf(3, 1), series.map { it.count })
        at.library.starredOnly.value = true
        assertEquals(series.map { it.entry }, at.library.listed())
    }

    @Test
    fun worksOfOneMomentAreOrderedByTheirSeries() = library { at ->
        listOf("e", "c", "a", "d", "b").forEach { at.rows.save(it, 1) }
        at.read()
        assertEquals(listOf("a", "b", "c", "d", "e").map { "node-$it" }, at.series().map { it.key })
    }

    @Test
    fun aSeriesListsItsWorksOldestFirstWithTheEdgeFromTheParent() = library { at ->
        at.rows.fixture()
        at.rows.save("p", 50)
        at.rows.save("q", 40, root = "p")
        at.read()
        val works = at.library.works("node-a1").first()
        assertEquals(listOf("a1", "a2", "a3"), works.map { it.item.id })
        assertEquals(listOf(null, "a1", "a1"), works.map { it.parentId })
        assertEquals(listOf(null, "tool_change", "tool_change"), works.map { it.derivationKind })
        assertEquals("{\"mode\":\"a2\"}", works[1].derivationMetadataJson)
        assertEquals(listOf("p", "q"), at.library.works("node-p").first().map { it.item.id })
        assertEquals(emptyList<PhoneSeriesWork>(), at.library.works("node-d1").first())
        assertEquals(PhoneViewingOrder.Entry("node-a1", "a2"), at.library.entryOf("a2"))
        assertNull("in the trash", at.library.entryOf("d1"))
    }

    @Test
    fun theTileNamesWordsAPhotoOrTheFirstInstruction() = library { at ->
        val ddl = "「空」\n背景を白で埋める。\n円を描く。"
        at.rows.save("source", 6, source = "雪の朝", input = "#12 雪の朝", ddl = ddl)
        at.rows.save("input", 5, input = "雪の夜", ddl = ddl)
        at.rows.save("ddl", 4, input = "", ddl = ddl)
        at.rows.save("blank", 3, source = " ", input = "#3", ddl = ddl)
        at.rows.save("photo", 2, input = "2026-12-24 の写真", ddl = ddl)
        at.rows.save("nothing", 1, input = "")
        at.photos += "photo"
        at.read()
        suspend fun titles() = at.series().associate { it.representative.id to it.title }
        val titles = titles()
        assertEquals(PhoneTileTitle("雪の朝", isWords = true), titles["source"])
        assertEquals(PhoneTileTitle("雪の夜", isWords = true), titles["input"])
        assertEquals(PhoneTileTitle("背景を白で埋める。", isWords = false), titles["ddl"])
        assertEquals(PhoneTileTitle("背景を白で埋める。", isWords = false), titles["blank"])
        assertEquals(PhoneTileTitle("写真から", isWords = false), titles["photo"])
        assertEquals("無題", titles["nothing"]?.text)
        assertEquals(listOf("photo"), at.series().filter { it.fromPhoto }.map { it.representative.id })
        at.works.value.forEach { assertEquals(titles[it.id], at.library.titleOf(it)) }
        at.ui.value = InkuUiState(uiLanguage = UiLanguage.En)
        assertEquals("From a photo", titles()["photo"]?.text)
        assertEquals("each work is asked once", at.asked.toSet().size, at.asked.size)
    }

    @Test
    fun theLibrarySaysNothingBeforeTheFirstReadAndRepeatsNoAnswer() = library { at ->
        at.rows.fixture()
        val seen = async { at.library.series(false).take(2).toList() }
        kotlinx.coroutines.delay(100)
        assertFalse(seen.isCompleted)
        at.read()
        at.library.series(false).first()
        kotlinx.coroutines.delay(200)
        // A star outside the series' newest works changes no tile; the next one does.
        at.rows.execute("UPDATE history_items SET starred = 1 WHERE id = 'a1'")
        at.read()
        kotlinx.coroutines.delay(200)
        assertFalse("the same answer is not said again", seen.isCompleted)
        at.rows.save("e1", 30)
        at.read()
        assertEquals(listOf(3, 4), seen.await().map { it.size })
    }

    @Test
    fun anEmptyLibraryIsSaid() = library { at -> assertTrue(at.series().isEmpty()) }

    @Test
    fun undoBringsBackOnlyTheWorksJustMoved() = library { at ->
        at.rows.fixture()
        at.library.trashSeries("node-a1")
        assertEquals(PhoneTrashNotice(listOf("a1", "a2", "a3")), at.library.trashNotice.value)
        at.library.trashSeries("node-a1")
        assertEquals("nothing moved, the notice stays", 3, at.library.trashNotice.value?.workIds?.size)
        at.library.undoTrash()
        assertNull(at.library.trashNotice.value)
        assertEquals(setOf("c2", "d1"), at.rows.summaries(trashed = true).map { it.id }.toSet())
        at.library.trashWork("b1")
        at.library.restoreAllTrashed()
        assertNull(at.library.trashNotice.value)
        assertTrue(at.rows.summaries(trashed = true).isEmpty())
    }

    @Test
    fun aTrashedWorkGivesWayToTheNewestLeftThenToTheNextSeriesThenToTheLibrary() = library { at ->
        at.rows.fixture()
        at.read()
        val order = { at.navigation.state.value.order }
        at.navigation.openWork(PhoneViewingOrder.Entry("node-a1", "a3"))
        at.library.trashWork("a2")
        assertEquals("another work of the series stays on view", "a3", order()?.currentId)
        at.library.trashWork("a3")
        assertEquals("a1", order()?.currentId)
        at.library.trashSeries("node-a1")
        assertEquals("b1", order()?.currentId)
        at.library.trashSeries("node-c1")
        at.library.trashWork("b1")
        assertEquals(PhoneNavigationState(), at.navigation.state.value)
    }

    @Test
    fun theTrashCountsWhatPutsBackAndEmpties() = library { at ->
        at.rows.fixture()
        at.rows.save("h1", 10, trashed = true, hidden = true)
        at.read()
        assertEquals(3, at.trashed.value.size)
        assertEquals(2, at.library.trashCount.first())
        assertEquals(listOf("d1", "c2"), at.library.trashedIds())
        at.library.restoreAllTrashed()
        at.read()
        assertEquals(0, at.library.trashCount.first())
        assertEquals(listOf("h1"), at.trashed.value.map { it.id })
    }
}
