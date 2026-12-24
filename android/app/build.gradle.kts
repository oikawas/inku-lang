plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("com.google.devtools.ksp")
    id("androidx.room")
}

val androidInstrumentationRetentionProperty =
    "android.injected.androidTest.leaveApksInstalledAfterRun"
val androidInstrumentationGuardProperty = "inku.androidInstrumentationGuard"
val androidInstrumentationGuardEnvironment = "INKU_ANDROID_INSTRUMENTATION_GUARD"

fun isConnectedAndroidInstrumentationTask(taskName: String): Boolean =
    taskName.startsWith("connected") && taskName.endsWith("AndroidTest")

gradle.taskGraph.whenReady {
    val connectedTasks = allTasks.filter { task ->
        isConnectedAndroidInstrumentationTask(task.name)
    }
    if (connectedTasks.isEmpty()) return@whenReady

    val retention = providers.gradleProperty(androidInstrumentationRetentionProperty).orNull
    check(retention == "true") {
        "Android instrumentation is blocked because APK retention is not enabled. " +
            "Use the repository-approved safe instrumentation runner; direct connected*AndroidTest is forbidden."
    }

    val guardProperty = providers.gradleProperty(androidInstrumentationGuardProperty).orNull
    val guardEnvironment = providers.environmentVariable(androidInstrumentationGuardEnvironment).orNull
    check(
        !guardProperty.isNullOrBlank() &&
            guardProperty == guardEnvironment
    ) {
        "Android instrumentation is blocked because the preflight/backup guard is missing. " +
            "Use the repository-approved safe instrumentation runner."
    }
}

fun shouldIncrementAndroidBuildNumber(): Boolean {
    return gradle.startParameter.taskNames.any { taskName ->
        val name = taskName.substringAfterLast(':')
        name.startsWith("assemble") || name.startsWith("bundle") || name.startsWith("install")
    }
}

fun nextAndroidBuildNumber(): Int {
    val buildNumberFile = rootProject.file("BUILD_NUMBER")
    val current = buildNumberFile.readText().trim().toInt()
    if (!shouldIncrementAndroidBuildNumber()) return current
    if (providers.gradleProperty("inkuAndroidReproducibleRelease").orNull == "true") {
        check(gradle.startParameter.taskNames.all {
            it.substringAfterLast(':') in setOf("assembleRelease", "bundleRelease")
        }) { "A reproducible release must request only assembleRelease or bundleRelease." }
        return current
    }
    // Build number is intentionally incremented only for package-producing tasks.
    // Avoid invoking assemble/install from unrelated checks when a clean worktree is required.
    // A role checkout can lag behind an APK already on the test device.
    val floor = providers.gradleProperty("inkuAndroidBuildFloor").orNull?.toInt() ?: current
    require(floor >= 0) { "inkuAndroidBuildFloor must be non-negative" }
    val next = maxOf(current, floor) + 1
    buildNumberFile.writeText("$next\n")
    logger.lifecycle("Android BUILD_NUMBER incremented: $current -> $next")
    return next
}

val androidVersionName = rootProject.file("VERSION").readText().trim()
// The experimental 3D viewer is Web's registered build, copied unchanged at
// build time and never committed (experiments/ddl-3d/README.md). The copy holds
// the registration, the native parent page and the build it names; with no
// build named (an empty `viewerUrl`) only the registration goes in, and the app
// shows no 3D switch.
val ddl3dViewerAssets = layout.buildDirectory.dir("generated/ddl3dAssets")
val ddl3dRegistration = rootProject.file("../web/src/lib/features/experimental-3d/installation.json")
// Web `configuredViewer`: only a versioned path of this form names a build.
fun registeredDdl3dBuild(): String? {
    val registration = groovy.json.JsonSlurper().parse(ddl3dRegistration) as? Map<*, *> ?: return null
    val url = registration["viewerUrl"] as? String ?: return null
    return Regex("^/experimental/ddl-3d/([a-zA-Z0-9][a-zA-Z0-9._-]{0,63})/index\\.html$").find(url)?.groupValues?.get(1)
}
val syncDdl3dViewer = tasks.register<Sync>("syncDdl3dViewer") {
    into(ddl3dViewerAssets.map { it.dir("ddl3d") })
    from(ddl3dRegistration)
    from(rootProject.file("../experiments/ddl-3d/host")) { into("host") }
    registeredDdl3dBuild()?.let { build ->
        from(rootProject.file("../web/static/experimental/ddl-3d/$build")) { into(build) }
    }
}
// Noto Serif JP for the share card is the Apple package's file, copied at build
// time and never committed a third time (the Server holds the other copy).
val shareCardFontSource = rootProject.file("../apple/Packages/InkuExport/Sources/InkuExport/Resources")
val shareCardFontAssets = layout.buildDirectory.dir("generated/shareCardFontAssets")
val syncShareCardFont = tasks.register<Sync>("syncShareCardFont") {
    into(shareCardFontAssets.map { it.dir("sharecard-font") })
    from(shareCardFontSource) {
        include("NotoSerifJP-Variable.ttf", "OFL.txt", "FONT-PROVENANCE.md")
    }
}
// The small figures of the composition forms and laws: Web `figures.ts`, which
// `apple/scripts/export-web-reference.mjs` exports to the Apple package's JSON.
// Android reads that export, copied at build time and never committed again.
val compositionFiguresSource = rootProject.file("../apple/Sources/InkuUI/Resources/composition-figures.json")
val compositionFigureAssets = layout.buildDirectory.dir("generated/compositionFigureAssets")
val syncCompositionFigures = tasks.register<Sync>("syncCompositionFigures") {
    into(compositionFigureAssets.map { it.dir("composition-figures") })
    from(compositionFiguresSource)
}
// The Inku icons: Web `icons/inkuIconShapes.ts` (the 16 x 16 INKU_ICON_SHAPES and
// the 22 x 22 INKU_HEADING_ICON_SHAPES), turned into JSON at build time and never
// committed or copied by hand. Each entry line is `"name": "<a JSON string>",`; a
// line of any other shape inside either table stops the build, never skipped.
val inkuIconShapesSource = rootProject.file("../web/src/lib/icons/inkuIconShapes.ts")
val inkuIconAssets = layout.buildDirectory.dir("generated/inkuIconAssets")
val inkuIconsJson = inkuIconAssets.map { it.dir("inku-icons").file("inku-icons.json") }
val syncInkuIcons = tasks.register("syncInkuIcons") {
    inputs.file(inkuIconShapesSource)
    outputs.dir(inkuIconAssets)
    doLast {
        val lines = inkuIconShapesSource.readLines()
        val entry = Regex("""^\t"([a-z0-9-]+)": (".*"),$""")
        fun table(name: String): List<Pair<String, String>> {
            val start = lines.indexOfFirst { it == "export const $name = {" }
            check(start >= 0) { "inkuIconShapes.ts has no `export const $name = {`" }
            val end = (start + 1 until lines.size).firstOrNull { lines[it] == "} as const;" }
                ?: error("inkuIconShapes.ts: $name is not closed by `} as const;`")
            return (start + 1 until end).map { index ->
                val match = entry.matchEntire(lines[index])
                    ?: error("inkuIconShapes.ts:${index + 1} is not `\"name\": \"...\",`: ${lines[index].take(80)}")
                val (key, literal) = match.destructured
                // The value must be one JSON string, written as it stands.
                check(groovy.json.JsonSlurper().parseText("[$literal]").let { it is List<*> && it.size == 1 && it[0] is String }) {
                    "inkuIconShapes.ts:${index + 1}: the value of $key is not one JSON string"
                }
                key to literal
            }.also { rows ->
                check(rows.isNotEmpty()) { "inkuIconShapes.ts: $name is empty" }
                check(rows.map { it.first }.toSet().size == rows.size) { "inkuIconShapes.ts: $name repeats a name" }
            }
        }
        fun json(rows: List<Pair<String, String>>) =
            rows.joinToString(",\n", "{\n", "\n  }") { (key, literal) -> "    \"$key\": $literal" }
        val out = inkuIconsJson.get().asFile
        out.parentFile.mkdirs()
        out.writeText("{\n  \"icons16\": ${json(table("INKU_ICON_SHAPES"))},\n  \"icons22\": ${json(table("INKU_HEADING_ICON_SHAPES"))}\n}\n")
    }
}
// The saijiki's drawn previews are generated in core; the app and its tests read this copy.
val saijikiPreviewsSource = rootProject.file("../core/crates/inku-app-logic/data/saijiki-previews.generated.json")
val saijikiPreviewAssets = layout.buildDirectory.dir("generated/saijikiPreviewAssets")
val syncSaijikiPreviews = tasks.register<Sync>("syncSaijikiPreviews") {
    into(saijikiPreviewAssets.map { it.dir("saijiki-previews") })
    from(saijikiPreviewsSource)
}
tasks.withType<Test>().configureEach {
    dependsOn(syncSaijikiPreviews)
    systemProperty("inku.saijikiPreviews", saijikiPreviewsSource.absolutePath)
    inputs.file(saijikiPreviewsSource)
    dependsOn(syncCompositionFigures)
    systemProperty("inku.compositionFigures", compositionFigureAssets.get().dir("composition-figures").file("composition-figures.json").asFile.absolutePath)
    inputs.file(compositionFiguresSource)
    dependsOn(syncInkuIcons)
    systemProperty("inku.icons", inkuIconsJson.get().asFile.absolutePath)
    systemProperty("inku.iconShapesTs", inkuIconShapesSource.absolutePath)
    inputs.file(inkuIconShapesSource)
    dependsOn(syncShareCardFont)
    systemProperty("inku.shareCardFontDir", shareCardFontAssets.get().dir("sharecard-font").asFile.absolutePath)
    systemProperty("inku.shareCardFontSourceDir", shareCardFontSource.absolutePath)
    // The 3D copy is compared with the Web registration it follows.
    dependsOn(syncDdl3dViewer)
    systemProperty("inku.ddl3dCopy", ddl3dViewerAssets.get().dir("ddl3d").asFile.absolutePath)
    systemProperty("inku.ddl3dRegistration", ddl3dRegistration.absolutePath)
    systemProperty("inku.ddl3dFixture", rootProject.file("../experiments/ddl-3d/fixtures/solids.json").absolutePath)
    val lineageGenerationsFixture = rootProject.file("../persistence/fixtures/lineage-generations.json")
    systemProperty("inku.lineageGenerationsFixture", lineageGenerationsFixture.absolutePath)
    val savedWorkFixtures = rootProject.file("../persistence/fixtures/saved-context")
    systemProperty("inku.savedWorkFixtures", savedWorkFixtures.absolutePath)
    inputs.dir(savedWorkFixtures)
    val workPackFixtures = rootProject.file("../persistence/fixtures")
    systemProperty("inku.workPackFixtures", workPackFixtures.absolutePath)
    inputs.files(workPackFixtures.resolve("workpack-minimal.inkupack"), workPackFixtures.resolve("workpack-refinement.inkupack"))
    inputs.file(lineageGenerationsFixture)
    val sharedFixtures = listOf(
        "inku.authorityCommitCheckCases" to "authority-commit-check.json",
        "inku.providerUsageCases" to "provider-usage-cases.json",
        "inku.refinementMetadataCases" to "refinement-metadata-cases.json",
        "inku.renderRefusalCodes" to "render-refusal-codes.json",
        "inku.renderNoticeKinds" to "render-notice-kinds.json",
        "inku.pngCaptureDateCases" to "png-capture-date.json",
        "inku.cardSvgCases" to "card-svg-cases.json",
        "inku.cardHeadnoteWrapCases" to "card-headnote-wrap.json",
        "inku.phoneSeriesChoices" to "phone-series-choices.json",
    ).map { (property, name) -> property to rootProject.file("../fixtures/$name") }
    sharedFixtures.forEach { (property, file) -> systemProperty(property, file.absolutePath) }
    inputs.files(sharedFixtures.map { it.second })
    systemProperty("inku.modelCatalogSource", rootProject.file("../core/crates/inku-pipeline/data/model_catalog.json").absolutePath)
    systemProperty("inku.modelCatalogCases", rootProject.file("../core/crates/inku-pipeline/data/model-catalog-cases.json").absolutePath)
    systemProperty("inku.modelRoutingCases", rootProject.file("../core/crates/inku-pipeline/data/model-routing-cases.json").absolutePath)
    systemProperty("inku.signInCases", rootProject.file("../core/crates/inku-pipeline/data/sign-in-cases.json").absolutePath)
    systemProperty("inku.signInFlowCases", rootProject.file("../server/tests/data/sign-in-flow-cases.json").absolutePath)
    systemProperty("inku.providerSettingsCases", rootProject.file("../server/tests/data/provider-settings-cases.json").absolutePath)
    systemProperty("inku.providerAdmissionCases", rootProject.file("../server/tests/data/provider-admission-cases.json").absolutePath)
    systemProperty("inku.providerAdmissionSequence", rootProject.file("../server/tests/data/provider-admission-sequence.json").absolutePath)
    systemProperty("inku.identityCases", rootProject.file("../server/tests/data/identity-cases.json").absolutePath)
    systemProperty("inku.batchLinesCases", rootProject.file("../core/crates/inku-pipeline/tests/fixtures/batch-lines.json").absolutePath)
    systemProperty("inku.instructionLanguageCases", rootProject.file("../server/tests/data/instruction-language-cases.json").absolutePath)
    systemProperty("inku.ddlTitleCases", rootProject.file("../server/tests/data/ddl-title-cases.json").absolutePath)
    systemProperty("inku.descriptionLabelCases", rootProject.file("../server/tests/data/description-label-cases.json").absolutePath)
    inputs.files(rootProject.file("../server/tests/data/chatgpt-auth-addendum-cases.json"), rootProject.file("../server/tests/data/provider-wire-cases.json"), rootProject.file("../server/tests/data/provider-admission-cases.json"), rootProject.file("../server/tests/data/provider-admission-sequence.json"), rootProject.file("../server/tests/data/provider-settings-cases.json"), rootProject.file("../server/tests/data/identity-cases.json"),
        rootProject.file("../server/tests/data/instruction-language-cases.json"), rootProject.file("../server/tests/data/ddl-title-cases.json"),
        rootProject.file("../server/tests/data/description-label-cases.json"))
}
val androidVersionCode = nextAndroidBuildNumber()
val androidMinSdk = 35
val rustAndroidTarget = "aarch64-linux-android"
val rustAndroidApi = androidMinSdk
val rustNativeLibraryName = "libinku_render_android.so"
val rustTargetDirectory = layout.buildDirectory.dir("rust-target")
val rustGeneratedJniLibsDirectory = layout.buildDirectory.dir("generated/rustJniLibs")
val rustParityAssetsDirectory = layout.buildDirectory.dir("generated/rustParityAssets")
val displayCheckAssetsDirectory = layout.buildDirectory.dir("generated/displayCheckAssets")
val displayCheckJniDirectory = layout.buildDirectory.dir("generated/displayCheckJniLibs")
val rustParityExpectedDirectory = layout.buildDirectory.dir("generated/rustParityExpected")
val importedRustParityExpectedDirectory = providers.gradleProperty("inkuRustParityExpectedDir")
    .map { file(it) }
val rustHostTargetDirectory = layout.buildDirectory.dir("rust-host-target")
val rustHostJniLibrary = rustHostTargetDirectory.map {
    it.file("debug/${System.mapLibraryName("inku_render_android")}")
}
val rustNdkHostTag = when {
    System.getProperty("os.name").startsWith("Mac") -> "darwin-x86_64"
    System.getProperty("os.name").startsWith("Linux") -> "linux-x86_64"
    else -> error("Unsupported Android native build host: ${System.getProperty("os.name")}")
}
val rustParityCaseNames = listOf(
    "A-pen-circle",
    "B-wave-medium-line-brush_thick",
    "C-filter-display-pencil",
    "D-canvas-wide-region-single",
    "E-wild-surface-wash-pencil",
)

android {
    namespace = "app.inku.mobile"
    compileSdk = 36
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "app.inku.mobile"
        minSdk = androidMinSdk
        targetSdk = 36
        versionCode = androidVersionCode
        versionName = androidVersionName
        buildConfigField("int", "BUILD_NUMBER", androidVersionCode.toString())
        // Read the same edition declarations as the server without running Python.
        val layerVersions = rootProject.file("../server/src/inku_server/layer_versions.py").readLines()
        for (key in listOf("DDL_VERSION", "DDL_ENGINE_VERSION")) {
            val declaration = layerVersions.single { it.startsWith("$key = ") }
            val literal = declaration.substringAfter(" = ").trim()
            require(literal.matches(Regex("\"[0-9]+\""))) { "Invalid $key" }
            buildConfigField("String", key, literal)
        }

        ndk {
            abiFilters += "arm64-v8a"
        }

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    buildTypes {
        debug {
            manifestPlaceholders["headlessExported"] = "true"
            manifestPlaceholders["headlessPermission"] = ""
        }
        release {
            manifestPlaceholders["headlessExported"] = "false"
            manifestPlaceholders["headlessPermission"] = "app.inku.mobile.permission.HEADLESS_RENDER"
        }
    }

    kotlin {
        jvmToolchain(21)
    }

    // The share card font is read by length (openFd) before it is written out.
    androidResources {
        noCompress += "ttf"
    }

    // MigrationTestHelper reads the exported schemas from the test APK's assets.
    sourceSets.getByName("androidTest") {
        assets.srcDir("$projectDir/schemas")
        assets.srcDir(rustParityAssetsDirectory)
        assets.srcDir(displayCheckAssetsDirectory)
        jniLibs.srcDir(displayCheckJniDirectory)
    }
    sourceSets.getByName("main") {
        assets.srcDir(ddl3dViewerAssets)
        assets.srcDir(shareCardFontAssets)
        assets.srcDir(saijikiPreviewAssets)
        assets.srcDir(compositionFigureAssets)
        assets.srcDir(inkuIconAssets)
        jniLibs.srcDir(rustGeneratedJniLibsDirectory)
    }

    testOptions {
        // The stages log what they hand a model, so a JVM test that walks the
        // real `interpret` / `composeFromDdl` hits `android.util.Log`. Without
        // this it throws and the only reachable path is `renderFromScore`,
        // which is the one path that chooses no prompt at all.
        unitTests.isReturnDefaultValues = true
    }
}

tasks.named("preBuild") { dependsOn(syncDdl3dViewer, syncShareCardFont, syncSaijikiPreviews, syncCompositionFigures, syncInkuIcons) }

val rustNdkDirectory = androidComponents.sdkComponents.ndkDirectory
val rustLibrary = rustTargetDirectory.map {
    it.file("$rustAndroidTarget/release/$rustNativeLibraryName")
}

fun Exec.configureRustAndroidCompiler() {
    val pinnedRustc = providers.exec {
        commandLine("rustup", "which", "--toolchain", "1.99.1", "rustc")
    }.standardOutput.asText.get().trim()
    require(file(pinnedRustc).isFile) { "Pinned Rust 1.99.1 rustc was not found" }
    val toolchainBin = rustNdkDirectory.get()
        .dir("toolchains/llvm/prebuilt/$rustNdkHostTag/bin").asFile
    val clang = toolchainBin.resolve("aarch64-linux-android${rustAndroidApi}-clang")
    val clangxx = toolchainBin.resolve("aarch64-linux-android${rustAndroidApi}-clang++")
    val archiveTool = toolchainBin.resolve("llvm-ar")
    require(clang.isFile) { "Pinned NDK clang was not found: ${clang.name}" }
    require(clangxx.isFile) { "Pinned NDK clang++ was not found: ${clangxx.name}" }
    require(archiveTool.isFile) { "Pinned NDK llvm-ar was not found" }
    // Pin rustc as well as Cargo; a different compiler may otherwise be on PATH.
    environment("RUSTC", pinnedRustc)
    environment("ANDROID_NDK", rustNdkDirectory.get().asFile.absolutePath)
    environment("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", clang.absolutePath)
    environment("CC_aarch64_linux_android", clang.absolutePath)
    environment("CXX_aarch64_linux_android", clangxx.absolutePath)
    environment("AR_aarch64_linux_android", archiveTool.absolutePath)
}

val skiaBinaryHelper = rootProject.file("../scripts/skia-binaries.sh")
val skiaBinaryDigests = rootProject.file("../core/crates/inku-display/skia-binaries.sha256")
val verifiedSkiaBinariesUrl = objects.property<String>()
val verifySkiaAndroidBinaries = tasks.register("verifySkiaAndroidBinaries") {
    group = "build"
    description = "Verify the pinned Android Skia binary before every native build, including up-to-date builds."
    inputs.files(skiaBinaryHelper, skiaBinaryDigests)
    // No output is declared: a cached native library must not bypass the digest check.
    doLast {
        val value = providers.exec {
            commandLine("bash", skiaBinaryHelper.absolutePath, rustAndroidTarget)
        }.standardOutput.asText.get().trim()
        check(value.startsWith("file://") && value.contains("{tag}") && value.contains("{key}")) {
            "The Skia verifier did not return its local binary URL template"
        }
        verifiedSkiaBinariesUrl.set(value)
    }
}

val buildRustAndroidArm64 = tasks.register<Exec>("buildRustAndroidArm64") {
    group = "build"
    description = "Build the shared Rust render/raster/display JNI library for arm64-v8a without packaging the app."
    dependsOn(verifySkiaAndroidBinaries)
    workingDir(rootProject.file("../core"))
    inputs.files(
        rootProject.fileTree("../core") {
            include("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "crates/**/Cargo.toml", "crates/**/src/**/*.rs", "crates/**/assets/**", "crates/inku-pipeline/data/model_catalog.json", "vendor/resvg/Cargo.toml", "vendor/resvg/src/**/*.rs")
            exclude("target/**")
        },
    )
    inputs.files(skiaBinaryHelper, skiaBinaryDigests)
    outputs.file(rustLibrary)

    doFirst {
        configureRustAndroidCompiler()
        environment("SKIA_BINARIES_URL", verifiedSkiaBinariesUrl.get())
        // The Android-only no-compile feature refuses any source-build fallback.
    }

    commandLine(
        "rustup",
        "run",
        "1.99.1",
        "cargo",
        "build",
        "--locked",
        "--package",
        "inku-render-android",
        "--features",
        "display",
        "--target",
        rustAndroidTarget,
        "--release",
        "--target-dir",
        rustTargetDirectory.get().asFile.absolutePath,
    )
}

val buildRustHostJni = tasks.register<Exec>("buildRustHostJni") {
    group = "verification"
    description = "Build the host JNI library for JVM unit tests without packaging an APK."
    workingDir(rootProject.file("../core"))
    inputs.files(rootProject.fileTree("../core") {
        include("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "crates/**/Cargo.toml",
            "crates/**/src/**/*.rs", "crates/**/assets/**", "crates/inku-pipeline/data/model_catalog.json", "vendor/resvg/Cargo.toml",
            "vendor/resvg/src/**/*.rs")
        exclude("target/**")
    })
    outputs.file(rustHostJniLibrary)
    commandLine("rustup", "run", "1.99.1", "cargo", "build", "--locked", "--package",
        "inku-render-android", "--lib", "--target-dir", rustHostTargetDirectory.get().asFile.absolutePath)
}

// JVM tests may reach identity and language JNI through production callers.
// The dependency stays lazy: a native host library is built only for Test tasks.
tasks.withType<Test>().configureEach {
    dependsOn(buildRustHostJni)
    inputs.file(rustHostJniLibrary)
    systemProperty("java.library.path", rustHostJniLibrary.get().asFile.parentFile.absolutePath)
}

val syncRustAndroidArm64 = tasks.register<Sync>("syncRustAndroidArm64") {
    group = "build"
    description = "Stage the generated arm64-v8a JNI library under app/build/."
    dependsOn(buildRustAndroidArm64)
    from(rustLibrary)
    into(rustGeneratedJniLibsDirectory.map { it.dir("arm64-v8a") })
}

val displayCheckLibrary = rustTargetDirectory.map {
    it.file("$rustAndroidTarget/release/examples/libdisplay_check_android.so")
}
val buildDisplayCheckAndroid = tasks.register<Exec>("buildDisplayCheckAndroid") {
    group = "verification"
    description = "Build the development-only shared image comparison for the instrumentation APK."
    workingDir(rootProject.file("../core"))
    inputs.files(rootProject.fileTree("../core") {
        include("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "crates/**/Cargo.toml",
            "crates/**/src/**/*.rs", "crates/inku-display/examples/display_check_android.rs",
            "crates/inku-display/tests/common/**/*.rs", "vendor/resvg/Cargo.toml", "vendor/resvg/src/**/*.rs")
        exclude("target/**")
    })
    outputs.file(displayCheckLibrary)
    doFirst { configureRustAndroidCompiler() }
    commandLine("rustup", "run", "1.99.1", "cargo", "build", "--locked", "--package", "inku-display",
        "--example", "display_check_android", "--target", rustAndroidTarget, "--release",
        "--target-dir", rustTargetDirectory.get().asFile.absolutePath)
}
val syncDisplayCheckAndroid = tasks.register<Sync>("syncDisplayCheckAndroid") {
    dependsOn(buildDisplayCheckAndroid)
    from(displayCheckLibrary)
    into(displayCheckJniDirectory.map { it.dir("arm64-v8a") })
}
val prepareDisplayCheckAssets = tasks.register<Sync>("prepareDisplayCheckAssets") {
    from(rootProject.file("../core/crates/inku-display/tests/data/public")) {
        listOf("p00", "p02", "p07", "p11").forEach {
            include("$it.svg", "$it-chrome.png")
        }
        into("display")
    }
    from(rootProject.file("../core/crates/inku-display/tests/data/compat")) {
        listOf("linear-gradient-wash", "linear-gradient-field").forEach {
            include("$it.svg", "$it-chrome.png")
        }
        into("display")
    }
    into(displayCheckAssetsDirectory)
}

val releaseNoticeDirectory = layout.buildDirectory.dir("generated/releaseNotices")
android.sourceSets.getByName("release").assets.srcDir(releaseNoticeDirectory)
val generateReleaseNotices = tasks.register<Exec>("generateReleaseNotices") {
    group = "build"
    description = "Bundle exact Android runtime and native dependency notices into release APKs."
    doFirst {
        val artifacts = configurations.getByName("releaseRuntimeClasspath")
            .resolvedConfiguration.resolvedArtifacts.map {
                mapOf("group" to it.moduleVersion.id.group, "name" to it.moduleVersion.id.name,
                    "version" to it.moduleVersion.id.version, "file" to it.file.absolutePath)
            }.sortedBy { "${it["group"]}:${it["name"]}:${it["version"]}" }
        val inventory = layout.buildDirectory.file("release-notice-inventory.json").get().asFile
        inventory.parentFile.mkdirs()
        inventory.writeText(groovy.json.JsonOutput.toJson(artifacts))
        commandLine("python3", rootProject.file("scripts/build_release_notices.py"),
            "--inventory", inventory, "--gradle-cache", gradle.gradleUserHomeDir.resolve("caches/modules-2/files-2.1"),
            "--output", releaseNoticeDirectory.get().asFile)
    }
}
tasks.configureEach {
    if (name == "mergeReleaseAssets") dependsOn(generateReleaseNotices)
}

val checkRustNativePackagingInput = tasks.register("checkRustNativePackagingInput") {
    group = "verification"
    description = "Verify the generated JNI packaging input without assembling an APK or changing BUILD_NUMBER."
    dependsOn(syncRustAndroidArm64)
    doLast {
        val root = rustGeneratedJniLibsDirectory.get().asFile
        val libraries = root.walkTopDown()
            .filter { it.isFile && it.extension == "so" }
            .map { it.relativeTo(root).invariantSeparatorsPath }
            .toList()
        check(libraries == listOf("arm64-v8a/$rustNativeLibraryName")) {
            "Expected exactly arm64-v8a/$rustNativeLibraryName, found $libraries"
        }
    }
}

// Comparison fixtures are generated on Linux from the same core commit.
// Other build hosts may import that directory explicitly; ordinary device
// tests only need the checked-in SVG inputs and must not render on the host.
val generateRustParityExpected = tasks.register<Exec>("generateRustParityExpected") {
    group = "verification"
    description = "Generate same-commit comparison fixtures with the Linux host core."
    workingDir(rootProject.file("../core"))
    inputs.files(
        rootProject.fileTree("../core") {
            include("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "crates/**/Cargo.toml", "crates/**/src/**/*.rs", "crates/**/examples/**/*.rs", "crates/**/assets/**", "crates/inku-pipeline/data/model_catalog.json", "vendor/resvg/Cargo.toml", "vendor/resvg/src/**/*.rs")
            exclude("target/**")
        },
    )
    inputs.file(rootProject.file("../server/reference/render-engine-41/manifest.json"))
    outputs.dir(rustParityExpectedDirectory)
    doFirst {
        check(rustNdkHostTag == "linux-x86_64") {
            "Generate Rust comparison fixtures on Linux, then import them with -PinkuRustParityExpectedDir=<directory>."
        }
        val pinnedRustc = providers.exec {
            commandLine("rustup", "which", "--toolchain", "1.99.1", "rustc")
        }.standardOutput.asText.get().trim()
        require(file(pinnedRustc).isFile) { "Pinned Rust 1.99.1 rustc was not found" }
        environment("RUSTC", pinnedRustc)
        rustParityExpectedDirectory.get().asFile.deleteRecursively()
    }
    commandLine(
        listOf(
            "rustup", "run", "1.99.1", "cargo", "run", "--locked", "--release",
            "--package", "inku-render-android", "--example", "render-parity-expected",
            "--target-dir", rustHostTargetDirectory.get().asFile.absolutePath,
            "--",
            rootProject.file("../server/reference/render-engine-41/manifest.json").absolutePath,
            rustParityExpectedDirectory.get().asFile.absolutePath,
        ) + rustParityCaseNames,
    )
}

val prepareRustParityAssets = tasks.register<Sync>("prepareRustParityAssets") {
    group = "verification"
    description = "Stage fixed raster inputs and available Linux comparison fixtures for device tests."
    if (importedRustParityExpectedDirectory.isPresent) {
        from(importedRustParityExpectedDirectory) {
            into("render-parity")
        }
        doFirst {
            check(importedRustParityExpectedDirectory.get().resolve("expected.json").isFile) {
                "inkuRustParityExpectedDir must contain the same-commit Linux comparison fixtures."
            }
        }
    } else if (rustNdkHostTag == "linux-x86_64") {
        dependsOn(generateRustParityExpected)
        from(rustParityExpectedDirectory) {
            into("render-parity")
        }
    }
    from(rootProject.file("../server/reference/render-engine-41")) {
        listOf("A-pen-circle", "C-filter-display-pencil", "D-canvas-wide-region-single").forEach { include("$it.svg") }
        into("render-engine-41")
    }
    from(rootProject.file("../server/reference/render-engine-21")) {
        include("G-scatter-edge.svg")
        into("render-engine-21")
    }
    into(rustParityAssetsDirectory)
}

tasks.register("checkRustNative") {
    group = "verification"
    description = "Build and verify the non-package Rust Android native input."
    dependsOn(checkRustNativePackagingInput)
}

tasks.configureEach {
    if (
        name.startsWith("merge") &&
        (name.endsWith("NativeLibs") || name.endsWith("JniLibFolders"))
    ) {
        dependsOn(syncRustAndroidArm64)
    }
    if (name.startsWith("merge") && name.endsWith("AndroidTestAssets")) {
        dependsOn(prepareRustParityAssets, prepareDisplayCheckAssets)
    }
    if (name.startsWith("merge") &&
        (name.endsWith("AndroidTestNativeLibs") || name.endsWith("AndroidTestJniLibFolders"))) {
        dependsOn(syncDisplayCheckAndroid)
    }
}

room {
    schemaDirectory("$projectDir/schemas")
}

dependencies {
    val roomVersion = "2.8.4"
    val composeBom = platform("androidx.compose:compose-bom:2026.04.01")

    implementation(composeBom)
    androidTestImplementation(composeBom)

    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.core:core-ktx:1.18.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.10.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.10.0")

    implementation("com.google.ai.edge.litertlm:litertlm-android:0.17.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.10.0")
    implementation("androidx.room:room-runtime:$roomVersion")
    implementation("androidx.room:room-ktx:$roomVersion")
    ksp("androidx.room:room-compiler:$roomVersion")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")

    // Instrumented UI tests run on the connected Pixel 9; no emulator is used.
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.7.0")
    androidTestImplementation("androidx.test.espresso:espresso-idling-resource:3.7.0")
    androidTestImplementation("androidx.room:room-testing:$roomVersion")

    debugImplementation("androidx.compose.ui:ui-tooling")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}

// room-testing's schema bundles are generated against kotlinx-serialization 1.8.1,
// but a transitive BOM pins core to "strictly 1.7.3". The mismatch surfaces only at
// runtime, as AbstractMethodError on GeneratedSerializer.typeParametersSerializers().
configurations.configureEach {
    if (name.contains("AndroidTest")) {
        resolutionStrategy.force(
            "org.jetbrains.kotlinx:kotlinx-serialization-core:1.8.1",
            "org.jetbrains.kotlinx:kotlinx-serialization-core-jvm:1.8.1",
        )
    }
}
