import InkuHost
import InkuPersistence
import SwiftUI
import XCTest
@testable import InkuUI

final class InstructionSectionsTests: XCTestCase {
    private func found(_ description: String, _ ddl: String) -> [String] {
        InstructionSections(description: description, ddl: ddl).phrases.map { "\(description[$0.range])>\($0.section)" }
    }

    func testTheWordsOfATitleOpenItsSection() {
        let ddl = "画面比 1:1。\n\n「丘の家」\n中央に四角を置く。\n\n「細い道」\n下に線を引く。\n\n「」\n背景を白で埋める。"
        XCTAssertEqual(InstructionSections(description: "", ddl: ddl).names, ["丘の家", "細い道"])
        XCTAssertEqual(found("細い道の先に、丘の家がある。", ddl), ["細い道>細い道", "丘の家>丘の家"])
    }

    func testNumberedTitlesTakeTheirPlacesInTurn() {
        let ddl = "「月」\n円を置く。\n\n「月2」\n円を置く。"
        let description = "山の月と、水の月。"
        let phrases = InstructionSections(description: description, ddl: ddl).phrases
        XCTAssertEqual(phrases.map(\.section), ["月", "月2"])
        XCTAssertEqual(phrases.map { description.distance(from: description.startIndex, to: $0.range.lowerBound) }, [2, 7])
        // One place only: it opens the first of the two.
        XCTAssertEqual(found("山の月。", ddl), ["月>月"])
        // The first of the two has no section of its own.
        XCTAssertEqual(found("山の月。", "「月2」\n円を置く。"), ["月>月2"])
        // A number the author wrote is not dropped.
        XCTAssertEqual(found("箱2 と箱", "「箱2」\n四角を置く。"), ["箱2>箱2"])
    }

    func testALongerTitleKeepsItsWordsFromAShorterOne() {
        let ddl = "「月」\n円を置く。\n\n「三日月」\n三日月を置く。"
        XCTAssertEqual(found("三日月のそばの月", ddl), ["三日月>三日月", "月>月"])
        XCTAssertEqual(found("三日月", ddl), ["三日月>三日月"])
    }

    func testEnglishTitlesMatchWholeWords() {
        let ddl = "\"sun\"\nplace one circle.\n\n\"a small boat\"\nplace one square.\n\n\"sun2\"\nplace one circle."
        XCTAssertEqual(found("Sunset, a small boat, the Sun and its sun.", ddl), ["a small boat>a small boat", "Sun>sun", "sun>sun2"])
        XCTAssertEqual(found("Sunset over sunflowers", ddl), [])
    }

    func testTitlesThatAreNotInTheWordsHaveNoPhrase() {
        XCTAssertEqual(found("静かな朝", "「物1」\n円を置く。"), [])
        XCTAssertEqual(found("静かな朝", "中央に円を置く。"), [])
        XCTAssertEqual(found("", "「月」\n円を置く。"), [])
    }
}

@MainActor final class PhoneInstructionTextTests: XCTestCase {
    private func text(_ ddl: String) throws -> (PhoneInstructionText, Bootstrap) {
        let bootstrap = try Bootstrap()
        return (PhoneInstructionText(ddl: ddl, highlighter: DdlHighlighter(saijiki: bootstrap.saijiki),
                                     table: SaijikiWordTable(saijiki: bootstrap.saijiki)), bootstrap)
    }

    private func links(_ content: PhoneInstructionText, row: Int) -> [(String, PhoneSaijikiWord)] {
        let text = content.rows[row].text
        return text.runs.compactMap { run in run.link.flatMap(content.word(for:)).map { (String(text[run.range].characters), $0) } }
    }

    func testRowsKeepEveryLineAndTheirSections() throws {
        let ddl = "背景を白で埋める。\r\n\r\n「丘」\r\n中央に円を置く。\r\n\r\n「」\r\n線を引く。\n\n\"\"\n"
        let (content, _) = try text(ddl)
        XCTAssertEqual(content.rows.map { String($0.text.characters) }, ["背景を白で埋める。", "丘", "中央に円を置く。", "線を引く。"])
        XCTAssertEqual(content.rows.map(\.title), [nil, "丘", nil, nil])
        XCTAssertEqual(content.rows.map(\.section), [0, 1, 1, 2])
        XCTAssertEqual(content.rows.map(\.startsSection), [false, true, false, true])
        XCTAssertEqual(content.heading("丘")?.id, 2)
        XCTAssertNil(content.heading("海"))
        XCTAssertNil(content.heading(nil))
    }

    func testInstructionsWithoutTitlesOpenAtTheirHead() throws {
        let (content, _) = try text("背景を白で埋める。\n中央に円を置く。")
        XCTAssertEqual(content.rows.count, 2)
        XCTAssertTrue(content.rows.allSatisfy { $0.title == nil && !$0.startsSection && $0.section == 0 })
        XCTAssertNil(content.heading("円"))
        XCTAssertTrue(try text("").0.rows.isEmpty)
    }

    func testAColouredWordOpensItsOwnExplanation() throws {
        let (content, bootstrap) = try text("円を置く。\nplace one Circle.")
        let words = Dictionary(bootstrap.saijiki.flatMap(\.words).map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        for (row, surface, language) in [(0, "円", "ja"), (1, "Circle", "en")] {
            let link = try XCTUnwrap(links(content, row: row).first { $0.0 == surface }?.1)
            guard case .builtin(let id) = link.selection else { return XCTFail("not a built-in word") }
            XCTAssertEqual(words[id]?.japanese, "円")
            XCTAssertEqual(link.language, language)
            XCTAssertFalse(try XCTUnwrap(words[id]).effect(language: language).isEmpty)
        }
        XCTAssertNil(content.word(for: try XCTUnwrap(URL(string: "https://0"))))
        XCTAssertNil(content.word(for: try XCTUnwrap(URL(string: "inku-word://999"))))
    }

    func testEveryWordOfTheSaijikiIsFoundInItsCategory() throws {
        let bootstrap = try Bootstrap()
        let table = SaijikiWordTable(saijiki: bootstrap.saijiki)
        for category in bootstrap.saijiki {
            let token = DdlTokenClass(categoryKey: category.id)
            for word in category.words {
                for surface in [word.japanese, word.english].compactMap({ $0 }) where !surface.isEmpty {
                    guard case .builtin(let id) = table.word(surface, token: token)?.selection else { XCTFail(word.id); continue }
                    let found = try XCTUnwrap(bootstrap.saijiki.flatMap(\.words).first { $0.id == id })
                    XCTAssertTrue([found.japanese, found.english].contains(surface), "\(word.id) \(id)")
                    XCTAssertTrue(bootstrap.saijiki.contains { DdlTokenClass(categoryKey: $0.id) == token && $0.words.contains { $0.id == id } }, word.id)
                }
            }
        }
    }

    func testNumbersStandBack() throws {
        let (content, _) = try text("横0.25、縦0.5。")
        let text = content.rows[0].text
        let faint = text.runs.filter { $0.foregroundColor == .secondary }.map { String(text[$0.range].characters) }
        XCTAssertEqual(faint, ["0.25", "0.5"])
    }
}

#if os(macOS)
import AppKit

/// The two pages laid out in a window of an iPhone's width, at the text sizes the settings offer and the largest.
@MainActor final class PhoneReadingPageLayoutTests: XCTestCase {
    private func makeModel() async throws -> AppModel {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-reading-\(UUID())")
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        let model = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"))
        await model.initialize()
        return model
    }

    private func host<V: View>(_ view: V) -> (NSWindow, NSHostingView<V>) {
        _ = NSApplication.shared
        let size = NSRect(x: 0, y: 0, width: 393, height: 760)
        let window = NSWindow(contentRect: size, styleMask: [.borderless], backing: .buffered, defer: false)
        let host = NSHostingView(rootView: view)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        return (window, host)
    }

    private func scrollView(_ view: NSView) -> NSScrollView? {
        (view as? NSScrollView) ?? view.subviews.lazy.compactMap { self.scrollView($0) }.first
    }

    private func settle(_ host: NSView) async throws {
        for _ in 0..<12 {
            try await Task.sleep(for: .milliseconds(50))
            host.layoutSubtreeIfNeeded()
        }
    }

    private static let sections = 12
    private static var longInstructions: String {
        (1...sections).map { section in
            "「節の名\(Character(UnicodeScalar(0x3041 + section)!))」\n" + (1...6).map {
                "横0.\($0)25〜0.\($0)75、縦0.1〜0.9に、青い細い線を\($0)本、左から右へゆっくりと引く。"
            }.joined(separator: "\n")
        }.joined(separator: "\n\n")
    }

    func testALongTextWrapsAndOpensAtItsSectionAtEveryTextSize() async throws {
        let model = try await makeModel()
        let ddl = Self.longInstructions
        XCTAssertGreaterThan(ddl.components(separatedBy: "\n").count, 80)
        let work = SavedWork(id: "example", at: 1, input: "", score: "{}", svg: "", ddl: ddl)
        let names = InstructionSections(description: "", ddl: ddl).names
        var lastHeight: CGFloat = 0
        for scale in [1, 2, 4] {
            model.display.preferences.textSizeStep = scale
            var offsets: [CGFloat] = []
            for section in [nil, names[5], names[9]] {
                let (window, host) = host(PhoneInstructionsView(model: model, work: work, section: section, onClose: {}))
                try await settle(host)
                let scroll = try XCTUnwrap(scrollView(host))
                let document = try XCTUnwrap(scroll.documentView)
                XCTAssertEqual(document.frame.width, scroll.contentView.bounds.width, accuracy: 1, "\(scale)")
                XCTAssertGreaterThan(document.frame.height, scroll.contentView.bounds.height * 3)
                if section == nil {
                    // Larger text makes the page taller; it is not cut to fit.
                    XCTAssertGreaterThan(document.frame.height, lastHeight)
                    lastHeight = document.frame.height
                }
                offsets.append(scroll.contentView.bounds.minY)
                window.contentView = nil
            }
            XCTAssertEqual(offsets[0], 0, accuracy: 1)
            XCTAssertGreaterThan(offsets[1], 500, "\(scale)")
            XCTAssertGreaterThan(offsets[2], offsets[1] + 500, "\(scale)")
        }
    }
}
#endif
