package app.inku.mobile.ui.settings

import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.HistoryGroupMode
import app.inku.mobile.ui.home.groupLibraryItems
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ManagementPanelsTest {
    @Test
    fun inspectsJsonAndZipPlugins() {
        val json = """{"id":"custom-brush","name":"Custom Brush","version":"1.2.0","words":["霞","墨流し"]}"""
        val res = inspectUserPluginBytes(json.toByteArray(Charsets.UTF_8), "custom-brush.json", now = 1000L)
        assertNotNull(res.record)
        assertEquals("custom-brush", res.record!!.id)
        assertEquals(listOf("霞", "墨流し"), res.record!!.words)

        val baos = ByteArrayOutputStream()
        ZipOutputStream(baos).use { zos ->
            zos.putNextEntry(ZipEntry("plugin.json"))
            zos.write(json.toByteArray(Charsets.UTF_8))
            zos.closeEntry()
        }
        val zipRes = inspectUserPluginBytes(baos.toByteArray(), "custom.zip", now = 2000L)
        assertNotNull(zipRes.record)
        assertEquals("custom-brush", zipRes.record!!.id)
        assertEquals(2, zipRes.record!!.words.size)
    }

    @Test
    fun validatesSqliteMagicHeader() {
        assertTrue(isValidSqliteHeader("SQLite format 3\u0000rest".toByteArray(Charsets.US_ASCII)))
        assertFalse(isValidSqliteHeader("not a sqlite file".toByteArray(Charsets.UTF_8)))
    }

    @Test
    fun providerMetaRoundTrips() {
        val input = mapOf(
            "openai" to ProviderExtendedMeta(rateLimitRpm = 30, serviceNote = "Tier 2", defaultMaxOutputTokens = 4096),
        )
        val parsed = parseProviderMetaMap(serializeProviderMetaMap(input))
        assertEquals(input, parsed)
    }

    @Test
    fun extractsUnreadWordsExcludingBuiltInAndPluginWords() {
        val items = listOf(
            sampleItem("1", "円 未知語X 未知語X 鉛筆"),
            sampleItem("2", "未知語Y と 霞"),
        )
        val plugins = listOf(
            UserPluginRecord("p1", "P1", "1.0", enabled = true, words = listOf("霞"), sourceFileName = "p1.json", importedAt = 1L),
        )
        val unread = extractUnreadWords(items, plugins).toMap()
        assertFalse(unread.containsKey("鉛筆"))
        assertFalse(unread.containsKey("霞"))
        assertEquals(2, unread["未知語X"])
        assertEquals(1, unread["未知語Y"])
    }

    @Test
    fun groupsLibraryItemsByDescriptionAndByLineage() {
        val items = listOf(
            sampleItem("h1", "春の海"),
            sampleItem("h2", "春の海"),
            sampleItem("h3", "秋の月"),
        )
        val byDesc = groupLibraryItems(items, HistoryGroupMode.ByDescription, emptyMap())
        assertEquals(2, byDesc.size)
        assertEquals("春の海", byDesc[0].title)
        assertEquals(2, byDesc[0].items.size)

        val byLineage = groupLibraryItems(items, HistoryGroupMode.ByLineage, mapOf("h1" to "rootA", "h2" to "rootA", "h3" to "rootB"))
        assertEquals(2, byLineage.size)
        assertEquals(2, byLineage[0].items.size)
    }

    private fun sampleItem(id: String, input: String) = HistoryListItem(
        id = id,
        createdAt = 1L,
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
