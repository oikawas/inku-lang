import Foundation
import InkuCore
import InkuHost
import InkuPersistence

/// The Web's exhibition (`web/src/exhibit-page`) as the app carries it: one folder served from the root of an app-only
/// origin, holding the page, the registered 3D viewer that makes its shapes (`experimental/ddl-3d/<build>/`) and the
/// Onpu synthesizer that plays it (`onpu/<hash>/`). It is made at build time and never committed
/// (`apple/scripts/sync-exhibit.py`, which the app builds run); the app only connects it.
public enum ExhibitInstallation {
    public static let scheme = "inku-exhibit"
    public static let host = "page"
    /// Sent with every file, so that a worker is kept in as the page is (`index.html` says the same of the page).
    public static let contentSecurityPolicy = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; "
        + "style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; connect-src 'self'; worker-src 'self'"

    public struct Registered: Sendable, Equatable {
        public let root: URL
        /// The page's notices name it by what it was made from.
        public let pageVersion: String
        /// The Web's `viewerUrl` build.
        public let viewerBuild: String
        /// `onpu/<hash>`.
        public let onpuDirectory: String
    }

    /// The exhibition in a folder made by `sync-exhibit.py`, nil when any part of it is missing.
    public static func registration(in root: URL) -> Registered? {
        guard let data = try? Data(contentsOf: root.appendingPathComponent("exhibit.json")),
              let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let source = object["sourceHash"] as? String, source.count >= 8,
              let viewer = (object["viewer"] as? [String: Any])?["url"] as? String,
              let onpu = (object["onpu"] as? [String: Any])?["directory"] as? String else { return nil }
        let prefix = "/experimental/ddl-3d/", suffix = "/index.html"
        guard viewer.hasPrefix(prefix), viewer.hasSuffix(suffix), viewer.count > prefix.count + suffix.count else { return nil }
        let build = String(viewer.dropFirst(prefix.count).dropLast(suffix.count))
        guard !build.contains("/"), !build.hasPrefix("."), onpu.hasPrefix("onpu/"), !onpu.contains("..") else { return nil }
        for file in ["index.html", "experimental/ddl-3d/\(build)/index.html", "\(onpu)/inku_onpu.wasm"]
        where !FileManager.default.fileExists(atPath: root.appendingPathComponent(file).path) { return nil }
        return Registered(root: root, pageVersion: String(source.prefix(8)), viewerBuild: build, onpuDirectory: onpu)
    }

    /// Nil in an app built without the copy (a plain `swift build`), which then offers no exhibition.
    public static let registered: Registered? = Bundle.module.url(forResource: "exhibit", withExtension: nil)
        .flatMap(registration(in:))

    static var available: Bool { registered != nil }
}

/// What `window.inkuExhibit.open` is given (`web/src/exhibit-page/host.ts`): the saved work as the Web's exhibition
/// receives it, and the app's language, text size and tooltips.
enum ExhibitInput {
    static func json(work: SavedWork, language: String, textScale: Double, tooltips: Bool,
                     settings: [String: String]) throws -> String {
        // The Web's drawing result: the snapshot's fields, and the saved picture.
        let snapshot = try Ddl3DInput.snapshot(work)
        func text(_ value: String) -> String { ExactJSON.string(value).text }
        let result = snapshot.dropLast() + ",\"svg\":" + text(work.svg) + "}"
        let choices = ExactJSON.object(settings.mapValues(ExactJSON.string)).text
        return "{\"work\":{\"id\":" + text(work.id) + ",\"title\":" + text(work.title ?? "")
            + ",\"description\":" + text(work.effectiveSourceText) + ",\"result\":" + result + "}"
            + ",\"language\":" + text(language == "en" ? "en" : "ja")
            + ",\"textScale\":\(textScale.isFinite && textScale > 0 ? textScale : 1)"
            + ",\"tooltips\":\(tooltips),\"settings\":" + choices + "}"
    }
}

/// The exhibition's own choices (how it is shown, its backdrop, style, performance and opening words). The page says
/// what they are; the app keeps them as they are and hands them back.
struct ExhibitSettings {
    static let key = "exhibit.settings"
    var defaults: UserDefaults = .standard

    var values: [String: String] { defaults.dictionary(forKey: Self.key) as? [String: String] ?? [:] }
    func keep(_ values: [String: String]) { defaults.set(values, forKey: Self.key) }
}

/// The notices files of the bundled exhibition, which the builds of its parts write, and the entries the license list
/// in About inku shows for them. They are read from the copy when the list opens and are not in the reviewed notices
/// snapshot, so a new drawing version changes no committed file. `apple/scripts/build-macos-notices.py`
/// (`exhibition`) derives the same entries for the Release attachment.
public struct ExhibitNotices: Equatable, Sendable {
    public static let source = "https://github.com/oikawas/inku-lang"
    private static let heading = try! NSRegularExpression(pattern: #"^===== (.+?) \((.+)\) / .+ =====$"#, options: .anchorsMatchLines)
    private static let identifier = try! NSRegularExpression(pattern: #"[A-Za-z0-9.\-]+"#)

    public let name: String
    public let version: String
    /// Every license its headings name, with inku's own MIT, sorted and joined.
    public let license: String
    /// How many components its headings (`===== <name> (<license>) / <file> =====`) name.
    public let componentCount: Int
    public let note: String
    /// The whole file, `\r\n` read as `\n` and the outer white space trimmed to one final line end, as in the snapshot.
    public let text: String

    /// The entries of the parts whose notices can be read: all three in a built app.
    public static func all(_ registration: ExhibitInstallation.Registered) -> [ExhibitNotices] {
        let build = registration.viewerBuild, onpu = registration.onpuDirectory
        return [
            ExhibitNotices(name: "inku exhibition page", version: registration.pageVersion, folder: registration.root) {
                "The Web's exhibition (web/src/exhibit-page), built with the app (its own notices file, covering the "
                    + "\($0) packages in its scripts)."
            },
            ExhibitNotices(name: "inku DDL 3D viewer (experiment)", version: build,
                           folder: registration.root.appendingPathComponent("experimental/ddl-3d/\(build)")) {
                "Built from experiments/ddl-3d in this repository and bundled unchanged from web/static/experimental/ddl-3d/\(build)/ "
                    + "(its own notices file, covering the viewer and the \($0) components its build collected)."
            },
            ExhibitNotices(name: "inku Onpu synthesizer", version: String(onpu.dropFirst("onpu/".count)),
                           folder: registration.root.appendingPathComponent(onpu)) {
                "Bundled unchanged from web/static/\(onpu)/ (its own notices file, covering the \($0) crates linked into it)."
            },
        ].compactMap { $0 }
    }

    private init?(name: String, version: String, folder: URL, note: (Int) -> String) {
        guard let data = try? Data(contentsOf: folder.appendingPathComponent("THIRD_PARTY_NOTICES.txt")) else { return nil }
        let text = String(decoding: data, as: UTF8.self).replacingOccurrences(of: "\r\n", with: "\n")
            .trimmingCharacters(in: .whitespacesAndNewlines) + "\n"
        let whole = text as NSString
        var names = Set<String>(), identifiers: Set<String> = ["MIT"]
        for heading in Self.heading.matches(in: text, range: NSRange(location: 0, length: whole.length)) {
            names.insert(whole.substring(with: heading.range(at: 1)))
            let expression = whole.substring(with: heading.range(at: 2)) as NSString
            for token in Self.identifier.matches(in: expression as String, range: NSRange(location: 0, length: expression.length)) {
                let identifier = expression.substring(with: token.range)
                if !["AND", "OR", "WITH"].contains(identifier) { identifiers.insert(identifier) }
            }
        }
        self.name = name; self.version = version
        license = identifiers.sorted().joined(separator: ", ")
        componentCount = names.count
        self.note = note(names.count)
        self.text = text
    }
}
