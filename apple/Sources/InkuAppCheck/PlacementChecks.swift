import Foundation
import InkuCore
import InkuHost
import InkuUI

private func sameValue(_ a: ExactJSON, _ b: ExactJSON) -> Bool {
    switch (a,b) {
    case (.number(let x), .number(let y)): return Double(x) == Double(y)
    case (.string(let x), .string(let y)): return x.utf8.elementsEqual(y.utf8)
    case (.array(let x), .array(let y)): return x.count == y.count && zip(x,y).allSatisfy(sameValue)
    case (.object(let x), .object(let y)): return x.keys == y.keys && x.allSatisfy { sameValue($0.value, b[$0.key]) }
    default: return a == b
    }
}

func checkPlacementExamples(file: String, root: String) throws {
    func read(_ url: URL) throws -> ExactJSON { try ExactJSON(data: Data(contentsOf: url)) }
    let spec = try read(URL(fileURLWithPath: file))
    var config = try read(URL(fileURLWithPath: root).appendingPathComponent(spec.requiredString("config_path")))
    for key in try spec.requiredString("config_pointer").split(separator: "/") { config = config[String(key)] }
    var seen = Set<String>(), failures = [String]()
    for example in spec["cases"].array ?? [] {
        let id = try example.requiredString("id")
        guard seen.insert(id).inserted else { throw CheckFailure.message("Duplicate \(id)") }
        var input = example["input"]
        config["language"] = example["language"]
        input["config"] = config
        let expected = example["output"]
        let result: Data
        switch example["api"].string {
        case "placement_states":
            let query = PlacementQuery(source: try input.requiredString("source"), config: config,
                record: input.object?["placement_record"], completion: input.object?["completion_ranges"], context: input)
            let states = try query.states()
            guard states.pending == expected["pending"].number.flatMap(Int.init),
                  states.rows.map(\.tags) == expected["placements"].array?.map({ row in
                      let state = row["state"].string ?? ""
                      let eligible = row["quoted"].bool == true || (row["kind"].string == "range" && !(row["words"].string ?? "").isEmpty)
                      return eligible ? (["placed","unrecorded"].contains(state) ? [] : [state])
                          + (row["flags"].array ?? []).compactMap(\.string).filter { $0 != "clamped" } : []
                  }) else { throw CheckFailure.message("Presentation \(id)") }
            result = InkuCore.placementStates(query.input.data)
        case "placement_rewrite":
            let query = PlacementQuery(source: try input.requiredString("source"), config: config,
                record: input.object?["placement_record"], completion: input.object?["completion_ranges"], context: input)
            let applied = try? query.rewrite(input.requiredString("operation"), index: input["index"].number.flatMap(Int.init),
                opened: input["opened_source"].string,
                drag: input["drag"].array?.compactMap { $0.number.flatMap(Double.init) },
                numbers: input["numbers"].array?.compactMap(\.string))
            if expected["error"].string != nil {
                guard applied == nil else { throw CheckFailure.message("Invalid edit accepted: \(id)") }
                result = InkuCore.placementRewrite(input.data)
            } else {
                guard let applied else { throw CheckFailure.message("Edit refused: \(id)") }
                result = applied.data
            }
        case "recompose":
            guard let mode = Recomposition.Mode(rawValue: try input.requiredString("mode")) else {
                throw CheckFailure.message("Invalid mode: \(id)")
            }
            // Shared vectors choose a fixed work ID. Preserve the app's request everywhere else.
            var response: Data?
            let choice = try Recomposition.choose(configuration: config, source: input.requiredString("source"),
                mode: mode, seed: input.requiredString("seed"), migrationPlacement: input.object?["migration_placement"]?.data,
                placementRecord: input.object?["placement_record"]?.data) { bytes in
                    guard var request = try? ExactJSON(data: bytes), request["work_id"].string?.hasPrefix("sha256:") == true else { return Data() }
                    request["work_id"] = input["work_id"]
                    let data = InkuCore.recompose(request.data)
                    response = data
                    return data
                }
            guard let response, choice.recomposed == (expected["outcome"].string == "recomposed"),
                  choice.reason == (expected["reason"].string ?? expected["error"].string),
                  !choice.recomposed || choice.source == expected["source"].string else {
                throw CheckFailure.message("Recomposition mismatch: \(id)")
            }
            result = response
        default: throw CheckFailure.message("Unknown operation \(id)")
        }
        if !sameValue(try ExactJSON(data: result), expected) { failures.append(id) }
    }
    guard !seen.isEmpty, failures.isEmpty else { throw CheckFailure.message("Placement mismatches \(failures)") }
    print("Matched \(seen.count)/\(seen.count) placement examples")
}
