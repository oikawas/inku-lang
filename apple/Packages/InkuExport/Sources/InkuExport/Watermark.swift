import Foundation
import InkuCore
import InkuHost
import InkuPersistence

public struct WatermarkOptions: Codable, Sendable, Equatable {
    public var enabled = true
    public var includeRenderHash = true
    public var includeWorkId = false
    public var includeCreatedAt = false
    public var includeExportKind = false
    public var author = ""
    public var visible = false

    public init(
        enabled: Bool = true,
        includeRenderHash: Bool = true,
        includeWorkId: Bool = false,
        includeCreatedAt: Bool = false,
        includeExportKind: Bool = false,
        author: String = "",
        visible: Bool = false
    ) {
        self.enabled = enabled
        self.includeRenderHash = includeRenderHash
        self.includeWorkId = includeWorkId
        self.includeCreatedAt = includeCreatedAt
        self.includeExportKind = includeExportKind
        self.author = author
        self.visible = visible
    }

    enum CodingKeys: String, CodingKey {
        case enabled, includeRenderHash, includeWorkId, includeCreatedAt, includeExportKind, author, visible
    }

    public init(from decoder: Decoder) throws {
        self.init()
        let values = try decoder.container(keyedBy: CodingKeys.self)
        enabled = try values.decodeIfPresent(Bool.self, forKey: .enabled) ?? enabled
        includeRenderHash = try values.decodeIfPresent(Bool.self, forKey: .includeRenderHash) ?? includeRenderHash
        includeWorkId = try values.decodeIfPresent(Bool.self, forKey: .includeWorkId) ?? includeWorkId
        includeCreatedAt = try values.decodeIfPresent(Bool.self, forKey: .includeCreatedAt) ?? includeCreatedAt
        includeExportKind = try values.decodeIfPresent(Bool.self, forKey: .includeExportKind) ?? includeExportKind
        author = try values.decodeIfPresent(String.self, forKey: .author) ?? author
        visible = try values.decodeIfPresent(Bool.self, forKey: .visible) ?? visible
        self = normalized()
    }

    public func normalized() -> Self {
        var value = self
        value.author = String(value.author.prefix(120))
        return value
    }

    func coreJSON() -> ExactJSON {
        .object([
            "enabled": .bool(enabled),
            "include_render_hash": .bool(includeRenderHash),
            "include_work_id": .bool(includeWorkId),
            "include_created_at": .bool(includeCreatedAt),
            "include_export_kind": .bool(includeExportKind),
            "author": .string(author.trimmingCharacters(in: .whitespacesAndNewlines)),
            "visible": .bool(visible),
        ])
    }
}

public enum WatermarkCore {
    private static func contextJSON(work: SavedWork?, exportKind: String) -> ExactJSON {
        var fields: [String: ExactJSON] = ["export_kind": .string(exportKind)]
        if let work {
            if let hash = work.renderHash, !hash.isEmpty {
                fields["render_hash"] = .string(hash)
            }
            if !work.id.isEmpty {
                fields["work_id"] = .string(work.id)
            }
            fields["created_at_ms"] = .number(String(work.at))
        }
        return .object(fields)
    }

    public static func applySVG(
        _ svg: String,
        options: WatermarkOptions = WatermarkOptions(),
        work: SavedWork? = nil,
        exportKind: String = "svg",
        allowVisible: Bool = true
    ) throws -> String {
        guard options.enabled else { return svg }
        let request: ExactJSON = .object([
            "action": .string("watermark_svg"),
            "svg": .string(svg),
            "settings": options.normalized().coreJSON(),
            "context": contextJSON(work: work, exportKind: exportKind),
            "allow_visible": .bool(allowVisible),
        ])
        let result = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard result["outcome"].string == "ok", let out = result["svg"].string else {
            throw ExportFailure("SVG watermark could not be written")
        }
        return out
    }

    public static func applyPNG(
        _ png: Data,
        options: WatermarkOptions = WatermarkOptions(),
        work: SavedWork? = nil,
        exportKind: String = "png"
    ) throws -> Data {
        guard options.enabled else { return png }
        let request: ExactJSON = .object([
            "action": .string("watermark_png"),
            "png_base64": .string(png.base64EncodedString()),
            "settings": options.normalized().coreJSON(),
            "context": contextJSON(work: work, exportKind: exportKind),
        ])
        let result = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard result["outcome"].string == "ok",
              let encoded = result["png_base64"].string,
              let data = Data(base64Encoded: encoded) else {
            throw ExportFailure("PNG watermark could not be written")
        }
        return data
    }

    public static func read(svg: String) throws -> ExactJSON {
        let request: ExactJSON = .object([
            "action": .string("watermark_read"),
            "svg": .string(svg),
        ])
        return try ExactJSON(data: InkuCore.savedWork(request.data))
    }

    public static func read(png: Data) throws -> ExactJSON {
        let request: ExactJSON = .object([
            "action": .string("watermark_read"),
            "png_base64": .string(png.base64EncodedString()),
        ])
        return try ExactJSON(data: InkuCore.savedWork(request.data))
    }
}
