import Foundation
import XCTest

final class LocalizationKeyTests: XCTestCase {
    func testLocalizationsMatchProductReferences() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        let localization = root.appendingPathComponent("apple/Sources/InkuUI/Resources/Localization")
        func entries(_ language: String) throws -> [String: String] {
            let data = try Data(contentsOf: localization.appendingPathComponent("\(language).lproj/Localizable.strings"))
            return try XCTUnwrap(PropertyListSerialization.propertyList(from: data, format: nil) as? [String: String])
        }
        let ja = try entries("ja"), en = try entries("en")
        XCTAssertEqual(Set(ja.keys), Set(en.keys))

        let manager = FileManager.default
        func files(_ relative: String, accepting: (URL) -> Bool) throws -> [URL] {
            let directory = root.appendingPathComponent(relative)
            let iterator = try XCTUnwrap(manager.enumerator(at: directory, includingPropertiesForKeys: nil))
            return iterator.compactMap { $0 as? URL }.filter(accepting)
        }
        let ui = try files("apple/Sources/InkuUI") { $0.pathExtension == "swift" }
        let packages = try files("apple/Packages") { $0.path.contains("/Sources/") && $0.pathExtension == "swift" }
        let core = try files("core/crates") { ["json", "rs"].contains($0.pathExtension) }
        let resources = try manager.contentsOfDirectory(at: root.appendingPathComponent("apple/Sources/InkuUI/Resources"),
                                                        includingPropertiesForKeys: nil).filter { $0.pathExtension == "json" }
        let swift = try (ui + packages).map { try String(contentsOf: $0, encoding: .utf8) }.joined(separator: "\n")
        let sources = try swift + (core + resources).map { try String(contentsOf: $0, encoding: .utf8) }.joined(separator: "\n")
        let sourceBytes = Data(sources.utf8)
        func contains(_ value: String) -> Bool { sourceBytes.range(of: Data(value.utf8)) != nil }
        let format = try NSRegularExpression(pattern: #"%(?:\d+\$)?[-+0-9.]*[@a-zA-Z]"#)
        for key in ja.keys {
            if contains(key) { continue }
            let marker = "\u{1}"
            let parts = format.stringByReplacingMatches(in: key, range: NSRange(key.startIndex..., in: key), withTemplate: marker)
                .components(separatedBy: marker).filter { !$0.isEmpty }
            XCTAssertTrue(key.contains("%") && !parts.isEmpty && parts.allSatisfy(contains), "Unused localization: \(key)")
        }
        let direct = try NSRegularExpression(pattern: #"\.(?:localized|localizedFormat)\(\s*"((?:\\.|[^"\\])*)""#)
        for match in direct.matches(in: swift, range: NSRange(swift.startIndex..., in: swift)) {
            guard let range = Range(match.range(at: 1), in: swift) else { continue }
            let raw = "[\"" + swift[range] + "\"]"
            guard let values = try? JSONSerialization.jsonObject(with: Data(raw.utf8)) as? [String], let key = values.first else { continue }
            XCTAssertNotNil(ja[key], "Missing Japanese localization: \(key)")
            XCTAssertNotNil(en[key], "Missing English localization: \(key)")
        }
    }
}
