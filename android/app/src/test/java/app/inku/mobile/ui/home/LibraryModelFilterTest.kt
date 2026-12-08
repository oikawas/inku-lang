package app.inku.mobile.ui.home

import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.HistorySortOrder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class LibraryModelFilterTest {

    private fun work(
        id: String,
        stage1: String? = null,
        stage2: String? = null,
        starred: Boolean = false,
        input: String = "work $id",
    ) = HistoryListItem(
        id = id, createdAt = 100L, updatedAt = 100L, originalInput = input,
        normalizedDdl = null, stage1Model = stage1, stage2Model = stage2,
        renderHash = null, renderHashShort = "", colorCatalogId = null, canvasAspect = null,
        starred = starred, trashed = false, thumbnailPath = null, thumbnailWidth = null, thumbnailHeight = null,
    )

    private fun only(vararg models: String) = LibraryModelFilter(models.first(), models.toList(), false)

    private val unrecorded = LibraryModelFilter("No model record", emptyList(), true)

    private fun filtered(works: List<HistoryListItem>, filter: LibraryModelFilter?, starredOnly: Boolean = false, query: String = "") =
        filterAndSortLibraryItems(works, query, starredOnly, HistorySortOrder.NewestFirst, modelFilter = filter).map { it.id }

    @Test
    fun aWorkIsListedWhenEitherStepUsedTheModel() {
        val works = listOf(
            work("s1", stage1 = "openai/gpt-a", stage2 = "google/gem-b"),
            work("s2", stage1 = "google/gem-b", stage2 = "openai/gpt-a"),
            work("none", stage1 = "google/gem-b", stage2 = "google/gem-b"),
        )
        assertEquals(listOf("s1", "s2"), filtered(works, only("openai/gpt-a")))
    }

    @Test
    fun surroundingBlankSpaceIsIgnoredOnTheWork() {
        val works = listOf(work("a", stage1 = "  openai/gpt-a\t"), work("b", stage2 = "\nopenai/gpt-a "), work("c", stage1 = "openai/gpt-a2"))
        assertEquals(listOf("a", "b"), filtered(works, only("openai/gpt-a")))
    }

    @Test
    fun noRecordListsWorksWithNeitherStepRecorded() {
        val works = listOf(work("both-null"), work("blank", stage1 = "  ", stage2 = ""), work("one", stage2 = "m"))
        assertEquals(listOf("both-null", "blank"), filtered(works, unrecorded))
        // Values and no record together pass a work that meets either, as the Server does.
        assertEquals(listOf("both-null", "blank", "one"), filtered(works, LibraryModelFilter("x", listOf("m"), true)))
    }

    @Test
    fun noFilterOrAnEmptyOnePassesEveryWork() {
        val works = listOf(work("a", stage1 = "m"), work("b"))
        assertEquals(listOf("a", "b"), filtered(works, null))
        assertEquals(listOf("a", "b"), filtered(works, LibraryModelFilter("", emptyList(), false)))
        assertNull(LibraryModelFilter("", emptyList(), false).key)
    }

    @Test
    fun theModelFilterMeetsTheStarAndSearchFiltersTogether() {
        val works = listOf(
            work("a", stage1 = "m", starred = true, input = "alpha"),
            work("b", stage1 = "m", starred = false, input = "alpha"),
            work("c", stage1 = "n", starred = true, input = "alpha"),
            work("d", stage1 = "m", starred = true, input = "beta"),
        )
        assertEquals(listOf("a", "d"), filtered(works, only("m"), starredOnly = true))
        assertEquals(listOf("a", "b"), filtered(works, only("m"), query = "alpha"))
        assertEquals(listOf("a"), filtered(works, only("m"), starredOnly = true, query = "alpha"))
    }

    @Test
    fun valuesOfOneDisplayNameAreOneChoiceAndTheNameIsAskedOncePerValue() {
        val works = listOf(
            work("1", stage1 = "openai/gpt-a", stage2 = "openai/gpt-a"),
            work("2", stage1 = "gpt-a"),
            work("3", stage2 = " gpt-a "),
            work("4", stage1 = "google/gem-b"),
        )
        val asked = mutableListOf<String>()
        val names = mapOf("openai/gpt-a" to "OpenAI / GPT A", "gpt-a" to "OpenAI / GPT A", "google/gem-b" to "Google / Gem B")
        val choices = libraryModelFilterChoices(works, { asked += it; names.getValue(it) }, "No model record")
        assertEquals(listOf("OpenAI / GPT A", "Google / Gem B"), choices.map { it.filter.label })
        assertEquals(listOf(3, 1), choices.map { it.count })
        assertEquals(setOf("openai/gpt-a", "gpt-a"), choices[0].filter.models.toSet())
        assertEquals(listOf("gpt-a", "google/gem-b", "openai/gpt-a").sorted(), asked.sorted())
    }

    @Test
    fun aWorkWithTwoValuesCountsUnderEachAndTwiceWhenTheyShareADisplayName() {
        val works = listOf(work("1", stage1 = "a", stage2 = "b"), work("2", stage1 = "a", stage2 = "a"))
        val separate = libraryModelFilterChoices(works, { it }, "none")
        assertEquals(listOf("a" to 2, "b" to 1), separate.map { it.filter.label to it.count })
        val merged = libraryModelFilterChoices(works, { "Same" }, "none")
        // Web `modelFilterChoices`: the choice adds its values' counts, so work 1 adds twice.
        assertEquals(listOf("Same" to 3), merged.map { it.filter.label to it.count })
    }

    @Test
    fun choicesRunMostWorksFirstThenByNameWithNoRecordLast() {
        val works = listOf(
            work("1", stage1 = "z"), work("2", stage1 = "z"),
            work("3", stage1 = "b"), work("4", stage1 = "a"),
            work("5"), work("6", stage1 = " "),
        )
        val choices = libraryModelFilterChoices(works, { it.uppercase() }, "No model record")
        assertEquals(listOf("Z" to 2, "A" to 1, "B" to 1, "No model record" to 2), choices.map { it.filter.label to it.count })
        assertEquals(true, choices.last().filter.unrecorded)
        assertEquals(emptyList<String>(), choices.last().filter.models)
    }

    @Test
    fun noRecordIsLeftOutWhenEveryWorkRecordedAModelAndAnEmptyNameFallsBackToTheValue() {
        val choices = libraryModelFilterChoices(listOf(work("1", stage1 = "m")), { "" }, "No model record")
        assertEquals(listOf("m" to 1), choices.map { it.filter.label to it.count })
    }

    @Test
    fun aChosenFilterWhoseWorksAreGoneStaysWithZero() {
        val gone = LibraryModelFilter("Old", listOf("old/model"), false)
        val choices = libraryModelFilterChoices(listOf(work("1", stage1 = "m")), { it }, "No model record", gone)
        assertEquals(listOf("m" to 1, "Old" to 0), choices.map { it.filter.label to it.count })
        // A chosen filter still present is not repeated, whatever the order of its values.
        val present = libraryModelFilterChoices(
            listOf(work("1", stage1 = "x"), work("2", stage1 = "y")),
            { "Same" },
            "none",
            LibraryModelFilter("Same", listOf("y", "x"), false),
        )
        assertEquals(listOf("Same" to 2), present.map { it.filter.label to it.count })
        // A chosen "no record" stays too once no work lacks a model.
        val noRecord = libraryModelFilterChoices(listOf(work("1", stage1 = "m")), { it }, "No model record", unrecorded)
        assertEquals(listOf("m" to 1, "No model record" to 0), noRecord.map { it.filter.label to it.count })
    }
}
