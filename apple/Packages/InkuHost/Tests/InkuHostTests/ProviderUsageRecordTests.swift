import Foundation
import XCTest
@testable import InkuHost

/// I-761 (2026-12-07): a send's tokens are read by the core's `usage` and a work's `provider_usage` is made by the
/// core's `usage_add`, as the Server makes them. The expected values are the core's own (`provider_wire.rs`
/// `usage_counts_cache_and_thinking_alike_in_every_dialect`) and the shared `provider-usage-cases.json`.
final class ProviderUsageRecordTests: XCTestCase {
    func testEveryDialectIsCountedAsTheCoreCountsIt() throws {
        func read(_ format: String, _ body: ExactJSON) -> ProviderUsage? { ProviderUsage.reported(in: body, format: format) }
        XCTAssertEqual(read("anthropic", .object(["usage": .object(["input_tokens": .integer(10), "cache_read_input_tokens": .integer(300),
            "cache_creation_input_tokens": .integer(40), "output_tokens": .integer(7)])])),
            ProviderUsage(inputTokens: 350, outputTokens: 7, cachedInputTokens: 300))
        XCTAssertEqual(read("openai_responses", .object(["usage": .object(["input_tokens": .integer(120), "output_tokens": .integer(30),
            "input_tokens_details": .object(["cached_tokens": .integer(100)]),
            "output_tokens_details": .object(["reasoning_tokens": .integer(20)])])])),
            ProviderUsage(inputTokens: 120, outputTokens: 30, cachedInputTokens: 100))
        XCTAssertEqual(read("openai_chat", .object(["usage": .object(["prompt_tokens": .integer(50), "completion_tokens": .integer(9)])])),
            ProviderUsage(inputTokens: 50, outputTokens: 9))
        XCTAssertEqual(read("gemini", .object(["usageMetadata": .object(["promptTokenCount": .integer(80), "candidatesTokenCount": .integer(12),
            "thoughtsTokenCount": .integer(200), "cachedContentTokenCount": .integer(64)])])),
            ProviderUsage(inputTokens: 80, outputTokens: 212, cachedInputTokens: 64))
        XCTAssertNil(read("gemini", .object(["candidates": .array([])])))
    }

    func testTheRecordIsTheSharedCasesFromTheSendsMetrics() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("fixtures/provider-usage-cases.json")))
        let cases = try XCTUnwrap(fixture["cases"].array)
        XCTAssertEqual(cases.count, 16)
        for row in cases {
            let name = row["name"].string ?? ""
            let steps = row["steps"].array ?? []
            let metrics = try steps.enumerated().map { index, step in
                var metric = try self.metric(step["stage"].string ?? "", index: index,
                                             action: step["send_action"].string ?? "generate_normalized_ddl")
                if step["used"].object != nil {
                    func count(_ key: String) -> UInt64? { step["used"][key].number.flatMap(UInt64.init) }
                    metric.usage = ProviderUsage(inputTokens: count("input_tokens"), outputTokens: count("output_tokens"),
                                                 cachedInputTokens: count("cached_input_tokens"))
                }
                if step["cut"] == .bool(true) { metric.outputLimitCut = true }
                if step["reduced"] == .bool(true) { metric.thinking = "reduced" }
                if step["thinking_sent"].object != nil { metric.thinkingSent = ProviderThinkingSent(step["thinking_sent"]) }
                // The record a saved work keeps is read back from its JSON.
                return try JSONDecoder().decode(ProviderAttemptMetric.self, from: JSONEncoder().encode(metric))
            }
            let record = try ProviderUsageRecord.record(metrics)
            let expected = row["provider_usage"] == .null ? .object([:]) : row["provider_usage"]
            // Every send here names its action, so a case whose steps name none is compared without
            // `actions` (2026-12-10); one whose steps all name it is compared whole.
            if steps.allSatisfy({ $0["send_action"].string != nil }) {
                XCTAssertEqual(record, expected, name)
            } else {
                XCTAssertEqual(withoutActions(record), withoutActions(expected), name)
            }
            let totals = try ProviderUsageRecord.totals(record)
            XCTAssertEqual(totals.input.map { ExactJSON.integer($0) } ?? .null, row["totals"]["tokens_in"], name)
            XCTAssertEqual(totals.output.map { ExactJSON.integer($0) } ?? .null, row["totals"]["tokens_out"], name)
        }
    }

    func testOnlyFinishedSendsAreCounted() throws {
        var cancelled = try metric("stage1", index: 0); cancelled.outcome = .cancelled
        var unfinished = try metric("stage1", index: 1); unfinished.outcome = .requestSaved
        var refused = try metric("colors", index: 2); refused.outcome = .failed; refused.sent = false
        let record = try ProviderUsageRecord.record([cancelled, unfinished, refused])
        XCTAssertNil(record["stage1"].object)
        XCTAssertEqual(record["colors"]["sends"], .integer(1))
        XCTAssertEqual(record["colors"]["unreported_sends"], .integer(1))
    }

    func testAnOlderRecordWithoutTheNewFieldsStillReads() throws {
        let old = #"{"identity":{"actionID":"a","attempt":1,"requestDigest":"r"},"action":"choose_colors","stage":"colors","#
            + #""requestedModelReference":"m","timeoutMS":1000,"usage":{"inputTokens":3,"outputTokens":4,"totalTokens":7},"#
            + #""outcome":"completed","sent":true}"#
        let metric = try JSONDecoder().decode(ProviderAttemptMetric.self, from: Data(old.utf8))
        XCTAssertNil(metric.thinkingSent)
        XCTAssertEqual(metric.usage, ProviderUsage(inputTokens: 3, outputTokens: 4, totalTokens: 7))
        XCTAssertNil(metric.usage?.cachedInputTokens)
        let thinking: ExactJSON = .object(["fields": .array([.object(["param": .string("chat_template_kwargs.enable_thinking"), "value": .bool(false)]),
            .object(["param": .string("budget"), "value": .integer(2048)])]), "default": .null])
        var sent = metric; sent.thinkingSent = ProviderThinkingSent(thinking)
        XCTAssertEqual(try JSONDecoder().decode(ProviderAttemptMetric.self, from: JSONEncoder().encode(sent)).thinkingSent?.json, thinking)
    }

    private func withoutActions(_ record: ExactJSON) -> ExactJSON {
        guard case .object(let stages) = record else { return record }
        return .object(stages.mapValues { entry in
            guard case .object(var fields) = entry else { return entry }
            fields["actions"] = nil
            return .object(fields)
        })
    }

    private func metric(_ stage: String, index: Int, action: String = "generate_normalized_ddl") throws -> ProviderAttemptMetric {
        let stage = try XCTUnwrap(ProviderObservationStage(rawValue: stage))
        return ProviderAttemptMetric(identity: ProviderActionIdentity(actionID: "a\(index)", attempt: 1, requestDigest: "r"),
            action: action, stage: stage, requestedModelReference: "m", timeoutMS: 1000,
            outcome: .completed, sent: true)
    }
}
