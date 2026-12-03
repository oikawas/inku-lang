import XCTest
@testable import InkuUI

final class PhoneDrawGuideTests: XCTestCase {
    private let chatGPT = PhoneDrawGuide.Shortcut(reference: "chatgpt:gpt-6.1-terra", modelName: "ChatGPT / terra", publishes: true)

    private func openAI(key: Bool) -> PhoneDrawGuide.Facts {
        var f = PhoneDrawGuide.Facts()
        f.reference = "openai:gpt-5.6-terra"; f.modelName = "OpenAI / gpt-5.6-terra"; f.providerID = "openai"
        f.providerName = "OpenAI"; f.providerRegistered = true; f.requiresKey = true; f.keyConfigured = key; f.modelAvailable = key
        return f
    }

    func testStepsNameWhatIsMissingAndKeepTheShortcutOnlyWhileNotReady() {
        // (a) no key: the key step is the first problem, and the shortcut stays.
        let noKey = PhoneDrawGuide(purpose: .describe, facts: openAI(key: false), shortcut: chatGPT)
        XCTAssertFalse(noKey.ready)
        XCTAssertEqual(noKey.problem?.kind, .key)
        XCTAssertEqual(noKey.shortcut, chatGPT)
        // (b) ChatGPT not signed in.
        var plan = PhoneDrawGuide.Facts()
        plan.reference = "chatgpt:gpt-6.1-terra"; plan.providerRegistered = true; plan.chatGPT = true; plan.signedIn = false
        XCTAssertEqual(PhoneDrawGuide(purpose: .describe, facts: plan, shortcut: nil).problem?.kind, .signIn)
        // (c) everything done: ready, shortcut dropped.
        let ready = PhoneDrawGuide(purpose: .describe, facts: openAI(key: true), shortcut: chatGPT)
        XCTAssertTrue(ready.ready)
        XCTAssertNil(ready.problem)
        XCTAssertNil(ready.shortcut)
        // (d) no model chosen: only the first step, not done.
        let none = PhoneDrawGuide(purpose: .camera, facts: PhoneDrawGuide.Facts(), shortcut: nil)
        XCTAssertEqual(none.steps, [.init(kind: .chosen, done: false)])
        XCTAssertFalse(none.ready)
        var classified = openAI(key: false)
        classified.readinessState = "not_offered"
        XCTAssertEqual(PhoneDrawGuide(purpose: .describe, facts: classified, shortcut: nil).problem?.kind, .model)
        classified.readinessState = "api_key_missing"
        XCTAssertEqual(PhoneDrawGuide(purpose: .describe, facts: classified, shortcut: nil).problem?.kind, .key)
    }

    func testFetchCatalogShortcutIsKeptWhenNotReady() {
        let fetch = PhoneDrawGuide.Shortcut(reference: "chatgpt:gpt-6.1-terra", modelName: "ChatGPT", publishes: true, fetchesCatalog: true)
        XCTAssertEqual(PhoneDrawGuide(purpose: .describe, facts: openAI(key: false), shortcut: fetch).shortcut, fetch)
        // Even when the chosen model is the same reference, it stays because it publishes.
        var plan = PhoneDrawGuide.Facts()
        plan.reference = "chatgpt:gpt-6.1-terra"; plan.providerRegistered = true; plan.chatGPT = true; plan.signedIn = true
        XCTAssertEqual(PhoneDrawGuide(purpose: .describe, facts: plan, shortcut: fetch).shortcut, fetch)
    }
}
