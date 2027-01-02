package app.inku.mobile.data

import app.inku.mobile.pipeline.BUNDLED_PLUGIN_PACKAGE
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.PluginInstallation
import app.inku.mobile.pipeline.PluginPackageWords
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.nio.file.Files
import java.nio.file.LinkOption

/** A plugin package operation the author is told about by its [code] (Swift `HostError`). */
class PluginPackageException(val code: String, cause: Throwable? = null) : IllegalStateException(code, cause)

/**
 * One word of a package as the settings page lists it (Swift `PluginWord`).
 * [note] is the Japanese note, else the English; [englishNote] the reverse.
 * The picture is [previewFile] for an installed package and [previewPng] for
 * the bundled one.
 */
class PluginPackageWordInfo(
    val qualifiedName: String,
    val japanese: List<String>,
    val english: List<String>,
    val note: String,
    val englishNote: String,
    val exampleJapanese: String?,
    val exampleEnglish: String?,
    val kind: String,
    val aspect: String?,
    val counter: String?,
    val visibleNames: List<String>,
    val previewFile: File?,
    val previewPng: ByteArray?,
) {
    companion object {
        /** Null for a word without a qualified name or without names in both languages, as Swift leaves it out. */
        fun of(word: JSONObject, previewFile: File?, previewPng: ByteArray?): PluginPackageWordInfo? {
            val id = word.opt("qualified_name") as? String ?: return null
            val names = word.optJSONObject("names")
            val ja = names?.optJSONArray("ja").jsonStrings()
            val en = names?.optJSONArray("en").jsonStrings()
            if (ja.isEmpty() || en.isEmpty()) return null
            val noteJa = word.opt("note_ja") as? String ?: ""
            val noteEn = word.opt("note_en") as? String ?: ""
            return PluginPackageWordInfo(id, ja, en, noteJa.ifEmpty { noteEn }, noteEn.ifEmpty { noteJa },
                word.opt("example_ja") as? String, word.opt("example_en") as? String, word.opt("kind") as? String ?: "",
                word.opt("aspect") as? String, word.opt("counter") as? String,
                word.optJSONArray("visible_qualified_names").jsonStrings(), previewFile, previewPng)
        }
    }
}

/**
 * One row of the plugin page (Swift `PluginPackageInfo`): the bundled package
 * or an installed one. [versions] empty means none of its words is drawn.
 * [rejectedProblems] is not empty for a package that cannot be read.
 */
data class PluginPackageInfo(
    val id: String,
    val versions: List<String>,
    val sourceFiles: List<String>,
    val words: List<PluginPackageWordInfo>,
    val drawnNames: Set<String>,
    val installed: Boolean,
    val rejectedProblems: List<JSONObject> = emptyList(),
    /** The package's switch: `bundled:<id>:enabled` or `package:<id>:enabled`. */
    val enabled: Boolean = true,
)

/**
 * One directory under `plugin-packages/`. [document] is the stored package
 * as core read it, or null when it cannot be used; [problems] says why.
 * Swift `InstalledPluginPackage`.
 */
class InstalledPluginPackage(
    val id: String,
    val document: JSONObject?,
    val problems: List<JSONObject>,
    val directory: File,
) {
    val rejected: Boolean get() = document == null
    val words: List<JSONObject> get() = document?.optJSONArray("words").jsonObjects()
    val version: String? get() = document?.optString("version")?.takeIf { document.opt("version") is String }

    /** The author's picture first, then the one stored with the package (Swift `pluginWords`). */
    fun previewFile(word: JSONObject): File? {
        val key = word.optString("preview_key").takeIf { word.opt("preview_key") is String } ?: return null
        val custom = File(directory, "custom/$key@2x.png")
        if (custom.isFile) return custom
        return File(directory, "previews/$key@2x.png").takeIf { it.isFile }
    }

    /** What a work receives from this package: each word's definition and both notes. */
    fun contextWords(): PluginPackageWords = PluginPackageWords(id, words.map { word ->
        PluginPackageWords.Word(word.getJSONObject("definition").toString(), word.optString("note_ja"), word.optString("note_en"))
    })
}

/**
 * The author's plugin packages, kept at `filesDir/plugin-packages/<id>/` as
 * Swift keeps them beside its database: `package.json`, `previews/` and
 * `custom/`. Only core parses a package. Swift `PluginPackageRepository`.
 */
class PluginPackageRepository(val directory: File) {
    @Volatile private var cached: List<InstalledPluginPackage>? = null
    private val lock = Any()

    fun installed(): List<InstalledPluginPackage> = cached ?: synchronized(lock) {
        cached ?: load().also { cached = it }
    }

    /** Every package directory, readable or not; one that cannot be read keeps its problems. */
    fun load(): List<InstalledPluginPackage> {
        val entries = directory.listFiles() ?: return emptyList()
        return entries.sortedBy { it.name }.mapNotNull { dir ->
            val id = dir.name
            if (id.startsWith(".") || !safeId(id)) return@mapNotNull null
            if (Files.isSymbolicLink(dir.toPath()) || !Files.isDirectory(dir.toPath(), LinkOption.NOFOLLOW_LINKS)) return@mapNotNull null
            val document = File(dir, "package.json")
            if (!document.exists()) return@mapNotNull null
            try {
                val result = call(JSONObject().put("action", "read_stored").put("document", document.readText(Charsets.UTF_8)))
                if (result.optString("outcome") != "ok") {
                    val problems = result.optJSONArray("problems").jsonObjects()
                    return@mapNotNull InstalledPluginPackage(id, null, problems.ifEmpty { listOf(problem("invalid_json", "")) }, dir)
                }
                val pkg = result.getJSONObject("package")
                val problems = pkg.optJSONArray("problems").jsonObjects().toMutableList()
                pkg.optJSONArray("words").jsonObjects().forEach { problems += it.optJSONArray("problems").jsonObjects() }
                if (id.split(".") != listOf(pkg.optString("namespace"), pkg.optString("name"))) problems += problem("id_differs_from_directory", "")
                InstalledPluginPackage(id, pkg.takeIf { problems.isEmpty() }, problems, dir)
            } catch (error: Exception) {
                InstalledPluginPackage(id, null, listOf(problem("invalid_json", error.message ?: "")), dir)
            }
        }
    }

    companion object {
        fun call(input: JSONObject): JSONObject {
            val answer = JSONObject(NativePipelineBridge.pluginPackage(input.toString().encodeToByteArray()).decodeToString())
            if (answer.has("error")) throw PluginPackageException(answer.optString("error").ifEmpty { "invalid_plugin_package_input" })
            return answer
        }

        fun safeId(id: String): Boolean =
            id.isNotEmpty() && id != "." && id != ".." && '/' !in id && '\\' !in id && '\u0000' !in id

        internal fun problem(code: String, detail: String): JSONObject =
            JSONObject().put("path", "").put("code", code).put("detail", detail)

    }
}

/**
 * What new works are drawn with: readable packages only, and the switched-off
 * ids among the bundled package and the installed ones. With no package
 * installed this is exactly what was sent before packages existed.
 */
internal fun pluginInstallation(
    installed: List<InstalledPluginPackage>,
    bundledEnabled: Boolean,
    packageEnabled: (String) -> Boolean,
): PluginInstallation = PluginInstallation(
    packages = installed.filterNot { it.rejected }.map { it.contextWords() },
    disabled = buildSet {
        if (!bundledEnabled) add(BUNDLED_PLUGIN_PACKAGE)
        installed.forEach { if (!packageEnabled(it.id)) add(it.id) }
    },
)

private fun JSONArray?.jsonStrings(): List<String> =
    if (this == null) emptyList() else (0 until length()).mapNotNull { opt(it) as? String }

private fun JSONArray?.jsonObjects(): List<JSONObject> =
    if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }
