import XCTest
@testable import InkuUI

#if os(macOS)
import AppKit
import SwiftUI

@MainActor final class SaijikiPhonePreviewHeightTests: XCTestCase {
    func testLongPreviewTextScrollsAtTheLimit() throws {
        _ = NSApplication.shared
        let content = SaijikiPhonePreviewTextContainer {
            Text(String(repeating: "A very long reference note. ", count: 100))
                .fixedSize(horizontal: false, vertical: true)
        }.frame(width: 200, height: 246)
        let host = NSHostingView(rootView: content)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 200, height: 246),
                              styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        func find(_ view: NSView) -> NSScrollView? {
            if let scroll = view as? NSScrollView { return scroll }
            for subview in view.subviews { if let result = find(subview) { return result } }
            return nil
        }
        let scroll = try XCTUnwrap(find(host))
        let document = try XCTUnwrap(scroll.documentView)
        XCTAssertGreaterThan(document.frame.height, scroll.contentView.bounds.height)
        scroll.contentView.scroll(to: NSPoint(x: 0, y: 50))
        scroll.reflectScrolledClipView(scroll.contentView)
        XCTAssertGreaterThan(scroll.contentView.bounds.origin.y, 0)
    }

    func testPhonePreviewsFitBuiltinWordsAtBothTextSizes() async throws {
        _ = NSApplication.shared
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-preview-height-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let model = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"))
        await model.initialize()
        let words = model.saijiki.flatMap(\.words)
        XCTAssertFalse(words.isEmpty)
        for name in ["circle", "hatch"] { XCTAssertTrue(words.contains { $0.english == name }, name) }
        for language in ["ja", "en"] {
            model.display.preferences.language = language
            for factor in [1.0, 1.1] {
                let pick = SaijikiPick()
                let view = SaijikiView(model: model, onInsertWord: nil, wordLanguage: language, inline: true,
                                       pick: pick, phonePart: .header)
                func renderedHeight<V: View>(_ content: V, width: CGFloat) throws -> CGFloat {
                    let preview = content
                        .environment(\.inkuPhoneLayout, true)
                        .environment(\.inkuTextScale, InkuTypography.phoneTextScale * factor)
                        .frame(width: width)
                    let renderer = ImageRenderer(content: preview)
                    renderer.scale = 1
                    return CGFloat(try XCTUnwrap(renderer.cgImage).height)
                }
                let minimum: CGFloat = 108 * factor
                let imageSide = min(120, minimum - 24)
                let textWidth = 353 - 20 - 24 - imageSide - 10
                let placeholder = try renderedHeight(view, width: 353)
                let headerChrome = placeholder - minimum
                var over: [String] = []
                var highest: (String, CGFloat) = ("", 0)
                for word in words {
                    let selected = SaijikiView.Selection.builtin(word.id)
                    pick.selection = selected
                    let actual = try renderedHeight(view, width: 353) - headerChrome
                    let natural = max(minimum, try renderedHeight(view.phonePreviewText(for: selected), width: textWidth) + 24)
                    if natural > highest.1 { highest = (word.id, natural) }
                    if language == "en" && natural > minimum * 2 {
                        print("PHONE_PREVIEW_MEASURE \(factor) \(word.id) \(natural) \(natural / 108) \(natural / minimum)")
                    }
                    XCTAssertGreaterThanOrEqual(actual + 2, minimum, word.id)
                    let maximum = minimum * SaijikiView.phonePreviewHeightLimit
                    XCTAssertLessThanOrEqual(actual, maximum + 2, word.id)
                    XCTAssertLessThanOrEqual(natural, maximum, "\(language) \(factor) \(word.id)")
                    XCTAssertEqual(actual, min(natural, maximum), accuracy: 3, "\(language) \(factor) \(word.id)")
                    if natural > maximum { over.append(word.id) }
                    else { XCTAssertGreaterThanOrEqual(actual + 2, natural, "\(language) \(factor) \(word.id)") }
                }
                print("PHONE_PREVIEW_OVER_LIMIT \(language) \(factor): \(over.joined(separator: ", "))")
                print("PHONE_PREVIEW_MAX \(language) \(factor): \(highest.0) \(highest.1) \(highest.1 / 108) \(highest.1 / minimum)")
                if language == "en" {
                    for name in ["circle", "hatch"] {
                        let word = try XCTUnwrap(words.first { $0.english == name })
                        XCTAssertFalse(over.contains(word.id), "\(factor) \(name)")
                    }
                }
            }
        }
    }
}
#endif
