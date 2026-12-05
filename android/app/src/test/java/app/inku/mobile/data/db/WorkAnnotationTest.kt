package app.inku.mobile.data.db

import app.inku.mobile.ui.HistorySortOrder
import app.inku.mobile.ui.home.filterAndSortLibraryItems
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class WorkAnnotationTest {

    @Test
    fun normalizeAnnotationNoteTrimsAndCapsAt240Chars() {
        assertNull(normalizeAnnotationNote(null))
        assertNull(normalizeAnnotationNote("   \n\t  "))
        assertEquals("余白を広げる", normalizeAnnotationNote("  余白を広げる  "))
        val long = "あ".repeat(300)
        assertEquals(WORK_ANNOTATION_MAX_LENGTH, normalizeAnnotationNote(long)?.length)
    }

    @Test
    fun libraryFilterSupportsRevisionOnlyAndSearchesAnnotationNote() {
        val base = HistoryListItem(
            id = "w1", createdAt = 100L, updatedAt = 100L, originalInput = "静かな朝",
            normalizedDdl = null, stage1Model = null, stage2Model = null,
            renderHash = null, renderHashShort = "", colorCatalogId = null, canvasAspect = null,
            starred = false, trashed = false, thumbnailPath = null, thumbnailWidth = null, thumbnailHeight = null,
            annotationNote = "青を強くしたい", forRevision = true,
        )
        val other = base.copy(id = "w2", createdAt = 200L, annotationNote = null, forRevision = false)
        val all = listOf(other, base)

        val revisionOnly = filterAndSortLibraryItems(all, "", false, HistorySortOrder.NewestFirst, revisionOnly = true)
        assertEquals(listOf("w1"), revisionOnly.map { it.id })

        val noteSearch = filterAndSortLibraryItems(all, "青を強く", false, HistorySortOrder.NewestFirst)
        assertEquals(listOf("w1"), noteSearch.map { it.id })
    }

    @Test
    fun schemaVersionIsNineteen() {
        assertEquals(19, InkuDatabase.SCHEMA_VERSION)
    }
}
