import Foundation
import InkuPersistence
import XCTest
@testable import InkuHost

/// I-759 (2026-12-09): an HTTP refusal of a pipeline send carries its status and the
/// provider's own reason, with keys hidden, to the core's `provider_failed`, as
/// Server's `pipeline_provider.http_failure_message` does. No real HTTP is used.
final class ProviderHTTPFailureChecks: XCTestCase, @unchecked Sendable {
    private let secret = "fixture-secret-0123456789"
    private let remote = ProviderSettings(id: "fixture", baseURL: URL(string: "https://fixture.invalid/v1")!,
                                          models: [.init(id: "first", purposes: ["llm", "vision"])])
    private let models = ModelSelection(stage1Model: "fixture:first", stage2Model: "fixture:first")

    // Failure: a text send's 401 drops its status and reason, or leaks the key that was sent
    // or a key-shaped word from the provider's JSON error message.
    func testTextRefusalCarriesStatusAndHiddenReason() async throws {
        let body = ExactJSON.object(["error": .object(["code": .integer(401), "status": .string("UNAUTHENTICATED"),
            "message": .string("  Denied " + secret + " and AIzaFixtureSecret123456 or keyABCDEF123456.  ")])]).data
        let failed = try await send(tag: "write_description_ddl", http: FixedHTTP(status: 401, body: body))
        XCTAssertEqual(failed["tag"].string, "provider_failed")
        XCTAssertEqual(failed["failure"].string, "provider_rejected")
        XCTAssertEqual(failed["http_status"].number, "401")
        XCTAssertEqual(failed["http_message"].string, "Denied *** and *** or ***.")
    }

    // Failure: a body that is not JSON keeps an Authorization value, a key in a query, or the key itself.
    func testPlainBodyHidesAuthorizationQueryAndTheSentKey() async throws {
        let body = Data(("Bad request\nAuthorization: Bearer abc.DEF-123=/+ and basic dXNlcjpwYXNz\n"
            + "GET /v1?alt=sse&key=QUERYSECRET&x=1 or ?ACCESS_TOKEN=tok\"en with " + secret + " and sk-proj_abcdef").utf8)
        let failed = try await send(tag: "write_description_ddl", http: FixedHTTP(status: 400, body: body))
        XCTAssertEqual(failed["http_status"].number, "400")
        XCTAssertEqual(failed["http_message"].string, "Bad request\nAuthorization: Bearer *** and basic ***\n"
            + "GET /v1?alt=sse&key=***&x=1 or ?ACCESS_TOKEN=***\"en with *** and ***")
    }

    // Failure: the reason is cut by bytes, UTF-16 units or grapheme clusters rather than
    // the core's Unicode scalars, so the core would record a different text.
    func testLongReasonIsCutAtOneThousandScalars() async throws {
        let unit = "e\u{0301}👍🏽あ"  // 5 Unicode scalars, 3 grapheme clusters, 7 UTF-16 units.
        let message = String(repeating: unit, count: 300)
        let body = ExactJSON.object(["error": .object(["message": .string(message)])]).data
        let failed = try await send(tag: "write_description_ddl", http: FixedHTTP(status: 500, body: body))
        let carried = try XCTUnwrap(failed["http_message"].string)
        XCTAssertEqual(carried.unicodeScalars.count, 1000)
        XCTAssertEqual(carried, String(repeating: unit, count: 200))
        XCTAssertEqual(failed["http_status"].number, "500")
    }

    // Failure: an image send's refusal, which may echo the input image, is carried as text.
    func testImageRefusalCarriesOnlyTheStatus() async throws {
        let imageEffects = try ChatGPTPolicy.call("sign_in_auth_constants")["image_effects"].array?.compactMap(\.string) ?? []
        XCTAssertTrue(imageEffects.contains("review_description_ddl"))
        let body = ExactJSON.object(["error": .object(["message": .string("image rejected")])]).data
        let failed = try await send(tag: "review_description_ddl", http: FixedHTTP(status: 400, body: body))
        XCTAssertEqual(failed["tag"].string, "provider_failed")
        XCTAssertEqual(failed["http_status"].number, "400")
        XCTAssertNil(failed.object?["http_message"])
    }

    // Failure: a connection failure or a success gains HTTP fields it never had.
    func testTransportFailureAndSuccessCarryNoHTTPFields() async throws {
        let unreachable = try await send(tag: "write_description_ddl", http: UnreachableHTTP())
        XCTAssertEqual(unreachable["failure"].string, "transport_unavailable")
        XCTAssertNil(unreachable.object?["http_status"])
        XCTAssertNil(unreachable.object?["http_message"])
        let answer = Data(#"{"choices":[{"message":{"content":"{}"}}]}"#.utf8)
        let answered = try await send(tag: "write_description_ddl", http: FixedHTTP(status: 200, body: answer))
        XCTAssertEqual(answered["tag"].string, "description_ddl_written")
        XCTAssertNil(answered.object?["http_status"])
        XCTAssertNil(answered.object?["http_message"])
    }

    // Failure: the fields never reach the run's record when the title stage falls back.
    func testTitleFallbackKeepsTheReasonInTheRunRecord() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-http-failure-run-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let unit = "e\u{0301}👍🏽あ"
        let body = ExactJSON.object(["error": .object(["message": .string("Denied " + secret + " " + String(repeating: unit, count: 300))])]).data
        let wire = URLSessionProviderTransport(http: FixedHTTP(status: 403, body: body), database: database)
        let transport = TitleOnlyTransport(wire: wire, providers: [remote], models: models)
        let host = PipelineHost(database: database, transport: transport, credentials: FixedKey(secret: secret))
        var request = try fixture(.description("A crane stands alone", autoCatalog: false))
        request.autoTitle = true
        let reports = ReportSink()
        _ = try? await host.generate(request, progress: { if case .runProgress(_, let report) = $0 { reports.keep(report) } })
        let sentTags = await transport.tags
        XCTAssertEqual(sentTags.first, "generate_title")
        let title = try XCTUnwrap(reports.values.compactMap { report -> ExactJSON? in
            (try? ExactJSON(data: report))?["run_progress"]["finished"].array?.first { $0["action"].string == "generate_title" }
        }.last)
        XCTAssertEqual(title["outcome"].string, "fallback")
        XCTAssertEqual(title["facts"]["http_status"].number, "403")
        let message = try XCTUnwrap(title["facts"]["http_message"].string)
        XCTAssertFalse(message.contains(secret))
        XCTAssertTrue(message.hasPrefix("Denied *** "))
        XCTAssertEqual(message.unicodeScalars.count, 1000)
    }

    private func send(tag: String, http: any ProviderHTTPClient) async throws -> ExactJSON {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-http-failure-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let transport = URLSessionProviderTransport(http: http, database: try InkuDatabase(url: folder.appendingPathComponent("rates.sqlite")))
        let action: ExactJSON = .object(["tag": .string(tag), "identity": .object(["action_id": .string(tag), "attempt": .integer(1),
            "request_digest": .string(tag)]), "timeout_ms": .string("2000"), "payload": .object(["prompt": .object([
                "system": .string("system"), "message": .string("message"), "action_name": .string(tag),
                "response_schema": .object(["type": .string("object")])])])])
        return try ExactJSON(data: await transport.perform(action: action.data, models: models, providers: [remote],
                                                           credentials: FixedKey(secret: secret), onBytes: { _ in }))
    }
}

private struct FixedKey: CredentialStore {
    let secret: String
    func key(for credentialID: String) async throws -> String? { secret }
}
private struct FixedHTTP: ProviderHTTPClient {
    let status: Int
    let body: Data
    func send(_ request: URLRequest, maximumBytes: Int, onBytes: @escaping @Sendable (Int) -> Void,
              onResponse: @escaping ProviderHTTPReadHandler) async throws -> ProviderHTTPResponse {
        onResponse(.init(status: status, data: body, sent: true, complete: true, truncated: false))
        return .init(status: status, data: body)
    }
}
private struct UnreachableHTTP: ProviderHTTPClient {
    func send(_ request: URLRequest, maximumBytes: Int, onBytes: @escaping @Sendable (Int) -> Void,
              onResponse: @escaping ProviderHTTPReadHandler) async throws -> ProviderHTTPResponse {
        throw URLError(.cannotConnectToHost)
    }
}
/// The title goes through the real transport; every later send fails without HTTP,
/// so the run stops after the title stage has fallen back.
private actor TitleOnlyTransport: ProviderTransport {
    let wire: URLSessionProviderTransport
    let providers: [ProviderSettings]
    let models: ModelSelection
    private(set) var tags: [String] = []
    init(wire: URLSessionProviderTransport, providers: [ProviderSettings], models: ModelSelection) {
        self.wire = wire; self.providers = providers; self.models = models
    }
    func perform(action: Data, models _: ModelSelection, providers _: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let effect = try ExactJSON(data: action)
        tags.append(effect["tag"].string ?? "")
        if effect["tag"].string == "generate_title" {
            return try await wire.perform(action: action, models: models, providers: providers, credentials: credentials, onBytes: onBytes)
        }
        return ExactJSON.object(["tag": .string("provider_failed"), "identity": effect["identity"],
                                 "failure": .string("transport_unavailable"), "elapsed_ms": .string("1")]).data
    }
}
private final class ReportSink: @unchecked Sendable {
    private let lock = NSLock()
    private var stored: [Data] = []
    var values: [Data] { lock.withLock { stored } }
    func keep(_ report: Data) { lock.withLock { stored.append(report) } }
}
