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
