import XCTest
import InkuHost
@testable import InkuUI

final class SaijikiBundleTests: XCTestCase {
    func testBundledSaijikiMatchesSharedCoreAsset() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        let bundled = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("apple/Sources/InkuUI/Resources/saijiki.json")))
        let core = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-ddl/assets/saijiki-v5.json")))
        XCTAssertEqual(bundled, core)
    }

    func testGeneratedPreviewsReachDisplayedWords() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        let path = root.appendingPathComponent("core/crates/inku-app-logic/data/saijiki-previews.generated.json")
        let generated = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: path)) as? [String: [String: String]])
        let bootstrap = try Bootstrap()
        let words = bootstrap.saijiki.filter { $0.id != "ji" }.flatMap(\.words)
        let technicalPen = try XCTUnwrap(words.first { $0.japanese == "製図ペン" })
        XCTAssertEqual(technicalPen.english, "technical pen")
        XCTAssertNotNil(technicalPen.preview)
        XCTAssertEqual(generated.count, 73)
        let genericSVG = try XCTUnwrap(bootstrap.productReference.saijikiPreviews["katachi:点"]?.svg)
        for (surface, entry) in generated {
            let matches = words.filter { $0.japanese == surface && !$0.referenceOnly }
            XCTAssertFalse(matches.isEmpty, surface)
            for word in matches {
                XCTAssertEqual(word.preview?.svg, entry["svg"], word.id)
                XCTAssertNotEqual(word.preview?.svg, genericSVG, word.id)
                XCTAssertEqual(word.preview?.exampleJa, entry["example_ja"], word.id)
                XCTAssertEqual(word.preview?.exampleEn, entry["example_en"], word.id)
            }
        }
    }
    func testWebGroupsIncludeRelationsAndAspectRatioInTheirPlaces() throws {
        let bootstrap = try Bootstrap()
        let appleRoot = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let asset = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: appleRoot.appendingPathComponent("Sources/InkuUI/Resources/saijiki.json"))) as? [String: Any])
        let assetBundles = try XCTUnwrap(asset["bundles"] as? [[String: String]])
        let assetCategories = try XCTUnwrap(asset["categories"] as? [[String: Any]])
        let relationBundle = try XCTUnwrap(asset["relations_bundle"] as? String)
        let bundles = bootstrap.saijikiBundles
        XCTAssertEqual(bundles.map(\.key), assetBundles.compactMap { $0["key"] })
        XCTAssertEqual(bundles.map(\.labelJa), assetBundles.compactMap { $0["name_ja"] })
        XCTAssertEqual(bundles.map(\.labelEn), assetBundles.compactMap { $0["name_en"] })
        for bundle in bundles {
            var expected = assetCategories.filter { $0["bundle"] as? String == bundle.key }.compactMap { $0["key"] as? String }
            if bundle.key == relationBundle { expected.append("aida") }
            XCTAssertEqual(bundle.categories(in: bootstrap.saijiki).map(\.id), expected)
        }
        XCTAssertEqual(Set(bundles.flatMap { $0.categories(in: bootstrap.saijiki).map(\.id) }), Set(bootstrap.saijiki.map(\.id)))
        let ground = try XCTUnwrap(bootstrap.saijiki.first { $0.id == "ji" })
        XCTAssertEqual(ground.bundle, "ground")
        XCTAssertEqual(ground.words.last?.id, "ji:画面比")
        XCTAssertEqual(bootstrap.saijiki.first { $0.id == "aida" }?.bundle, relationBundle)
        XCTAssertThrowsError(try Bootstrap.relationBundle(in: ["relations_bundle": "unknown"], bundles: bundles)) { error in
            XCTAssertEqual(error as? HostError, HostError("bundled_vocabulary_invalid"))
        }
        XCTAssertThrowsError(try Bootstrap.relationBundle(in: [:], bundles: bundles)) { error in
            XCTAssertEqual(error as? HostError, HostError("bundled_vocabulary_invalid"))
        }
        XCTAssertEqual(bootstrap.productReference.saijikiPreviews.count, 83)
        XCTAssertTrue(Set(bootstrap.saijiki.map(\.id)).isDisjoint(with: ["basho", "katamuki", "wariai", "ookisa"]))
        let placement = try XCTUnwrap(bundles.first { $0.key == "where" })
        XCTAssertEqual(placement.labelJa, "どう置くか")
        XCTAssertEqual(placement.labelEn, "How it's placed")
        XCTAssertEqual(bootstrap.saijiki.flatMap(\.words).filter { !$0.referenceOnly && (!$0.id.hasPrefix("aida:") || $0.preview != nil) }.count,
                       bootstrap.productReference.saijikiPreviews.count)
    }

    func testDescriptionOverridesPreviewOnlyWhenNonemptyForDisplayLanguage() {
        let preview = SaijikiPreview(svg: "", effectJa: "見本", effectEn: "Preview", exampleJa: "", exampleEn: "")
        let word = SaijikiWord(id: "test", japanese: "語", english: "word", detail: "physical", isDefault: false,
                               englishDetail: "physical", preview: preview, descriptionJa: "説明", descriptionEn: "")
        XCTAssertEqual(word.effect(language: "ja"), "説明")
        XCTAssertEqual(word.effect(language: "en"), "Preview")
    }

    func testAssetDescriptionsAppearForCategoryAndRelationInBothLanguages() throws {
        let bootstrap = try Bootstrap()
        let ground = try XCTUnwrap(bootstrap.saijiki.first { $0.id == "ji" })
        let paper = try XCTUnwrap(ground.words.first { $0.japanese == "紙" })
        XCTAssertEqual(paper.effect(language: "ja"), "地を無地の紙にする。細かな繊維の点がうっすら見える。")
        XCTAssertEqual(paper.effect(language: "en"), "Makes the ground plain paper, with faint specks of fiber.")
        let relations = try XCTUnwrap(bootstrap.saijiki.first { $0.id == "aida" })
        XCTAssertEqual(relations.words.map(\.japanese), ["鏡写し"])
        XCTAssertEqual(relations.words.first?.english, "mirrored")

        let appleRoot = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let asset = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: appleRoot.appendingPathComponent("Sources/InkuUI/Resources/saijiki.json"))) as? [String: Any])
        let categories = try XCTUnwrap(asset["categories"] as? [[String: Any]])
        var checked = 0
        for category in categories {
            let id = try XCTUnwrap(category["key"] as? String)
            let actualCategory = try XCTUnwrap(bootstrap.saijiki.first { $0.id == id })
            for entry in try XCTUnwrap(category["words"] as? [[String: Any]]) where entry["display"] as? Bool == true {
                let ja = try XCTUnwrap(entry["surface_ja"] as? String)
                let description = try XCTUnwrap(entry["description"] as? [String: String])
                let word = try XCTUnwrap(actualCategory.words.first { $0.japanese == ja })
                XCTAssertEqual(word.effect(language: "ja"), description["ja"])
                XCTAssertEqual(word.effect(language: "en"), description["en"])
                checked += 1
            }
        }
        XCTAssertEqual(checked, 82)
        let entries = try XCTUnwrap(asset["relations"] as? [[String: Any]])
        for entry in entries {
            let ja = try XCTUnwrap(entry["surface_ja"] as? String)
            let description = try XCTUnwrap(entry["description"] as? [String: String])
            let word = try XCTUnwrap(relations.words.first { $0.japanese == ja })
            XCTAssertEqual(word.effect(language: "ja"), description["ja"])
            XCTAssertEqual(word.effect(language: "en"), description["en"])
        }
        XCTAssertEqual(entries.count, 1)
    }
}
