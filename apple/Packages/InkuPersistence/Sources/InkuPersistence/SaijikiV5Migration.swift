import CryptoKit
import Foundation
import GRDB
import InkuCore

extension InkuDatabase {
    public func migrationPlacement(workID: String) throws -> Data? {
        try queue.read { db in
            try String.fetchOne(db, sql: "SELECT placement FROM saijiki_migration WHERE work_id = ?",
                                arguments: [workID]).map { Data($0.utf8) }
        }
    }
}

/// The schema step owns the transaction. Never use the changed text as the completion marker:
/// retained originals (R), skipped words (K) and unchanged documents also finish this step.
enum SaijikiV5Migration {
    typealias Object = [String: Any]
    static func digest(_ source: String) -> String {
        SHA256.hash(data: Data(source.utf8)).map { String(format: "%02x", $0) }.joined()
    }

    static func store(_ placement: Object?, detail: Object = [:], id: String, db: Database) throws {
        func text(_ value: Object) throws -> String {
            String(decoding: try JSONSerialization.data(withJSONObject: value, options: [.sortedKeys]), as: UTF8.self)
        }
        try db.execute(sql: "INSERT INTO saijiki_migration(work_id,detail,placement) VALUES (?,?,?)",
                       arguments: [id, try text(detail), try placement.map(text)])
    }

    static func inheritsPlacement(_ kind: String) throws -> Bool {
        let input = Data(#"{"action":"derivation_kinds"}"#.utf8)
        guard let response = try JSONSerialization.jsonObject(with: InkuCore.compositionRules(input)) as? Object,
              let result = response["result"] as? Object, let rows = result["kinds"] as? [Object] else {
            throw PersistenceError.invalidRecord("saijiki_migration_derivations")
        }
        let reads = rows.first { $0["kind"] as? String == kind }?["reads_description"]
        // Editing the instructions locks the description. Its one-time budget follows the child.
        return reads as? Bool == false || reads as? String == "locks"
    }

    static func run(_ db: Database) throws -> [String: Int] {
        var counts: [String: Int] = ["N": 0, "U": 0, "R": 0, "K": 0, "-": 0, "current": 0]
        for id in try String.fetchAll(db, sql: "SELECT id FROM history ORDER BY rowid") {
            let kind = try move(id, db: db)
            counts[kind, default: 0] += 1
        }
        try SavedContextBodies.clean(db)
        return counts
    }

    static func move(_ id: String, db: Database) throws -> String {
        let invalid = PersistenceError.invalidRecord("saijiki_migration_invalid")
        guard let row = try Row.fetchOne(db, sql: """
            SELECT ddl, instruction_lang_resolved, composition_seed, render_canvas_aspect_id
            FROM history WHERE id = ?
            """, arguments: [id]) else { throw invalid }
        let source = (row["ddl"] as String?) ?? ""
        guard !source.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return "-" }
        let bytes = try InkuDatabase.performanceContext(workID: id, in: db)
        var context: Object = [:]
        var document: Object
        var config: Object = [:]
        if let bytes {
            guard let saved = try JSONSerialization.jsonObject(with: bytes) as? Object,
                  let doc = saved["document"] as? Object, let original = doc["source"] as? String,
                  original.utf8.elementsEqual(source.utf8), saved["ddl_digest"] as? String == digest(source),
                  let settings = saved["config"] as? Object else { throw invalid }
            if doc["saijiki"] as? String == "inku.saijiki.v5" { return "current" }
            document = doc
            config = settings
            context = saved
        } else {
            guard let language = InkuCore.resolveInstructionLanguage(text: source, requested: row["instruction_lang_resolved"] ?? "auto",
                                                                     fallback: "ja") else { throw invalid }
            document = ["source": source, "language": language, "macro_locks": [], "saijiki": "inku.saijiki.v4"]
        }
        let seed: String = row["composition_seed"] ?? "0"
        guard let number = UInt64(seed) else { throw invalid }
        let canvas: String = row["render_canvas_aspect_id"] ?? "square"
        let definitions = config["definitions"] as? [Object] ?? []
        func convert(_ text: String) throws -> (Object, Object, [Object]) {
            var input = document
            input["source"] = text
            let data = try JSONSerialization.data(withJSONObject: ["document": input, "definitions": definitions,
                "composition_seed": number, "canvas_aspect_id": canvas] as Object)
            let result: Data
            switch document["saijiki"] as? String {
            case nil, "inku.saijiki.v1": result = InkuCore.migrateSaijikiV1(data)
            case "inku.saijiki.v2": result = InkuCore.migrateSaijikiV2(data)
            case "inku.saijiki.v3": result = InkuCore.migrateSaijikiV3(data)
            case "inku.saijiki.v4": result = InkuCore.migrateSaijikiV4(data)
            default: throw invalid
            }
            guard let answer = try JSONSerialization.jsonObject(with: result) as? Object,
                  let body = answer["document"] as? Object, let moved = body["document"] as? Object,
                  moved["saijiki"] as? String == "inku.saijiki.v5", let detail = body["migration"] as? Object,
                  let entries = answer["definitions"] as? [Object], entries.count == definitions.count,
                  let recovered = body["recovered_definitions"] as? [Object],
                  let locks = moved["macro_locks"] as? [Object] else { throw invalid }
            let all = entries + recovered
            let digests = Set(all.compactMap { $0["digest"] as? String })
            guard locks.allSatisfy({ digests.contains($0["digest"] as? String ?? "") }) else { throw invalid }
            return (moved, detail, try all.map {
                guard let definition = $0["definition"] as? Object, $0["error"] == nil else { throw invalid }
                return definition
            })
        }
        let (moved, detail, updated) = try convert(source)
        guard let text = moved["source"] as? String, let kind = detail["class"] as? String,
              ["N","U","K","R","-"].contains(kind), let spans = detail["targets"] as? [[String: Int]] else { throw invalid }
        let raw = Data(text.utf8)
        let words = try spans.map { span -> String in
            guard let start = span["start_byte"], let end = span["end_byte"], start >= 0, start < end, end <= raw.count,
                  let phrase = String(data: raw[start..<end], encoding: .utf8),
                  let quoted = phrase.firstIndex(where: { "「\"“".contains($0) }),
                  let close = phrase.lastIndex(where: { "」\"”".contains($0) }), close > quoted else { throw invalid }
            return String(phrase[phrase.index(after: quoted)..<close])
        }
        guard kind != "U" || !words.isEmpty else { throw invalid }
        var marker: Object = ["words": words, "consumed": false]
        if detail["legacy_redraw"] as? Bool == true { marker["legacy_redraw"] = true }
        try store(words.isEmpty && marker["legacy_redraw"] == nil ? nil : marker, detail: detail, id: id, db: db)
        if !text.utf8.elementsEqual(source.utf8) {
            try db.execute(sql: "UPDATE history SET ddl = ? WHERE id = ?", arguments: [text, id])
        }
        guard bytes != nil else { return kind }
        config["definitions"] = updated
        context["config"] = config
        context["document"] = moved
        context["ddl_digest"] = digest(text)
        try updateRecords(&context, from: source, to: text) { try convert($0).0["source"] as? String }
        let compact = try SavedContextBodies.compact(JSONSerialization.data(withJSONObject: context))
        if let location = InkuDatabase.saveLocation(workID: id) {
            let args: StatementArguments = [location.executionID, location.effectID]
            try db.execute(sql: """
                UPDATE effect_acknowledgements SET acknowledgement = CAST(json_set(CAST(acknowledgement AS TEXT),
                '$.performance',json(?)) AS BLOB) WHERE execution_id = ? AND effect_id = ?
                AND json_extract(CAST(acknowledgement AS TEXT),'$.work_id') = ?
                """, arguments: [compact.bytes, location.executionID, location.effectID, id])
            if db.changesCount == 1 {
                try db.execute(sql: "DELETE FROM saved_context_body_refs WHERE execution_id = ? AND effect_id = ?", arguments: args)
                try SavedContextBodies.insert(compact.bodies, executionID: location.executionID, effectID: location.effectID, in: db)
                return kind
            }
        }
        try db.execute(sql: "UPDATE imported_performance_contexts SET context = ? WHERE work_id = ?", arguments: [Data(compact.bytes.utf8), id])
        guard db.changesCount == 1 else { throw invalid }
        try db.execute(sql: "DELETE FROM saved_context_body_refs WHERE work_id = ?", arguments: [id])
        try SavedContextBodies.insert(compact.bodies, workID: id, in: db)
        return kind
    }

    private static func updateRecords(_ context: inout Object, from old: String, to new: String,
                                      convert: (String) throws -> String?) throws {
        if var record = context["laws_layers"] as? Object, var layers = record["layers"] as? [Object] {
            let before = old.components(separatedBy: "\n"), after = new.components(separatedBy: "\n")
            guard before.count == after.count else { throw PersistenceError.invalidRecord("saijiki_migration_lines") }
            var lines: [String: Set<String>] = [:]
            for (a,b) in zip(before, after) {
                lines[a.trimmingCharacters(in: .whitespacesAndNewlines), default: []].insert(b.trimmingCharacters(in: .whitespacesAndNewlines))
            }
            for i in layers.indices {
                if let sentences = layers[i]["sentences"] as? [String] {
                    layers[i]["sentences"] = sentences.map { lines[$0]?.count == 1 ? lines[$0]?.first ?? $0 : $0 }
                }
            }
            record["layers"] = layers
            context["laws_layers"] = record
        }
        if var basis = context["laws_basis"] as? Object {
            if basis["committed_digest"] as? String == digest(old) { basis["committed_digest"] = digest(new) }
            if let composed = basis["composed"] as? String { basis["composed"] = try convert(composed) }
            context["laws_basis"] = basis
        }
        if var image = context["image_ddl"] as? Object, let before = image["before_review"] as? String, !before.isEmpty {
            image["before_review"] = try convert(before)
            context["image_ddl"] = image
        }
    }
}
