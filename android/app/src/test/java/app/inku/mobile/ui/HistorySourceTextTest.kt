package app.inku.mobile.ui

import app.inku.mobile.data.db.HistoryItemEntity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class HistorySourceTextTest {

    @Test
    fun sourceTextIsTheParentProseAndOriginalInputIsOnlyItsNullFallback() {
        assertEquals(
            "parent prose",
            sourceTextOf(historyItem(originalInput = "#7 stored prose", sourceText = " parent prose ")),
        )
        assertEquals(
            "#7 stored prose",
            sourceTextOf(historyItem(originalInput = " #7 stored prose ", sourceText = null)),
        )
    }

    @Test
    fun sourceAndComparisonUseCoreWhitespaceWithoutChangingSavedText() {
        val saved = historyItem(originalInput = "#7 old", sourceText = "\ufeff\u0085雪\u3000\ufeff")
        assertEquals("雪", sourceTextOf(saved))
        assertEquals("\ufeff\u0085雪\u3000\ufeff", saved.sourceText)
        assertFalse(descriptionChanged("\u00a0雪\ufeff", saved))
        assertTrue(descriptionChanged("\u200b雪", saved))
        assertEquals("\u001c雪\u001c", trimDescription("\ufeff\u001c雪\u001c\u0085"))
        assertEquals("\u200b\u180e\u2060", trimDescription("\ufeff\u200b\u180e\u2060\ufeff"))
        val fallback = historyItem(originalInput = "\ufeff 雪 \ufeff", sourceText = null)
        assertEquals("雪", sourceTextOf(fallback))
        assertFalse(descriptionChanged("\u0085雪\u2029", fallback))
        assertTrue(descriptionChanged("雪\u001c", fallback))
    }

    private fun historyItem(originalInput: String, sourceText: String?): HistoryItemEntity = HistoryItemEntity(
        id = "history-id",
        createdAt = 0L,
        updatedAt = 0L,
        originalInput = originalInput,
        normalizedDdl = "",
        scoreJson = "{}",
        displaySvg = "",
        stage1Model = null,
        stage2Model = null,
        renderMetadataJson = "{}",
        renderHash = "",
        renderHashShort = "",
        colorCatalogId = "",
        canvasAspect = "",
        starred = false,
        trashed = false,
        elapsedMs = null,
        tokenMetadataJson = null,
        sourceText = sourceText,
    )
}
