package app.inku.mobile.ui.settings

import app.inku.mobile.data.db.HistoryListItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ManagementPanelsTest {
    @Test
    fun validatesSqliteMagicHeader() {
        assertTrue(isValidSqliteHeader("SQLite format 3\u0000rest".toByteArray(Charsets.US_ASCII)))
        assertFalse(isValidSqliteHeader("not a sqlite file".toByteArray(Charsets.UTF_8)))
    }

    @Test
    fun extractsUnreadWordsExcludingBuiltInSaijikiWords() {
        val items = listOf(
            sampleItem("1", "円 未知語X 未知語X 鉛筆"),
            sampleItem("2", "未知語Y と"),
        )
        val unread = extractUnreadWords(items).toMap()
        assertFalse(unread.containsKey("鉛筆"))
        assertEquals(2, unread["未知語X"])
        assertEquals(1, unread["未知語Y"])
    }

    private fun sampleItem(id: String, input: String, createdAt: Long = 1L) = HistoryListItem(
        id = id,
        createdAt = createdAt,
        updatedAt = 1L,
        originalInput = input,
        normalizedDdl = null,
        stage1Model = null,
        stage2Model = null,
        renderHash = null,
        renderHashShort = id,
        colorCatalogId = null,
        canvasAspect = null,
        starred = false,
        trashed = false,
        thumbnailPath = null,
        thumbnailWidth = null,
        thumbnailHeight = null,
        forRevision = false,
    )
}
