import Foundation
import XCTest
@testable import InkuHost

final class ModelRoutingFixtureTests: XCTestCase {
    func testReadinessCases() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/data/model-routing-cases.json")))
        let cases = try XCTUnwrap(fixture["readiness_cases"].array)
        XCTAssertEqual(cases.count, 16)
        for row in cases {
            let request = row["request"]
            let result = try SharedModelCatalog.readiness(groups: try XCTUnwrap(request["groups"].array),
                selected: try XCTUnwrap(request["selected"].string), planAvailable: request["plan_available"].bool ?? false)
            XCTAssertEqual(result["state"], row["expected"]["state"], row["name"].string ?? "")
            XCTAssertEqual(result["alternative"], row["expected"]["alternative"], row["name"].string ?? "")
            XCTAssertEqual(result["provider"], row["expected"]["provider"], row["name"].string ?? "")
        }
    }
    private func merged(_ base: [String: Any], _ change: [String: Any]) -> [String: Any] {
        var result = base
        for (key, value) in change {
            if let old = result[key] as? [String: Any], let next = value as? [String: Any] { result[key] = merged(old, next) }
            else { result[key] = value }
        }
        return result
    }
    private func check(_ actual: Any?, _ expected: Any, path: String) {
        if let object = expected as? [String: Any] {
            guard let value = actual as? [String: Any] else { return XCTFail("\(path): expected object") }
            for (key, child) in object { check(value[key], child, path: path + "." + key) }
        } else if let array = expected as? [Any] {
            guard let value = actual as? [Any], value.count == array.count else { return XCTFail("\(path): wrong array") }
            for (i, child) in array.enumerated() { check(value[i], child, path: path + "[\(i)]") }
        } else {
            XCTAssertEqual(actual as? NSObject, expected as? NSObject, path)
        }
    }
    func testSharedRoutingFixture() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let value = try JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/data/model-routing-cases.json")))
        let fixture = try XCTUnwrap(value as? [String: Any]), base = try XCTUnwrap(fixture["base"] as? [String: Any])
        let rows = try XCTUnwrap(fixture["cases"] as? [[String: Any]])
        XCTAssertEqual(rows.count, 67)
        for row in rows {
            let request = merged(base, try XCTUnwrap(row["request"] as? [String: Any]))
            let actual = try ProviderCoreSettings.call(try XCTUnwrap(request["action"] as? String), request)
            check(actual, try XCTUnwrap(row["expected"]), path: row["name"] as? String ?? "case")
        }
    }

    func testHostAdapterUsesCurrentKeysAndSettings() throws {
        var provider = ProviderSettings(id: "custom", baseURL: URL(string: "https://example.test/v1")!,
            requiresAPIKey: true, models: [.init(id: "example", purposes: ["llm", "vision"])])
        let selection = ModelSelection(stage1Model: "custom:example", stage2Model: "custom:example")
        func route(_ key: Bool) throws -> [String: Any] {
            try ProviderModelReference.target("custom:example", providers: [provider], models: selection, keys: ["custom": key])
        }
        XCTAssertEqual(try route(false)["available"] as? Bool, false)
        XCTAssertEqual(try route(true)["available"] as? Bool, true)
        provider.enabledModels = ["example": false]
        XCTAssertEqual(try route(true)["available"] as? Bool, false)
        provider.enabledModels = ["example": true]
        let choices = try ProviderModelReference.choices(providers: [provider], models: selection, purpose: "llm", facts: .init(keys: ["custom": true]))
        let groups = try XCTUnwrap(choices["groups"] as? [String: [String: Any]])
        let rows = try XCTUnwrap(groups["custom"]?["models"] as? [[String: Any]])
        XCTAssertEqual(rows.first?["id"] as? String, "example")
        XCTAssertEqual(rows.first?["available"] as? Bool, true)
    }

    func testUnsupportedPurposeIsNotOffered() throws {
        let provider = ProviderSettings(id: "custom", baseURL: URL(string: "http://127.0.0.1:1/v1")!,
            models: [.init(id: "blocked-purpose", purposes: ["llm"], unsupportedPurposes: ["llm"])])
        let selection = ModelSelection(stage1Model: "custom:blocked-purpose", stage2Model: "custom:blocked-purpose")
        let target = try ProviderModelReference.target("custom:blocked-purpose", providers: [provider], models: selection, keys: ["custom": true])
        XCTAssertEqual(target["offered"] as? Bool, false, "\(target)")
    }

    func testPlanDefaultsAndChangedSession() throws {
        let session = ChatGPTPlanSession(profileID: "profile", generation: 1)
        let publication = ChatGPTPlanPublication(profileID: "profile", generation: 1,
            models: [.init(id: "plan-model", label: "Plan")], published: ["plan-model"])
        let facts = ProviderRoutingFacts(plan: .init(session: session, activeSession: session, publication: publication))
        let selection = ModelSelection(stage1Model: "chatgpt:plan-model", stage2Model: "chatgpt:plan-model")
        let vision = try ProviderModelReference.target("chatgpt:plan-model", providers: [.personalPlan], models: selection,
            stage: "vision", operation: "vision_advice", signIn: facts.signIn)
        XCTAssertEqual(vision["available"] as? Bool, true)
        let changed = ProviderRoutingFacts(plan: .init(session: session,
            activeSession: .init(profileID: "profile", generation: 2), publication: publication))
        let blocked = try ProviderModelReference.target("chatgpt:plan-model", providers: [.personalPlan], models: selection,
            stage: "vision", operation: "vision_advice", signIn: changed.signIn)
        XCTAssertEqual(blocked["reason"] as? String, "chatgpt_session_changed")
        let demo = try ProviderModelReference.target("chatgpt:plan-model", providers: [.personalPlan], models: selection,
            operation: "demo", signIn: facts.signIn)
        XCTAssertEqual(demo["reason"] as? String, "chatgpt_operation_not_supported")
    }

    func testBareReferenceUsesCurrentStageDefault() throws {
        let first = ProviderSettings(id: "first", baseURL: URL(string: "https://first.example/v1")!, requiresAPIKey: false,
            models: [.init(id: "shared"), .init(id: "first-default")])
        let second = ProviderSettings(id: "second", baseURL: URL(string: "https://second.example/v1")!, requiresAPIKey: false,
            models: [.init(id: "shared"), .init(id: "second-default")])
        var selection = ModelSelection(stage1Model: "first:first-default", stage2Model: "second:second-default")
        func target(_ stage: String) throws -> [String: Any] {
            try ProviderModelReference.target("shared", providers: [first, second], models: selection, stage: stage)
        }
        XCTAssertEqual(try target("stage1")["provider"] as? String, "first")
        XCTAssertEqual(try target("stage2")["provider"] as? String, "second")
        selection.stage2Model = "first:first-default"
        XCTAssertEqual(try target("stage2")["provider"] as? String, "first")
    }
}
