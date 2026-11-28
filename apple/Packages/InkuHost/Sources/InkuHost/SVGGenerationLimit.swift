import Foundation

/// Generation admission is separate from compile identity and consumer envelopes.
public enum SVGGenerationLimit {
    public static let recommendedMiB = Int(PipelineDefaults.value["svg"]["default_mib"].number!)!
    public static let range = Int(PipelineDefaults.value["svg"]["min_mib"].number!)!...Int(PipelineDefaults.value["svg"]["max_mib"].number!)!

    static func normalized(_ value: ExactJSON) throws -> Int {
        let result = try PipelineDefaults.call(.object(["action": .string("normalize_svg_limit"), "mode": .string("round"), "value": value]))
        guard let number = result["mib"].number.flatMap(Int.init) else { throw HostError("invalid_svg_limit") }
        return number
    }

    public static func bytes(_ miB: Int?) throws -> UInt64 {
        let value = miB ?? recommendedMiB
        guard range.contains(value) else { throw HostError("invalid_svg_limit") }
        return UInt64(value) * 1_024 * 1_024
    }

    public static func parse(_ text: String) throws -> Int {
        let value = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !value.isEmpty, value.utf8.allSatisfy({ (48...57).contains($0) }),
              let miB = Int(value), range.contains(miB) else { throw HostError("invalid_svg_limit") }
        return miB
    }

    static func validate(_ svg: String, maximumBytes: UInt64) throws {
        guard UInt64(svg.utf8.count) <= maximumBytes else {
            throw HostError("svg_too_large", svgLimitMiB: Int(maximumBytes / (1_024 * 1_024)))
        }
    }
}
