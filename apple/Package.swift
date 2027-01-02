// swift-tools-version: 6.1
import Foundation
import PackageDescription

// The Web's exhibition, as one page with the viewer and the synthesizer it is served with, is never committed:
// apple/scripts/build-macos.sh builds and copies it into Sources/InkuUI/Resources/exhibit/
// (apple/scripts/sync-exhibit.py) before building the app. A `.copy` of a missing path fails the build, so the
// resource is declared only when the copy exists; a build without it offers no exhibition. SwiftPM keeps the manifest
// it read until this file changes, so a package first built before the copy existed goes on without it
// (InkuAppCheck --exhibit-only reads the copy where it is).
let exhibitCopied = FileManager.default.fileExists(atPath: Context.packageDirectory + "/Sources/InkuUI/Resources/exhibit")

let package = Package(
    name: "InkuApple",
    defaultLocalization: "ja",
    platforms: [.macOS(.v15), .iOS(.v18)],
    products: [
        .library(name: "InkuUI", targets: ["InkuUI"]),
        .executable(name: "InkuMac", targets: ["InkuMac"]),
        .executable(name: "InkuAppCheck", targets: ["InkuAppCheck"]),
    ],
    dependencies: [
        .package(path: "Packages/InkuCore"),
        .package(path: "Packages/InkuHost"),
        .package(path: "Packages/InkuPersistence"),
        .package(path: "Packages/InkuExport"),
    ],
    targets: [
        .target(name: "InkuUI", dependencies: ["InkuCore", "InkuHost", "InkuPersistence", "InkuExport"],
                resources: [.copy("Resources/ui-reference.json"), .copy("Resources/third-party-notices.json"),
                            .copy("Resources/macro-sources.json"), .copy("Resources/saijiki.json"),
                            .copy("Resources/composition-figures.json"),
                            .process("Resources/Localization")] + (exhibitCopied ? [.copy("Resources/exhibit")] : [])),
        .executableTarget(name: "InkuMac", dependencies: ["InkuUI"]),
        .executableTarget(name: "InkuAppCheck", dependencies: ["InkuUI", "InkuPersistence", "InkuCore", "InkuHost", "InkuExport"]),
        .testTarget(name: "InkuUITests", dependencies: ["InkuUI", "InkuHost", "InkuPersistence"]),
    ],
    swiftLanguageModes: [.v6]
)
