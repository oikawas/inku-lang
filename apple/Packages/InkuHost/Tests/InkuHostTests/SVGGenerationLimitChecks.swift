import XCTest
import Foundation
import Darwin
import InkuPersistence
@testable import InkuHost

final class SVGGenerationLimitChecks: XCTestCase, @unchecked Sendable {
    func test32MiBSVGJSONFootprint() throws {
        func peak() -> Int64 {
            var usage = rusage()
            _ = getrusage(RUSAGE_SELF, &usage)
            return Int64(usage.ru_maxrss)
        }
        let initial = peak()
        let prefix = "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0L1 1\"/><!--"
        let suffix = "--></svg>"
        let maximum = 32 * 1_024 * 1_024
        let svg = prefix + String(repeating: "a", count: maximum - prefix.utf8.count - suffix.utf8.count) + suffix
        XCTAssertEqual(svg.utf8.count, maximum)
        let response = try JSONSerialization.data(withJSONObject: ["outcome": "ok", "envelope": [:], "svg": svg])
        let parsed = try PipelineProjection.decodeStepAnswer(response)
        let actual = try XCTUnwrap(parsed["svg"].string)
        XCTAssertEqual(actual.utf8.count, maximum)
        let rendered = ExactJSON.object(["svg": .string(actual)]).data
        struct Wrapper: Encodable { let rendered: Data }
        let stored = try JSONEncoder().encode(Wrapper(rendered: rendered))
        XCTAssertGreaterThan(stored.count, maximum)
        let end = peak()
        print("SVG_32M_FOOTPRINT baseline_peak_bytes=\(initial) peak_bytes=\(end) increase_bytes=\(max(0, end - initial)) rendered_bytes=\(rendered.count) stored_bytes=\(stored.count) physical_bytes=\(ProcessInfo.processInfo.physicalMemory)")
    }
    func testSharedRefusalCasesThroughHostBinding() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/svg-refusal-cases.json")))
        XCTAssertEqual(fixture["schema"].string, "inku.svg-refusal-cases.v1")
        let cases = try XCTUnwrap(fixture["cases"].array)
        XCTAssertEqual(cases.count, 3)
        for item in cases {
            let request = item["request"]
            switch item["id"].string {
            case "final-too-large", "within-limit":
                let limit = try XCTUnwrap(request["max_svg_bytes"].number.flatMap(UInt64.init))
                let answer = try PipelineProjection.step(snapshot: request["snapshot"].data, input: request["input"].data, maxSVGBytes: limit)
                let envelope = answer["envelope"]
                XCTAssertEqual(envelope["kind"].string, "output")
                if item["id"].string == "final-too-large" {
                    XCTAssertEqual(envelope["payload"]["svg_refusal"], item["expected"])
                    XCTAssertEqual(envelope["payload"]["result"]["snapshot"], request["snapshot"])
                    XCTAssertEqual(envelope["payload"]["result"]["events"].array?.count, 0)
                    XCTAssertEqual(answer["svg"], ExactJSON.null)
                    XCTAssertEqual(envelope["payload"]["view"]["reason"].string, "svg_output_too_large")
                } else {
                    XCTAssertEqual(envelope["payload"]["svg_refusal"], ExactJSON.null)
                    XCTAssertTrue(answer["svg"].string?.hasPrefix("<svg") == true)
                }
            case "legacy-name":
                let answer = try PipelineProjection.read(snapshot: request["snapshot"].data, facts: request["host_facts"])
                XCTAssertEqual(answer["view"]["reason"].string, "svg_output_too_large")
                XCTAssertEqual(answer["next"]["kind"].string, "stopped")
            default: XCTFail("unexpected shared fixture")
            }
        }
    }

    func testIntermediateRefusalFactRoundTrips() throws {
        let value: ExactJSON = .object(["reason": .string("svg_output_too_large"),
            "limit_bytes": .integer(1_048_576), "measured": .string("intermediate")])
        let fact = try SVGRefusalFact(value)
        let saved = try JSONEncoder().encode(fact)
        let restored = try JSONDecoder().decode(SVGRefusalFact.self, from: saved)
        XCTAssertEqual(restored.json, value)
        XCTAssertEqual(restored.limitMiB, 1)
    }
    func testStoredValuesAreRepairedAndWrittenBack() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-svg-repair-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appendingPathComponent("providers.json")
        let initial = try ExactJSON(data: JSONEncoder().encode(HostSettings()))
        let examples: [(ExactJSON, Int)] = [(.integer(0), 1), (.integer(33), 32), (.integer(-1), 1), (.string("bad"), 12), (.null, 12)]
        for (input, expected) in examples {
            var raw = initial
            raw["svgLimitMiB"] = input
            try raw.data.write(to: url)
            let store = ProviderSettingsStore(url: url)
            let settings = try await store.load()
            XCTAssertEqual(settings.svgLimitMiB, expected)
            let saved = try ExactJSON(data: Data(contentsOf: url))
            XCTAssertEqual(saved["svgLimitMiB"], .integer(expected))
        }
        try initial.data.write(to: url)
        let missing = try await ProviderSettingsStore(url: url).load()
        XCTAssertEqual(missing.svgLimitMiB, 12)
        XCTAssertEqual(try ExactJSON(data: Data(contentsOf: url))["svgLimitMiB"], .integer(12))
    }

    func testLiveSavedSetting() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-svg-limit-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appendingPathComponent("providers.json")
        let store = ProviderSettingsStore(url: url)
        let initial = try await store.svgLimitBytes()
        XCTAssertEqual(initial, 12 * 1_024 * 1_024)
        // Existing settings without the new member retain the recommended default.
        try await store.save(.init())
        var selected = try await store.load()
        selected.svgLimitMiB = 32
        try await store.save(selected)
        let reopened = ProviderSettingsStore(url: url)
        let maximum = try await reopened.svgLimitBytes()
        XCTAssertEqual(maximum, 32 * 1_024 * 1_024)
        selected.svgLimitMiB = 1
        try await store.save(selected)
        let live = try await reopened.svgLimitBytes()
        XCTAssertEqual(live, 1_024 * 1_024)
        for invalid in [0, 33] {
            selected.svgLimitMiB = invalid
            do { try await store.save(selected); XCTFail("Invalid SVG limit was saved") }
            catch let error as HostError { XCTAssertEqual(error.code, "invalid_svg_limit") }
        }
        let retained = try await reopened.svgLimitBytes()
        XCTAssertEqual(retained, live)
        for invalid in ["", "0", "33", "1.5", "12 MiB", "-1", "１２"] {
            XCTAssertThrowsError(try SVGGenerationLimit.parse(invalid))
        }
        XCTAssertEqual(try SVGGenerationLimit.parse(" 12 "), 12)
    }

    func testLimitedCoreRefusalMapsAndRecordsDrawingLog() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-limited-refusal-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let database = try InkuDatabase(url: directory.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: database)
        for measured in ["final", "intermediate"] {
            let answer: ExactJSON = .object(["error": .string("svg_output_too_large"),
                "limit_bytes": .integer(1_048_576), "measured": .string(measured), "message": .string("too large")])
            do {
                _ = try await host.renderedLimited((answer.data, nil), maximum: 1_048_576, description: measured, models: .init())
                XCTFail("expected refusal")
            } catch let error as HostError {
                XCTAssertEqual(error, HostError("svg_too_large", svgLimitMiB: 1))
            }
        }
        let logs = try await host.drawingLogs()
        XCTAssertEqual(logs.count, 2)
        for log in logs {
            XCTAssertEqual(log.failureReason, "svg_too_large")
            XCTAssertEqual(log.failureSVGLimitMiB, 1)
        }
        XCTAssertEqual(PipelineHost.exportRenderError("svg_output_too_large").code, "svg_consumer_too_large")
        XCTAssertEqual(PipelineHost.exportRenderError("other").code, "other")
    }

    func testCoreRefusalIsPersistedAndResumeRetries() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-core-svg-refusal-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let database = try InkuDatabase(url: directory.appendingPathComponent("works.sqlite"))
        let refusing = PipelineHost(database: database, svgLimitBytes: { 1 })
        let failed = try await refusing.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
        XCTAssertEqual(failed.phase, "failed")
        XCTAssertNil(failed.svg)
        let projection = try ExactJSON(data: XCTUnwrap(failed.projectionJSON))
        XCTAssertEqual(projection["svg_refusal"]["reason"].string, "svg_output_too_large")
        XCTAssertEqual(projection["svg_refusal"]["limit_bytes"].number, "1")
        XCTAssertEqual(projection["svg_refusal"]["measured"].string, "final")
        XCTAssertEqual(projection["can_resume"].bool, true)
        XCTAssertEqual(projection["can_cancel"].bool, false)
        XCTAssertEqual(projection["log_closed"].bool, true)
        let loaded = try await database.loadExecution(id: failed.executionID)
        let before = try XCTUnwrap(loaded)
        let stored = try XCTUnwrap(JSONSerialization.jsonObject(with: before.snapshot) as? [String: Any])
        let refusal = try XCTUnwrap(stored["svgRefusal"] as? [String: Any])
        XCTAssertEqual(refusal["reason"] as? String, "svg_output_too_large")
        XCTAssertEqual(refusal["limit_bytes"] as? Int, 1)
        XCTAssertEqual(refusal["measured"] as? String, "final")
        let events = try ExactJSON(data: failed.eventsJSON).array ?? []
        XCTAssertFalse(events.contains { $0["tag"].string == "failed" })
        let sameLimit = try await refusing.resume(executionID: failed.executionID)
        XCTAssertEqual(sameLimit.phase, "failed")
        let repeated = try ExactJSON(data: XCTUnwrap(sameLimit.projectionJSON))
        XCTAssertEqual(repeated["svg_refusal"], projection["svg_refusal"])
        XCTAssertEqual(repeated["can_cancel"].bool, false)
        XCTAssertEqual(repeated["can_resume"].bool, true)
        let retriedRecord = try await database.loadExecution(id: failed.executionID)
        let retried = try XCTUnwrap(retriedRecord)
        let retriedStored = try XCTUnwrap(JSONSerialization.jsonObject(with: retried.snapshot) as? [String: Any])
        XCTAssertEqual(retriedStored["snapshot"] as? String, stored["snapshot"] as? String)
        let reopened = PipelineHost(database: database)
        let restored = try await reopened.restore(executionID: failed.executionID)
        XCTAssertEqual(restored.phase, "failed")
        let resumed = try await reopened.resume(executionID: failed.executionID)
        XCTAssertEqual(resumed.phase, "completed")
        XCTAssertNotNil(resumed.savedWorkID)
        XCTAssertNotNil(resumed.svg)
    }

    // Legacy host refusals are shown on restore and may be explicitly retried.
    func testLegacyRefusalRestoresAndCanResume() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-svg-refusal-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: directory) }
        let database = try InkuDatabase(url: directory.appendingPathComponent("works.sqlite"))
        // Stop immediately before rendering to retain a real sealed score_ready snapshot.
        let setup = PipelineHost(database: database, svgLimitBytes: { throw HostError("fixture_stop_before_render") })
        do {
            _ = try await setup.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
            XCTFail("render unexpectedly started")
        } catch let error as HostError { XCTAssertEqual(error.code, "fixture_stop_before_render") }
        let ids = try await database.listExecutionIDs()
        let executionID = try XCTUnwrap(ids.first)
        let loaded = try await database.loadExecution(id: executionID)
        let original = try XCTUnwrap(loaded)
        var fields = try XCTUnwrap(JSONSerialization.jsonObject(with: original.snapshot) as? [String: Any])
        let snapshot = try ExactJSON(data: XCTUnwrap(Data(base64Encoded: XCTUnwrap(fields["snapshot"] as? String))))
        XCTAssertEqual(snapshot["phase"]["tag"].string, "score_ready")
        let events: ExactJSON = .array([.object(["tag": .string("failed"), "sequence": .string("7"),
            "payload": .object(["stage": .string("render"), "reason": .string("svg_too_large"), "svg_limit_mib": .integer(1)])])])
        fields["events"] = events.data.base64EncodedString()
        fields["svgFailure"] = "svg_too_large"
        fields["svgFailureLimitMiB"] = 1
        _ = try await database.compareAndSwapExecution(id: executionID, expectedRevision: original.revision,
                                                       snapshot: JSONSerialization.data(withJSONObject: fields))
        let reopened = PipelineHost(database: database)
        let restored = try await reopened.restore(executionID: executionID)
        XCTAssertEqual(restored.phase, "failed")
        XCTAssertEqual(restored.sequence, snapshot["sequence"].string)
        XCTAssertNil(restored.svg); XCTAssertNil(restored.renderedJSON); XCTAssertNil(restored.candidateWork); XCTAssertNil(restored.savedWorkID)
        let log = try await reopened.drawingLog(executionID: executionID)
        XCTAssertEqual(log?.failureReason, "svg_too_large")
        XCTAssertEqual(log?.failureSVGLimitMiB, 1)
        let works = try await database.list()
        XCTAssertTrue(works.isEmpty)
        let resumed = try await reopened.resume(executionID: executionID)
        XCTAssertEqual(resumed.phase, "completed")
        XCTAssertNotNil(resumed.savedWorkID)
        // A standalone refusal has no invented core sequence and remains visible after reopening.
        let failure = StoredSVGFailure(description: "standalone", models: .init(), limitMiB: 32)
        _ = try await database.compareAndSwapExecution(id: "standalone-refusal", expectedRevision: nil,
                                                       snapshot: JSONEncoder().encode(failure))
        let logs = try await PipelineHost(database: database).drawingLogs()
        XCTAssertEqual(logs.first(where: { $0.id == "standalone-refusal" })?.failureSVGLimitMiB, 32)
    }
}
