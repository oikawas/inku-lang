import Foundation
import InkuExport

/// Web `last-export.ts`: the form a single work was last exported in, kept on this device only, so that the export
/// menu can offer it again. It is remembered once the file is saved, never on a cancel or a failure.
enum LastExport: Equatable {
    case png(template: String), svg(profile: String), card, animation, ddl, wav, workpack

    static let key = "inku.export.last.v1"
    static let svgProfiles = ["display", "editable", "compat", "live"]
    private static let plain: [(form: String, last: LastExport, action: String)] = [
        ("card", .card, "export-format:shareCard"), ("animation", .animation, "export-line-animation"),
        ("ddl", .ddl, "export-format:ddl"), ("wav", .wav, "export-wav"), ("workpack", .workpack, "export-workpack"),
    ]

    /// The kept text; anything this app does not know is as if nothing were kept.
    init?(json: String) {
        guard let value = try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any],
              let form = value["form"] as? String else { return nil }
        switch form {
        case "png":
            guard let template = value["template"] as? String else { return nil }
            self = .png(template: template)
        case "svg":
            guard let profile = value["profile"] as? String, Self.svgProfiles.contains(profile) else { return nil }
            self = .svg(profile: profile)
        default:
            guard let last = Self.plain.first(where: { $0.form == form })?.last else { return nil }
            self = last
        }
    }

    /// The form an export menu's action makes; nil for an action that makes none of them.
    init?(action: String) {
        if action.hasPrefix("export-png:") {
            let parts = Self.pngParts(action)
            guard parts.count == 2 else { return nil }
            self = .png(template: String(parts[1]))
        } else if action.hasPrefix("export-svg:") {
            let profile = String(action.dropFirst("export-svg:".count))
            guard Self.svgProfiles.contains(profile) else { return nil }
            self = .svg(profile: profile)
        } else {
            guard let last = Self.plain.first(where: { $0.action == action })?.last else { return nil }
            self = last
        }
    }

    var json: String {
        let value = switch self {
        case .png(let template): ["form": "png", "template": template]
        case .svg(let profile): ["form": "svg", "profile": profile]
        default: ["form": Self.plain.first { $0.last == self }?.form ?? ""]
        }
        return (try? JSONEncoder().encode(value)).map { String(decoding: $0, as: UTF8.self) } ?? ""
    }

    func remember(in defaults: UserDefaults = .standard) { defaults.set(json, forKey: Self.key) }

    /// The menu action that makes this form again; nil when its PNG size has left the settings.
    func action(templates: [ExportTemplate]) -> String? {
        switch self {
        case .png(let template): templates.first { $0.id == template }.map(Self.pngAction)
        case .svg(let profile): "export-svg:" + profile
        default: Self.plain.first { $0.last == self }?.action
        }
    }

    /// "export-png:<height>:<template id>": two sizes may share a height.
    static func pngAction(_ template: ExportTemplate) -> String { "export-png:\(template.pixelHeight):\(template.id)" }

    static func pngHeight(_ action: String) -> Int? {
        guard action.hasPrefix("export-png:") else { return nil }
        return pngParts(action).first.flatMap { Int($0) }.flatMap { (64...12000).contains($0) ? $0 : nil }
    }

    private static func pngParts(_ action: String) -> [Substring] {
        action.dropFirst("export-png:".count).split(separator: ":", maxSplits: 1)
    }

    @MainActor func name(templates: [ExportTemplate], display: DisplaySettings) -> String {
        switch self {
        case .png(let template):
            // A size saved without a name of its own is already called "PNG 2160px".
            let name = templates.first { $0.id == template }?.name ?? ""
            return name.hasPrefix("PNG") ? name : "PNG " + name
        case .svg(let profile):
            return "SVG " + display.webCopy("svgExport" + profile.capitalized + "Name", profile)
        case .card: return display.webCopy("historyCardExport", "共有カード")
        case .animation: return display.webCopy("savedWorkExportLayerAnimation", "行ごとのアニメーション")
        case .ddl: return display.webCopy("savedWorkExportDdl", "DDL（プラグイン定義付き）")
        case .wav: return display.webCopy("onpuExportWav", "音譜（ループする WAV）")
        case .workpack: return display.webCopy("savedWorkExportWorkPack", "作品パックに書き出す")
        }
    }
}
