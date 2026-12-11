import Foundation
#if os(macOS)
import AppKit
#endif

/// The user help (docs/help, published under the GitHub Pages site): the macOS page in the display language.
/// Web `web/src/lib/help.ts` `helpUrl`: pages exist in Japanese and English; any other display language opens
/// the English one. The rail's Help button, the Help menu and the About window open it in the default browser.
enum UserHelp {
    static let languages = ["ja", "en"]

    static func macOSURL(language: String) -> URL {
        let page = languages.contains(language) ? language : "en"
        return URL(string: "https://oikawas.github.io/inku-lang/help/\(page)/macos.html")!
    }

    #if os(macOS)
    @MainActor static func open(language: String) {
        NSWorkspace.shared.open(macOSURL(language: language))
    }
    #endif
}
