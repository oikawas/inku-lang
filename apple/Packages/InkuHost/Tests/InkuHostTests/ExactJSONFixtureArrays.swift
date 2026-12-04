import Foundation
@testable import InkuHost

extension ExactJSON {
    /// Split a validated JSON array into its unchanged element bytes.
    static func rawElements(in data: Data) throws -> [Data] {
        _ = try Self(data: data)
        var parser = JSONParser(bytes: Array(data)); parser.whitespace()
        guard parser.take(91) else { throw HostError("pipeline_schema_violation") }
        parser.whitespace(); if parser.take(93) { return [] }
        var elements: [Data] = []
        while true {
            parser.whitespace(); let start = parser.index
            _ = try parser.value(depth: 1)
            elements.append(Data(parser.bytes[start..<parser.index]))
            parser.whitespace(); if parser.take(93) { return elements }
            guard parser.take(44) else { throw HostError("invalid_json") }
        }
    }
}
