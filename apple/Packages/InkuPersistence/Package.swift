// swift-tools-version: 6.1
import PackageDescription

let package = Package(
    name: "InkuPersistence",
    platforms: [.macOS(.v15), .iOS(.v18)],
    products: [.library(name: "InkuPersistence", targets: ["InkuPersistence"])],
    dependencies: [
        .package(url: "https://github.com/groue/GRDB.swift.git", exact: "7.11.1"),
        .package(path: "../InkuCore")
    ],
    targets: [
        .target(
            name: "InkuPersistence",
            dependencies: [.product(name: "GRDB", package: "GRDB.swift"), "InkuCore"],
            resources: [.copy("Resources/schema-v1.sql"), .copy("Resources/migration-v2.sql"), .copy("Resources/migration-v3.sql"), .copy("Resources/migration-v4.sql"), .copy("Resources/migration-v5.sql"), .copy("Resources/migration-v6.sql"), .copy("Resources/migration-v7.sql"), .copy("Resources/migration-v8.sql"), .copy("Resources/migration-v9-prepare.sql"), .copy("Resources/migration-v9.sql"), .copy("Resources/migration-v10.sql"), .copy("Resources/migration-v11.sql"), .copy("Resources/migration-v12.sql"), .copy("Resources/migration-v13.sql"), .copy("Resources/migration-v14.sql"), .copy("Resources/migration-v15.sql"), .copy("Resources/migration-v16.sql"), .copy("Resources/migration-v17.sql"), .copy("Resources/migration-v18.sql"), .copy("Resources/migration-v19.sql"), .copy("Resources/migration-v20.sql")]),
        .testTarget(name: "InkuPersistenceTests", dependencies: [
            "InkuPersistence", "InkuCore", .product(name: "GRDB", package: "GRDB.swift")
        ])
    ],
    swiftLanguageModes: [.v6]
)
