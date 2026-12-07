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
import java.util.Base64
import java.util.UUID

/** A plugin package operation the author is told about by its [code] (Swift `HostError`). */
class PluginPackageException(val code: String, cause: Throwable? = null) : IllegalStateException(code, cause)

/**
 * Core's report on a chosen package (Swift `PluginPackageCheck`): [report]
 * is `check_finish.report` with `exists` added; [text] and [pictures] are
 * what an install writes.
 */
class PluginPackageCheck(
    val report: JSONObject,
    val text: String,
    val pictures: JSONObject,
    val previewKeys: List<String> = emptyList(),
) {
    val id: String? get() = report.opt("id") as? String
    val ok: Boolean get() = report.opt("ok") == true
    /** A package with this id is installed already; adding it replaces that one. */
    val exists: Boolean get() = report.opt("exists") == true
    val problems: List<JSONObject> get() = report.optJSONArray("problems").jsonObjects()
    val words: List<JSONObject> get() = report.optJSONArray("words").jsonObjects()

    /** The picture of word [index] (`png_2x`), drawn from its example or read from the package. */
    fun preview(index: Int): ByteArray? {
        val key = previewKeys.getOrNull(index) ?: return null
        val value = pictures.optJSONObject(key)?.opt("png_2x") as? String ?: return null
        return runCatching { Base64.getDecoder().decode(value) }.getOrNull()
    }

    companion object {
        internal fun refused(problems: JSONArray): PluginPackageCheck = PluginPackageCheck(
            JSONObject().put("ok", false).put("problems", problems).put("words", JSONArray()), "", JSONObject())
    }
}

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

    /**
     * The installed packages, read once and kept: the editor's word lookup asks
     * on every keystroke. An install, a delete or a reload drops the copy.
     */
    fun installed(): List<InstalledPluginPackage> = cached ?: synchronized(lock) {
        cached ?: load().also { cached = it }
    }

    fun invalidate() { synchronized(lock) { cached = null } }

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

    /**
     * Core's check of a chosen file, its examples drawn by [drawExamples]
     * (Swift `check`). Nothing is written. The names already taken are the
     * bundled words' and the installed packages' visible names.
     */
    suspend fun check(data: ByteArray, isArchive: Boolean, bundledVisibleNames: List<String>,
        drawExamples: suspend (started: JSONObject) -> JSONArray): PluginPackageCheck {
        val installed = load()
        val input = JSONObject().put("action", "check_start").put("taken_names", takenNames(bundledVisibleNames, installed))
        if (isArchive) {
            input.put("archive", Base64.getEncoder().encodeToString(data))
        } else {
            val text = utf8(data) ?: return PluginPackageCheck.refused(JSONArray().put(problem("not_utf8", "")))
            input.put("document", text)
        }
        val started = call(input)
        if (started.optString("outcome") != "ok") return PluginPackageCheck.refused(started.optJSONArray("problems") ?: JSONArray())
        val drawings = drawExamples(started)
        val finished = call(JSONObject().put("action", "check_finish").put("state", started.getJSONObject("state")).put("drawings", drawings))
        val report = finished.getJSONObject("report")
        val id = report.opt("id") as? String ?: ""
        report.put("exists", installed.any { it.id == id })
        val previewKeys = started.getJSONObject("state").optJSONObject("package")?.optJSONArray("words").jsonObjects()
            .map { it.opt("preview_key") as? String ?: "" }
        return PluginPackageCheck(report, finished.opt("text") as? String ?: "", finished.optJSONObject("pictures") ?: JSONObject(), previewKeys)
    }

    /**
     * Writes a checked package (Swift `install`). Everything goes to a staging
     * directory first and is moved in at the end; a failed move puts the old
     * package back. On a replace, the author's pictures in `custom/` whose key
     * the new package still uses are carried over.
     */
    fun install(check: PluginPackageCheck, replace: Boolean) {
        val id = check.id
        if (!check.ok || id == null || !safeId(id) || check.text.isEmpty()) throw PluginPackageException("plugin_package_invalid")
        if (!directory.isDirectory && !directory.mkdirs()) throw PluginPackageException("plugin_package_write_failed")
        val target = File(directory, id)
        if (target.exists() && !replace) throw PluginPackageException("plugin_package_exists")
        val stage = File(directory, ".staging-" + UUID.randomUUID())
        val backup = File(directory, ".backup-" + UUID.randomUUID())
        try {
            val previews = File(stage, "previews")
            if (!previews.mkdirs()) throw PluginPackageException("plugin_package_write_failed")
            File(stage, "package.json").writeText(check.text, Charsets.UTF_8)
            for (key in check.pictures.keys()) {
                val picture = check.pictures.optJSONObject(key)
                val one = picture?.opt("png") as? String
                val two = picture?.opt("png_2x") as? String
                if (!PICTURE_KEY.matches(key) || one == null || two == null) throw PluginPackageException("plugin_package_picture_invalid")
                val decoder = Base64.getDecoder()
                val oneBytes = runCatching { decoder.decode(one) }.getOrNull()
                val twoBytes = runCatching { decoder.decode(two) }.getOrNull()
                if (oneBytes == null || twoBytes == null) throw PluginPackageException("plugin_package_picture_invalid")
                File(previews, "$key.png").writeBytes(oneBytes)
                File(previews, "$key@2x.png").writeBytes(twoBytes)
            }
            val keys = check.previewKeys.toSet()
            File(target, "custom").listFiles()?.sortedBy { it.name }?.forEach { file ->
                if (file.name.startsWith(".") || !Files.isRegularFile(file.toPath(), LinkOption.NOFOLLOW_LINKS)) return@forEach
                val key = file.name.substringBefore("@").replace(".png", "")
                if (!PICTURE_KEY.matches(key) || key !in keys) return@forEach
                val custom = File(stage, "custom")
                if (!custom.isDirectory && !custom.mkdirs()) throw PluginPackageException("plugin_package_write_failed")
                file.copyTo(File(custom, file.name))
            }
            val existed = target.exists()
            if (existed) Files.move(target.toPath(), backup.toPath())
            try {
                Files.move(stage.toPath(), target.toPath())
            } catch (error: Exception) {
                if (existed) runCatching { Files.move(backup.toPath(), target.toPath()) }
                throw error
            }
            if (existed) backup.deleteRecursively()
        } finally {
            if (stage.exists()) stage.deleteRecursively()
        }
        invalidate()
    }

    /** Removes an installed package's directory (Swift `delete`); its switch is the caller's. */
    fun delete(id: String) {
        if (!safeId(id)) throw PluginPackageException("invalid_package_id")
        val target = File(directory, id)
        if (!target.exists()) throw PluginPackageException("plugin_package_not_found")
        val deleted = target.deleteRecursively()
        invalidate()
        if (!deleted) throw PluginPackageException("plugin_package_delete_failed")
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

        /** A stored picture's key: 16 lower-case hexadecimal digits (core's preview key). */
        private val PICTURE_KEY = Regex("^[0-9a-f]{16}$")

        /**
         * Swift `check`'s `taken_names`: each bundled visible name no installed
         * package also uses, then every installed package's names, the later
         * package winning a name two share.
         */
        internal fun takenNames(bundledVisibleNames: List<String>, installed: List<InstalledPluginPackage>): JSONObject {
            val installedNames = installed.flatMap { pkg -> pkg.words.flatMap { it.optJSONArray("visible_qualified_names").jsonStrings() } }.toSet()
            val taken = LinkedHashMap<String, String>()
            bundledVisibleNames.forEach { name -> if (name !in installedNames) taken[name] = "plugin document" }
            installed.forEach { pkg -> pkg.words.forEach { word -> word.optJSONArray("visible_qualified_names").jsonStrings().forEach { taken[it] = pkg.id } } }
            return JSONObject().also { out -> taken.forEach { (name, owner) -> out.put(name, owner) } }
        }

        /** The text when [data] is valid UTF-8, as Swift's `String(data:encoding:.utf8)`. */
        private fun utf8(data: ByteArray): String? = runCatching {
            Charsets.UTF_8.newDecoder()
                .onMalformedInput(java.nio.charset.CodingErrorAction.REPORT)
                .onUnmappableCharacter(java.nio.charset.CodingErrorAction.REPORT)
                .decode(java.nio.ByteBuffer.wrap(data)).toString()
        }.getOrNull()
    }
}

/** `plugin_settings` key of an installed package's switch (the bundled one keeps `bundled:<id>:enabled`). */
internal fun pluginPackageSettingKey(id: String): String = "package:$id:enabled"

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
