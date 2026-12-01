import Foundation
import InkuPersistence
import XCTest
@testable import InkuHost

final class ReadAndDrawTransportChecks: XCTestCase, @unchecked Sendable {
    func testFourActionsUseStageOneAndTheCoresWrittenDdlBudget() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-read-wire-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let http = ReadAndDrawWireHTTP()
        let transport = URLSessionProviderTransport(usageURL: folder.appendingPathComponent("none.json"), http: http, database: db)
        let provider = ProviderSettings(id: "fixture", baseURL: URL(string: "https://fixture.invalid/v1")!, requiresAPIKey: false,
                                        models: [.init(id: "first", purposes: ["llm", "vision"]), .init(id: "second", purposes: ["llm", "vision"])])
        let models = ModelSelection(stage1Model: "fixture:first", stage2Model: "fixture:second", stage1MaxTokens: 123, holeMaxTokens: 456)
        let cases = [("read_description", "description_read"), ("compose_description", "description_composed"),
                     ("write_description_ddl", "description_ddl_written"), ("review_description_ddl", "description_ddl_reviewed")]
        for (tag, expected) in cases {
            let action: ExactJSON = .object(["tag": .string(tag), "identity": .object(["action_id": .string(tag), "attempt": .integer(1), "request_digest": .string(tag)]),
                "timeout_ms": .string("2000"), "payload": .object(["prompt": .object(["system": .string("system"), "message": .string("message"),
                    "action_name": .string(tag), "response_schema": .object(["type": .string("object")])])])])
            let response = try ExactJSON(data: await transport.perform(action: action.data, models: models, providers: [provider], credentials: ReadAndDrawNoKeys(), onBytes: { _ in }))
            XCTAssertEqual(response["tag"].string, expected)
        }
        let bodies = await http.bodies
        XCTAssertEqual(bodies.count, 4)
        // The core's written-DDL budget (`answer_budget`, 16384 since 2026-11-27);
        // the fixture model is not a Claude 5 one, so no thinking room is added.
        let budget = try ProviderWire.answerBudget(tag: "write_description_ddl")
        XCTAssertEqual(budget.budgetClass, "written_ddl")
        XCTAssertEqual(budget.maxTokens, 16384)
        XCTAssertTrue(bodies.allSatisfy { $0["model"].string == "first" && $0["max_tokens"].number == "16384" })
    }

    /// 2026-11-27: a cut answer's reading goes back to the core with the failure,
    /// and the core's thinking mark of a retry reaches the request body.
    func testACutAnswerIsRelayedAndAMarkedRetryThinksLess() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-cut-wire-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let cut = #"{"stop_reason":"max_tokens","usage":{"output_tokens":24576},"content":[{"type":"thinking","thinking":""}]}"#
        let http = ReadAndDrawWireHTTP(answer: cut)
        let transport = URLSessionProviderTransport(usageURL: folder.appendingPathComponent("none.json"), http: http, database: db)
        let provider = ProviderSettings(id: "anthropic", kind: .anthropic, baseURL: URL(string: "https://api.anthropic.com")!, requiresAPIKey: false,
                                        models: [.init(id: "claude-opus-5-5", purposes: ["llm", "vision"])])
        let models = ModelSelection(stage1Model: "anthropic:claude-opus-5-5", stage2Model: "anthropic:claude-opus-5-5")
        var action: ExactJSON = .object(["tag": .string("write_description_ddl"),
            "identity": .object(["action_id": .string("a"), "attempt": .integer(1), "request_digest": .string("r")]),
            "timeout_ms": .string("2000"), "payload": .object(["prompt": .object(["system": .string("system"), "message": .string("message"),
                "action_name": .string("write_description_ddl"), "response_schema": .object(["type": .string("object")])])])])
        let first = try ExactJSON(data: await transport.perform(action: action.data, models: models, providers: [provider], credentials: ReadAndDrawNoKeys(), onBytes: { _ in }))
        XCTAssertEqual(first["failure"].string, "malformed_payload")
        XCTAssertEqual(first["read"]["outcome"].string, "cut")
        XCTAssertEqual(first["read"]["schema"].string, "inku.provider-wire.v1")

        action["thinking"] = .string("reduced")
        // The saved send record keeps the cut and the mark (2026-11-27, generation information).
        let records = ReadAndDrawRecords()
        _ = try await transport.performObserved(action: action.data, models: models, providers: [provider], credentials: ReadAndDrawNoKeys(),
            observation: .init(), willSend: { await records.keep($0) }, didFinish: { await records.keep($0) }, onBytes: { _ in })
        let bodies = await http.bodies
        XCTAssertEqual(bodies.count, 2)
        XCTAssertTrue(bodies[0]["output_config"].object == nil)
        XCTAssertEqual(bodies[1]["output_config"]["effort"].string, "low")
        let last = await records.last
        let saved = try XCTUnwrap(last)
        XCTAssertEqual(saved.metric.outputLimitCut, true)
        XCTAssertEqual(saved.metric.thinking, "reduced")
    }
}
private struct ReadAndDrawNoKeys: CredentialStore { func key(for credentialID: String) async throws -> String? { nil } }
private actor ReadAndDrawRecords {
    private(set) var last: ProviderAttemptObservation?
    func keep(_ record: ProviderAttemptObservation) { last = record }
}
private actor ReadAndDrawWireHTTP: ProviderHTTPClient {
    private(set) var bodies: [ExactJSON] = []
    private let answer: String
    init(answer: String = #"{"choices":[{"message":{"content":"{}"}}]}"#) { self.answer = answer }
    func send(_ request: URLRequest, maximumBytes: Int, onBytes: @escaping @Sendable (Int) -> Void,
              onResponse: @escaping ProviderHTTPReadHandler) async throws -> ProviderHTTPResponse {
        bodies.append(try ExactJSON(data: request.httpBody!))
        let data = Data(answer.utf8)
        onResponse(.init(status: 200, data: data, sent: true, complete: true, truncated: false))
        return .init(status: 200, data: data)
    }
}
