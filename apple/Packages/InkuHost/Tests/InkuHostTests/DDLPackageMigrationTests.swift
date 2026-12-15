import Foundation
import InkuCore
import Testing
@testable import InkuHost

struct DDLPackageMigrationTests {
    @Test func v3ImportReportsApproximationOfRotatedWaxingArc() throws {
        let file: ExactJSON = .object(["schema": .string("inku.ddl-export.v2"), "saijiki": .string("inku.saijiki.v3"),
            "language": .string("ja"), "ddl": .string("中心に、黒のペンの右上がりの上弦の弧を1本引く。"), "plugins": .array([])])
        let result = try DDLPackageImport.parse(file.data)
        #expect(result.source == "「中心」（横1/3〜2/3、縦1/3〜2/3）に、回転331度の黒のペンの半円の弧を1本引く。")
        #expect(result.approximatedWords.count == 1)
    }

    @Test func v3ImportCountsApproximationsInsideDefinitions() throws {
        let definition = try ExactJSON(data: Data(#"{"schema":"inku.macro-definition.v1","namespace":"Saved","heading":"Mark","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"line"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"continuity":{"expr":"semantic_ref","category":"continuity","id":"dash_dot"}}}]}"#.utf8))
        let file: ExactJSON = .object(["schema": .string("inku.ddl-export.v2"), "saijiki": .string("inku.saijiki.v3"),
            "language": .string("ja"), "ddl": .string("青い線を引く。"),
            "plugins": .array([.object(["definition": definition, "note": .string("")])])])
        let migrated = try DDLPackageImport.parse(file.data)
        #expect(migrated.approximatedDefinitionReferenceCount == 1)
        #expect(migrated.approximatedWords.isEmpty)
        let unchanged = try DDLPackageImport.parse(Data(#"{"schema":"inku.ddl-export.v2","saijiki":"inku.saijiki.v5","ddl":"青い線を引く。","plugins":[]}"#.utf8))
        #expect(unchanged.approximatedDefinitionReferenceCount == 0)
    }

    @Test func v3PackageMigratesCarriedDefinitionAndApproximatedSource() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json")))
        let definition = try #require(fixture["entries"].array?.first?["definition"])
        let input: ExactJSON = .object(["schema": .string("inku.ddl-export.v2"), "saijiki": .string("inku.saijiki.v3"),
            "language": .string("ja"), "ddl": .string("｛若葉｝。青い小さめの線を引く。"),
            "plugins": .array([.object(["definition": definition, "note": .string("keep")])])])
        let result = try DDLPackageImport.parse(input.data)
        #expect(result.source.contains("長さ0.12"))
        #expect(!result.approximatedWords.isEmpty)
        #expect(result.plugins.count == 1)
        #expect(result.plugins[0].note == "keep")
        #expect(try result.resolveCatalog(language: "ja")["entries"].array?.count == 1)
    }

    @Test func importAdoptsRecoveredDefinitionsFromCoreAnswer() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let table = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-app-logic/assets/nature-historical-definitions.json")))
        let definitions = try #require(table["definitions"].array)
        let initial = try ExactJSON(data: InkuCore.migrateSaijikiV2(ExactJSON.object(["definitions": .array([definitions[14]])]).data))
        let identity = try #require(initial["definitions"].array?.first)
        let lock: ExactJSON = .object(["qualified_name": identity["qualified_name"], "version": identity["version"], "digest": identity["old_digest"]])
        let request: ExactJSON = .object(["definitions": .array([]), "document": .object(["source": .string("｛若葉｝。"), "language": .string("ja"), "macro_locks": .array([lock]), "saijiki": .string("inku.saijiki.v2")])])
        let response = InkuCore.migrateSaijikiV2(request.data)
        let recovered = try #require(ExactJSON(data: response)["document"]["recovered_definitions"].array)
        #expect(recovered.count == 1)
        let definition = try #require(recovered.first?["definition"])
        let file: ExactJSON = .object(["schema": .string("inku.ddl-export.v2"), "language": .string("ja"), "ddl": .string("｛若葉｝。"), "plugins": .array([])])
        let result = try DDLPackageImport.parse(file.data) { input in
            #expect(input["action"].string == "ddl_import")
            return .object(["ddl": .string("｛若葉｝。"), "language": .string("ja"),
                "plugins": .array([.object(["definition": definition, "note": .string("")])]),
                "names": .array([.string("若葉")]), "migrated_edits": .integer(0),
                "approximated_words": .array([]), "approximated_definition_reference_count": .integer(1)])
        }
        #expect(result.plugins.count == 1)
        #expect(result.plugins.first?.definition == definition)
        #expect(result.plugins.first?.note == "")
        #expect(result.approximatedDefinitionReferenceCount == 1)
    }

    @Test func legacyPackageMigratesBundledDefinitionBeforeResolvingCatalog() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let fixture = root.appendingPathComponent("core/crates/inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json")
        let package = try ExactJSON(data: Data(contentsOf: fixture))
        let definition = try #require(package["entries"].array?.first?["definition"])
        let input: ExactJSON = .object(["schema": .string("inku.ddl-export.v2"), "language": .string("ja"),
            "ddl": .string("｛若葉｝。青い細筆の線を引く。"),
            "plugins": .array([.object(["definition": definition, "note": .string("keep")])])])
        let output = try DDLPackageImport.parse(input.data)
        #expect(output.source.contains("ガッシュ"))
        #expect((output.migratedEdits ?? 0) > 0)
        #expect(output.plugins.count == 1)
        #expect(output.plugins[0].note == "keep")
        #expect(try output.resolveCatalog(language: "ja")["entries"].array?.count == 1)
    }

    @Test func legacyAndV3PackagesMigrateButPlainTextAndV5DoNot() throws {
        let old = Data(#"{"schema":"inku.ddl-export.v2","language":"ja","ddl":"青い細筆の線を引く。","plugins":[]}"#.utf8)
        let migrated = try DDLPackageImport.parse(old)
        #expect(migrated.source.contains("ガッシュ"))
        #expect((migrated.migratedEdits ?? 0) > 0)
        let v3 = Data(#"{"schema":"inku.ddl-export.v2","saijiki":"inku.saijiki.v3","language":"ja","ddl":"青い小さめの線を引く。","plugins":[]}"#.utf8)
        let migratedV3 = try DDLPackageImport.parse(v3)
        #expect(migratedV3.source.contains("長さ0.12"))
        #expect(!migratedV3.approximatedWords.isEmpty)
        let current = Data(#"{"schema":"inku.ddl-export.v2","saijiki":"inku.saijiki.v5","language":"ja","ddl":"青い水彩の線を引く。","plugins":[]}"#.utf8)
        let unchanged = try DDLPackageImport.parse(current)
        #expect(unchanged.source == "青い水彩の線を引く。")
        #expect(unchanged.migratedEdits == nil)
        let plain = try DDLPackageImport.parse(Data("青い細筆の線を引く。".utf8))
        #expect(plain.source == "青い細筆の線を引く。")
        #expect(plain.migratedEdits == nil)
        let invalid = Data(#"{"schema":"inku.ddl-export.v2","saijiki":null,"ddl":"x","plugins":[]}"#.utf8)
        #expect(throws: HostError.self) { try DDLPackageImport.parse(invalid) }
    }
}
