package app.inku.mobile.data

import app.inku.mobile.data.db.productFile
import app.inku.mobile.pipeline.BUNDLED_PLUGIN_PACKAGE
import app.inku.mobile.pipeline.ImportedPluginDefinition
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.PluginInstallation
import app.inku.mobile.pipeline.SharedPipelineConfigBuilder
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** Plan 2d-1: the installed packages' directory and what a work receives from it. */
class PluginPackageRepositoryTest {
    @get:Rule val temp = TemporaryFolder()

    private val skyDocument get() = productFile("docs/plugins/sky-nihonga/package.json").readText()
    private val builder = SharedPipelineConfigBuilder(NativePipelineBridge)

    private fun repository(): PluginPackageRepository = PluginPackageRepository(File(temp.root, "plugin-packages"))

    private fun place(repository: PluginPackageRepository, id: String, document: String): File =
        File(repository.directory, id).apply { mkdirs(); File(this, "package.json").writeText(document) }

    private fun codes(problems: List<JSONObject>) = problems.map { it.getString("code") }

    @Test
    fun aMissingDirectoryIsNoPackage() {
        assertEquals(emptyList<InstalledPluginPackage>(), repository().load())
    }

    @Test
    fun readableAndUnreadablePackagesAreBothListedWithTheirProblems() {
        val repository = repository()
        place(repository, "Sky.nihonga", skyDocument)
        place(repository, "Broken.one", "{\n invalid")
        place(repository, "Other.name", skyDocument)
        place(repository, ".staging-x", skyDocument)
        File(repository.directory, "Empty.dir").mkdirs()
        File(repository.directory, "Loose.file").apply { parentFile!!.mkdirs(); writeText("x") }

        val listed = repository.load()
        assertEquals(listOf("Broken.one", "Other.name", "Sky.nihonga"), listed.map { it.id })
        val sky = listed.single { it.id == "Sky.nihonga" }
        assertTrue(!sky.rejected)
        assertEquals(4, sky.words.size)
        assertEquals("1.1.0", sky.version)
        val broken = listed.single { it.id == "Broken.one" }
        assertTrue(broken.rejected)
        assertTrue(broken.problems.isNotEmpty())
        val other = listed.single { it.id == "Other.name" }
        assertTrue(other.rejected)
        assertEquals(listOf("id_differs_from_directory"), codes(other.problems))
    }

    @Test
    fun theListIsKeptUntilItIsDropped() {
        val repository = repository()
        assertEquals(0, repository.installed().size)
        place(repository, "Sky.nihonga", skyDocument)
        assertEquals(0, repository.installed().size)
        repository.invalidate()
        assertEquals(1, repository.installed().size)
    }

    @Test
    fun theCustomPictureWinsOverTheStoredOne() {
        val repository = repository()
        val dir = place(repository, "Sky.nihonga", skyDocument)
        val word = repository.load().single().words.first()
        val key = word.getString("preview_key")
        assertNull(repository.load().single().previewFile(word))
        File(dir, "previews").mkdirs(); File(dir, "previews/$key@2x.png").writeBytes(byteArrayOf(1))
        assertEquals("previews", repository.load().single().previewFile(word)!!.parentFile!!.name)
        File(dir, "custom").mkdirs(); File(dir, "custom/$key@2x.png").writeBytes(byteArrayOf(2))
        assertEquals("custom", repository.load().single().previewFile(word)!!.parentFile!!.name)
    }

    /** With no package installed, core receives what it received before packages could be installed. */
    @Test
    fun noPackageSendsTheSameContextAsBefore() {
        val repository = repository()
        for (bundled in listOf(true, false)) {
            val installation = pluginInstallation(repository.installed(), bundled) { false }
            assertEquals(PluginInstallation.bundled(bundled), installation)
            val request = builder.workPluginContextRequest("new", "ja", installation)
            val before = JSONObject().put("action", "work_plugin_context").put("work_kind", "new")
                .put("language", "ja").put("packages", JSONArray())
                .put("disabled_packages", if (bundled) JSONArray() else JSONArray().put(BUNDLED_PLUGIN_PACKAGE))
                .put("imported", JSONArray())
                .put("manifest", JSONObject().put("kind", "description").put("language", "ja")
                    .put("catalog", JSONObject().put("id", "default").put("mode", "fixed"))
                    .put("render_seed", "1").put("composition_read", true).put("route", "stages").put("reads_images", false))
            assertEquals(tree(before), tree(request))
        }
    }

    @Test
    fun theSwitchReachesDisabledPackagesAndTheDefinitions() {
        val repository = repository()
        place(repository, "Sky.nihonga", skyDocument)
        place(repository, "Broken.one", "{\n invalid")
        val installed = repository.installed()

        val on = pluginInstallation(installed, true) { true }
        assertEquals(listOf("Sky.nihonga"), on.packages.map { it.id })
        assertEquals(emptySet<String>(), on.disabled)
        val onRequest = builder.workPluginContextRequest("new", "en", on)
        val sent = onRequest.getJSONArray("packages").getJSONObject(0)
        assertEquals("Sky.nihonga", sent.getString("id"))
        assertEquals(4, sent.getJSONArray("words").length())
        val firstWord = installed.single { it.id == "Sky.nihonga" }.words.first()
        assertEquals(firstWord.getString("note_en").ifEmpty { firstWord.getString("note_ja") },
            sent.getJSONArray("words").getJSONObject(0).getString("summary"))
        val onNames = names(builder.workPluginContext("new", "en", on))
        assertTrue(onNames.toString(), onNames.any { it.startsWith("Sky.") })

        val off = pluginInstallation(installed, false) { it != "Sky.nihonga" }
        assertEquals(setOf(BUNDLED_PLUGIN_PACKAGE, "Sky.nihonga"), off.disabled)
        assertEquals(listOf(BUNDLED_PLUGIN_PACKAGE, "Sky.nihonga"),
            builder.workPluginContextRequest("new", "en", off).getJSONArray("disabled_packages").let { a -> (0 until a.length()).map(a::getString) })
        val offNames = names(builder.workPluginContext("new", "en", off))
        assertTrue(offNames.toString(), offNames.none { it.startsWith("Sky.") || it.startsWith("Nature.") })
    }

    /** plugin_work.rs:447-454: an imported definition of an installed word may differ from it. */
    @Test
    fun anImportedDefinitionCanDifferFromTheInstalledOne() {
        val repository = repository()
        place(repository, "Sky.nihonga", skyDocument)
        val installed = repository.installed()
        val definition = JSONObject(installed.single().words.first().getJSONObject("definition").toString()).put("version", "9.0.0")
        val imported = listOf(ImportedPluginDefinition(definition.toString(), ""))

        val withPackage = builder.workPluginContext("new", "en", pluginInstallation(installed, true) { true }, imported)
        assertEquals(listOf("imported_plugin_differs_from_installed"), reasons(withPackage))
        val without = builder.workPluginContext("new", "en", PluginInstallation.DEFAULT, imported)
        assertEquals(listOf("imported_plugin_not_installed"), reasons(without))
    }

    private fun names(context: JSONObject): List<String> {
        val locks = context.getJSONArray("locks")
        return (0 until locks.length()).map { locks.getJSONObject(it).getString("qualified_name") }
    }

    private fun reasons(context: JSONObject): List<String> {
        val diagnostics = context.getJSONArray("diagnostics")
        return (0 until diagnostics.length()).map { diagnostics.getJSONObject(it) }
            .filter { it.optString("source_id") == "imported" }.map { it.getString("reason") }
    }

    private fun tree(value: Any?): Any? = when (value) {
        is JSONObject -> value.keys().asSequence().associateWith { tree(value.get(it)) }.toSortedMap()
        is JSONArray -> (0 until value.length()).map { tree(value.get(it)) }
        else -> value
    }
}
