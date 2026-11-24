import Foundation
import InkuCore

struct LineageGenerationRequest: Encodable {
    struct Edge: Codable { let child: String; let parent: String }
    struct Tree: Codable { let root: String; let nodes: [String] }

    let action = "generations"
    let nodes: [String]
    let edges: [Edge]
    let trees: [Tree]?

    func count() throws -> LineageGenerationResult {
        let input = try JSONEncoder().encode(self)
        let result = try JSONDecoder().decode(Outcome.self, from: InkuCore.lineageGenerations(input))
        guard result.outcome == "ok", let generations = result.generations else {
            throw PersistenceError.invalidRecord(result.code ?? "lineage_generations")
        }
        return LineageGenerationResult(generations: generations, maxGenerations: result.maxGenerations)
    }

    private struct Outcome: Decodable {
        let outcome: String
        let code: String?
        let generations: [String: Int]?
        let maxGenerations: [String: Int]?
        enum CodingKeys: String, CodingKey {
            case outcome, code, generations
            case maxGenerations = "max_generations"
        }
    }
}

struct LineageGenerationResult {
    let generations: [String: Int]
    let maxGenerations: [String: Int]?
}

public struct LineageDepth: Sendable, Equatable {
    public let current: Int
    public let maximum: Int
}
