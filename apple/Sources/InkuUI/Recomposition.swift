import CryptoKit
import Foundation
import InkuCore
import InkuHost

/// Server `_recompose` / Web `recomposition.ts`: the numeric ranges of a saved DDL chosen again before it is drawn.
public struct Recomposition: Sendable, Equatable {
    public enum Mode: String, Sendable, CaseIterable { case principled, chance }
    public struct Move: Sendable, Equatable {
        public let layer: Int
        public let from: String
        public let to: String
    }
    public let mode: Mode
    public let recomposed: Bool
    public let moves: [Move]
    public let reason: String?
    /// The chosen source when recomposed; nil when the ranges stay.
    public let source: String?

    var placementRecord: Data?
    private(set) var failedComposition = false

    static func unchanged(_ mode: Mode, _ reason: String) -> Self {
        Self(mode: mode, recomposed: false, moves: [], reason: reason, source: nil)
    }

    /// A composition record forbids the legacy seed-only fallback on a core error.
    /// The layers a work's laws placed stay where they are; the others move (`lawsRecords`, 2026-10-20).
    static func choose(configuration: ExactJSON, source: String, mode: Mode, seed: String, lawsRecords: Data? = nil, migrationPlacement: Data? = nil,
                       placementRecord: Data? = nil, workID: String? = nil,
                       call: (Data) -> Data = InkuCore.recompose) -> Self {
        let digest = SHA256.hash(data: Data(source.utf8)).map { String(format: "%02x", $0) }.joined()
        var request: ExactJSON = .object(["config": configuration, "source": .string(source), "mode": .string(mode.rawValue),
                                          "seed": .string(seed), "work_id": .string(workID ?? "sha256:" + digest)])
        var needsRecord = false
        if let placementRecord {
            guard let record = try? ExactJSON(data: placementRecord), record["schema"].string == "inku.placement-record.v1",
                  let entries = record["placements"].array else {
                var failed = unchanged(mode, "invalid_request")
                failed.failedComposition = true
                return failed
            }
            request["placement_record"] = record
            needsRecord = entries.contains { $0["by"].string == "composition" }
        }
        func stop(_ reason: String) -> Self {
            var failed = unchanged(mode, reason)
            failed.failedComposition = needsRecord && ["binding_unavailable", "invalid_request", "internal_invariant",
                "internal", "invalid_response", "recompose_failed"].contains(reason)
            return failed
        }
        if let migrationPlacement, let marker = try? ExactJSON(data: migrationPlacement) {
            request["migration_placement"] = marker
        }
        if let records = lawsRecords.flatMap({ try? ExactJSON(data: $0) }), records["laws_layers"].object != nil {
            request["laws_layers"] = records["laws_layers"]
        }
        guard let value = try? ExactJSON(data: call(request.data)) else { return stop("recompose_failed") }
        if let error = value["error"].string {
            return stop(["binding_unavailable", "invalid_request", "internal_invariant", "internal", "recompose_failed"].contains(error) ? error : "invalid_response")
        }
        guard value["schema"].string == "inku.composition-recompose.v1", let outcome = value["outcome"].string,
              ["recomposed", "unchanged"].contains(outcome) else { return stop("invalid_response") }
        if outcome == "unchanged" {
            guard let reason = value["reason"].string, reasons[reason] != nil else { return stop("invalid_response") }
            return stop(reason)
        }
        guard let chosen = value["source"].string, !chosen.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            return stop("invalid_response")
        }
        let record = value["placement_record"]
        if needsRecord || record != .null {
            guard record["schema"].string == "inku.placement-record.v1", let entries = record["placements"].array,
                  entries.contains(where: { $0["by"].string == "composition" }),
                  let rows = try? PlacementQuery(source: chosen, config: configuration, record: record).states().rows,
                  rows.contains(where: { $0.recordedBy == "composition" && $0.state == "placed" }) else { return stop("invalid_response") }
        }
        let moves = (value["moves"].array ?? []).compactMap { move -> Move? in
            guard let layer = move["layer"].number.flatMap(Int.init), let from = move["from"].string, let to = move["to"].string else { return nil }
            return Move(layer: layer, from: from, to: to)
        }
        guard !needsRecord || (!moves.isEmpty && moves.count == value["moves"].array?.count) else { return stop("invalid_response") }
        return Self(mode: mode, recomposed: true, moves: moves, reason: nil, source: chosen,
                    placementRecord: record == .null ? placementRecord : record.data)
    }

    static let reasons: [String: String] = [
        "missing_placement_record": "置きの控えがないため、配置を変えられない。",
        "no_eligible_placement": "選び直せる置きがない。",
        "laws_placed": "法則が置いた層と、記述が場所を言った層だけなので、動かせる層が無い。",
        "binding_unavailable": "構図を選ぶ機能を利用できない。",
        "invalid_request": "構図を選ぶための指定に誤りがある。",
        "internal_invariant": "選んだ構図に矛盾がある。",
        "internal": "構図を選ぶ途中で内部エラーが起きた。",
        "invalid_response": "構図を選んだ結果を読み取れない。",
        "recompose_failed": "別の構図を選ぶ処理に失敗した。",
        "nothing_to_move": "この作品には構図の範囲が無い。",
        "not_canonical": "指示書に未確定の部分があるため、構図を動かせない。",
        "unsupported_sentence": "この指示書には構図の変更に対応していない文がある。",
        "unplaced_sentence": "範囲も場所も書かれていない文があるため、指示書の範囲は選び直せない。",
        "author_range": "作者が指定した範囲を保つため、構図を動かせない。",
        "no_other_answer": "今と違う構図が見つからない。",
        "same_ranges": "偶然が今と同じ構図の範囲を選んだ。",
        "unsolved": "組み合わせが多すぎて別の構図を探せない。",
        "not_canonical_after": "変更後の指示書を確かめられないため、構図を動かせない。",
    ]

    private var stopsDrawing: Bool {
        failedComposition || !recomposed && (reason == "missing_placement_record" || reason == "no_eligible_placement")
    }

    struct DrawingStopped: LocalizedError {
        let message: String
        var errorDescription: String? { message }
    }

    @MainActor private func explanation(_ display: DisplaySettings) -> String {
        display.localized(Self.reasons[reason ?? ""] ?? "別の構図を使えないため、構図の範囲を保つ。")
    }

    /// A nil source normally means redraw with a fresh seed. These two refusals have no candidate.
    @MainActor func sourceForDrawing(display: DisplaySettings) throws -> String? {
        if stopsDrawing { throw DrawingStopped(message: explanation(display)) }
        return source
    }

    /// Web `recompositionLines`: core layers are zero based; the author sees layers from one.
    @MainActor public func lines(display: DisplaySettings) -> [String] {
        guard recomposed else {
            let reasonText = explanation(display)
            return stopsDrawing ? [reasonText] : [reasonText, display.localized("指示書は変えず、配置の seed を変えて描き直しました。")]
        }
        return moves.map { "\($0.layer + 1): \($0.from) → \($0.to)" }
    }
}
