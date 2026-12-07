package app.inku.mobile.data

import app.inku.mobile.data.db.productFile
import app.inku.mobile.pipeline.BUNDLED_PLUGIN_PACKAGE
import app.inku.mobile.pipeline.ImportedPluginDefinition
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.PluginInstallation
import app.inku.mobile.pipeline.SharedPipelineConfigBuilder
import org.json.JSONArray
import org.json.JSONObject
import app.inku.mobile.pipeline.PluginExamples
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.fail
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

    // --- 2d-2: check, install, replace, delete -------------------------------------------

    private val skyZip get() = productFile("docs/plugins/sky-nihonga.zip").readBytes()

    /** InkuRepository.checkPluginPackage without Room: the examples see every installed package on. */
    private fun check(repository: PluginPackageRepository, data: ByteArray, archive: Boolean, bundled: List<String> = emptyList()) = runBlocking {
        val examples = PluginExamples.pipeline(pluginInstallation(repository.installed(), true) { true })
        repository.check(data, archive, bundled) { started -> PluginExamples.draw(started, examples) }
    }

    private fun failsWith(code: String, block: () -> Unit) {
        try { block(); fail("expected $code") } catch (error: PluginPackageException) { assertEquals(code, error.code) }
    }

    @Test
    fun aZippedPackageIsCheckedInstalledReplacedAndDeleted() {
        val repository = repository()
        val checked = check(repository, skyZip, archive = true)
        assertTrue(checked.problems.toString() + checked.words.map { it.optJSONArray("problems") }, checked.ok)
        assertEquals("Sky.nihonga", checked.id)
        assertFalse(checked.exists)
        assertEquals(4, checked.words.size)
        assertEquals(4, checked.previewKeys.size)
        assertTrue(checked.previewKeys.all { Regex("^[0-9a-f]{16}$").matches(it) })
        assertTrue(checked.preview(0)!!.isNotEmpty())

        repository.install(checked, replace = false)
        val target = File(repository.directory, "Sky.nihonga")
        assertEquals(checked.text, File(target, "package.json").readText())
        checked.previewKeys.forEach { key ->
            assertTrue(key, File(target, "previews/$key.png").isFile)
            assertTrue(key, File(target, "previews/$key@2x.png").isFile)
        }
        assertEquals(listOf("Sky.nihonga"), repository.installed().map { it.id })
        assertTrue(!repository.installed().single().rejected)
        assertEquals(emptyList<String>(), repository.directory.list()!!.filter { it.startsWith(".") })

        // The same package again: it exists, and adding it without replacing is refused.
        val again = check(repository, skyZip, archive = true)
        assertTrue(again.exists)
        failsWith("plugin_package_exists") { repository.install(again, replace = false) }

        // A replace keeps the author's pictures whose key the new package still uses.
        val kept = again.previewKeys.first()
        File(target, "custom").mkdirs()
        File(target, "custom/$kept@2x.png").writeBytes(byteArrayOf(7))
        File(target, "custom/$kept.png").writeBytes(byteArrayOf(8))
        File(target, "custom/0123456789abcdef@2x.png").writeBytes(byteArrayOf(9))
        File(target, "custom/not-a-key@2x.png").writeBytes(byteArrayOf(9))
        repository.install(again, replace = true)
        assertEquals(setOf("$kept@2x.png", "$kept.png"), File(target, "custom").list()!!.toSet())
        assertEquals(7, File(target, "custom/$kept@2x.png").readBytes().single().toInt())
        val word = repository.installed().single().words.first { it.getString("preview_key") == kept }
        assertEquals("custom", repository.installed().single().previewFile(word)!!.parentFile!!.name)
        assertEquals(emptyList<String>(), repository.directory.list()!!.filter { it.startsWith(".") })

        repository.delete("Sky.nihonga")
        assertFalse(target.exists())
        assertEquals(emptyList<InstalledPluginPackage>(), repository.installed())
        failsWith("plugin_package_not_found") { repository.delete("Sky.nihonga") }
        failsWith("invalid_package_id") { repository.delete("../Sky.nihonga") }
    }

    @Test
    fun aRefusedCheckWritesNothingAndLeavesTheInstalledOne() {
        val repository = repository()
        val dir = place(repository, "Sky.nihonga", skyDocument)
        // The package's pictures are files of its zip: as a document it does not pass.
        val asDocument = check(repository, skyDocument.toByteArray(), archive = false)
        assertFalse(asDocument.ok)
        assertTrue(asDocument.exists)
        assertTrue(asDocument.words.flatMap { w -> (0 until w.getJSONArray("problems").length()).map { w.getJSONArray("problems").getJSONObject(it).getString("code") } }
            .contains("preview_needs_zip"))
        failsWith("plugin_package_invalid") { repository.install(asDocument, replace = true) }
        assertEquals(skyDocument, File(dir, "package.json").readText())

        val notText = check(repository, byteArrayOf(0xff.toByte(), 0xfe.toByte(), 0x00), archive = false)
        assertFalse(notText.ok)
        assertEquals(listOf("not_utf8"), codes(notText.problems))

        val malformed = check(repository, "{}".toByteArray(), archive = false)
        assertFalse(malformed.ok)
        assertTrue(codes(malformed.problems).contains("no_words"))

        val badZip = check(repository, byteArrayOf(1, 2, 3), archive = true)
        assertFalse(badZip.ok)
        assertTrue(badZip.problems.isNotEmpty())
        assertEquals(listOf("Sky.nihonga"), repository.load().map { it.id })
    }

    @Test
    fun takenNamesAreTheBundledAndInstalledVisibleNames() {
        val repository = repository()
        place(repository, "Sky.nihonga", skyDocument)
        val installed = repository.load()
        val skyNames = installed.single().words.flatMap { w -> w.getJSONArray("visible_qualified_names").let { a -> (0 until a.length()).map(a::getString) } }
        assertTrue(skyNames.isNotEmpty())
        val taken = PluginPackageRepository.takenNames(listOf("Nature.YoungLeaves", skyNames.first()), installed)
        assertEquals("plugin document", taken.getString("Nature.YoungLeaves"))
        skyNames.forEach { assertEquals("Sky.nihonga", taken.getString(it)) }
        assertEquals(1 + skyNames.toSet().size, taken.length())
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
