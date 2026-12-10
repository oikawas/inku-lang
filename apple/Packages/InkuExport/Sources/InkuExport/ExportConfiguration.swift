import Foundation
import InkuHost

/// Local UI defaults are separate from saved artwork and captured export options.
public struct ExportConfiguration: Codable, Sendable, Equatable {
    public var options: ExportOptions
    public var resolution: Int
    public var customHeight: Int
    public var destinationBookmark: Data?
    public var destinationName: String?
    public init(options: ExportOptions = .init(), resolution: Int = 1080, customHeight: Int = 720) {
        self.options = options; self.resolution = resolution; self.customHeight = customHeight
    }
    enum CodingKeys: String, CodingKey { case options, resolution, customHeight, destinationBookmark, destinationName }
    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        self.init(options: try values.decodeIfPresent(ExportOptions.self, forKey: .options) ?? .init(),
                  resolution: try values.decodeIfPresent(Int.self, forKey: .resolution) ?? 1080,
                  customHeight: try values.decodeIfPresent(Int.self, forKey: .customHeight) ?? 720)
        destinationBookmark = try values.decodeIfPresent(Data.self, forKey: .destinationBookmark)
        destinationName = try values.decodeIfPresent(String.self, forKey: .destinationName)
        self = normalized()
    }
    public func normalized() -> Self {
        var value = self
        value.options = value.options.normalized()
        let limits = PipelineDefaults.settings["limits"]["export_templates"]["y_px"]
        let minimum = Int(limits["min"].number!)!, maximum = Int(limits["max"].number!)!
        if value.resolution != 0, !(minimum...maximum).contains(value.resolution) { value.resolution = 1080 }
        value.customHeight = min(maximum, max(minimum, value.customHeight))
        value.options.pixelHeight = value.resolution == 0 ? value.customHeight : value.resolution
        if (value.destinationBookmark?.count ?? 0) > 65_536 { value.destinationBookmark = nil; value.destinationName = nil }
        return value
    }
}

public struct ExportTemplate: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var name: String
    public var description: String
    public var pixelHeight: Int
    public init(id: String = UUID().uuidString, name: String = "PNG", description: String = "", pixelHeight: Int = 1080) {
        self.id = id; self.name = name; self.description = description; self.pixelHeight = pixelHeight
    }
    enum CodingKeys: String, CodingKey { case id, name, description; case pixelHeight = "y_px" }
    /// Web `isAutoPngDescription`: the description a PNG template has when nobody wrote one. Core's shared
    /// defaults store it as Japanese "PNG / Y軸 <n>px", so a text of that shape (or its English form) whose number
    /// is the template's own height is read as the automatic description, as is an empty one; anything else is words
    /// the user wrote.
    public static func isAutoPNGDescription(_ description: String, pixelHeight: Int) -> Bool {
        let text = description.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty { return true }
        guard let match = text.wholeMatch(of: /PNG \/ (?:Y軸|Y-axis) ([0-9]+)px/) else { return false }
        return Int(match.1) == pixelHeight
    }
    /// Web `pngTemplateDescription`: an automatic description is written by `describe` in the reader's language.
    public func pngDescription(_ describe: (Int) -> String) -> String {
        Self.isAutoPNGDescription(description, pixelHeight: pixelHeight) ? describe(pixelHeight) : description
    }
    /// Web `patchExportTemplate`: an edit that changes the height and leaves an automatic description alone clears
    /// the description, so it does not keep naming the old height.
    public func edited(to next: Self) -> Self {
        var result = next
        if next.pixelHeight != pixelHeight, next.description == description,
           Self.isAutoPNGDescription(description, pixelHeight: pixelHeight) { result.description = "" }
        return result
    }
    public static var defaults: [Self] {
        guard let templates = try? JSONDecoder().decode([Self].self, from: PipelineDefaults.settings["export_templates"].data) else {
            preconditionFailure("Core export template defaults unavailable")
        }
        return templates
    }
    public static func normalized(_ templates: [Self]?) -> [Self] {
        let items = templates.flatMap { try? ExactJSON(data: JSONEncoder().encode($0)) } ?? .null
        return normalizedRaw(items)
    }
    public static func normalizedRaw(_ items: ExactJSON) -> [Self] {
        guard let answer = try? PipelineDefaults.call(.object(["action": .string("normalize_export_templates"), "mode": .string("round"), "items": items])),
              let result = try? JSONDecoder().decode([Self].self, from: answer["items"].data) else {
            preconditionFailure("Core export template normalization unavailable")
        }
        return result
    }
}
