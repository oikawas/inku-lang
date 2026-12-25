import Foundation
import Observation

/// Where the drafts are kept. The storage may refuse: a draft is then not kept, and nothing else is stopped.
@MainActor protocol DdlDraftStorage: AnyObject {
    func text(_ key: String) -> String?
    func keep(_ text: String, _ key: String) -> Bool
    func remove(_ key: String)
    var keys: [String] { get }
}

@MainActor final class DefaultsDdlDraftStorage: DdlDraftStorage {
    private let defaults: UserDefaults
    init(_ defaults: UserDefaults = .standard) { self.defaults = defaults }

    func text(_ key: String) -> String? { defaults.dictionary(forKey: key)?["ddl"] as? String }
    func keep(_ text: String, _ key: String) -> Bool {
        defaults.set(["ddl": text, "saved_at": Date()], forKey: key)
        return self.text(key) == text
    }
    func remove(_ key: String) { defaults.removeObject(forKey: key) }
    var keys: [String] { Array(defaults.dictionaryRepresentation().keys) }
}

/// The instruction windows' drafts: what the author kept with "Save", on this device only (Web `ddl-draft.ts`). A draft
/// is not a work and is in no history. New instructions have one draft, an edit one per work. A draw that went through
/// and a discard of the edits remove it, and it goes with its work.
@MainActor final class DdlDraftStore {
    enum Target: Equatable, Sendable { case new, work(String) }
    private static let prefix = "inku.ddlEditor.draft.v1:"
    private static let workPrefix = prefix + "edit:"
    private let storage: any DdlDraftStorage

    init(_ storage: any DdlDraftStorage = DefaultsDdlDraftStorage()) { self.storage = storage }

    static func key(_ target: Target) -> String {
        switch target {
        case .new: prefix + "new"
        case .work(let id): workPrefix + id
        }
    }

    func read(_ target: Target) -> String? {
        storage.text(Self.key(target)).flatMap { WritingBox.trimmed($0).isEmpty ? nil : $0 }
    }

    /// False when it was not kept. A blank text keeps none.
    func write(_ text: String, _ target: Target) -> Bool {
        guard !WritingBox.trimmed(text).isEmpty else { clear(target); return true }
        return storage.keep(text, Self.key(target))
    }

    func clear(_ target: Target) { storage.remove(Self.key(target)) }

    /// The works that have a draft.
    var works: [String] {
        storage.keys.filter { $0.hasPrefix(Self.workPrefix) }.map { String($0.dropFirst(Self.workPrefix.count)) }
    }

    /// What a window opens with: the draft when there is one and it differs from the text it would open with.
    static func opening(_ initial: String, draft: String?) -> (text: String, fromDraft: Bool) {
        if let draft, draft != initial { (draft, true) } else { (initial, false) }
    }
}

/// One instruction window's draft: the text it opened with, and what its "Save" kept.
@MainActor @Observable final class DdlWindowDraft {
    enum Notice: Equatable { case kept, loaded }
    /// Where the draft is kept; nil in a window that keeps none.
    @ObservationIgnored let target: DdlDraftStore.Target?
    @ObservationIgnored private let store: DdlDraftStore?
    /// The text the window opened with.
    let opened: String
    /// The window looked for a draft when it opened. One that did not has shown the author none, and leaves it alone.
    @ObservationIgnored private let looked: Bool
    private var fromDraft: Bool
    private var kept: String?
    private(set) var refused = false
    /// The text in the window now, where only its view holds it.
    var text: String

    init(_ store: DdlDraftStore?, _ target: DdlDraftStore.Target?, initial: String, loads: Bool = true) {
        self.store = store; self.target = store == nil ? nil : target
        looked = loads
        let draft = loads ? target.flatMap { store?.read($0) } : nil
        let opening = DdlDraftStore.opening(initial, draft: draft)
        opened = opening.text; fromDraft = opening.fromDraft; text = opening.text
    }

    var openedFromDraft: Bool { fromDraft }

    @discardableResult func save(_ text: String) -> Bool {
        let saved = target.flatMap { store?.write(text, $0) } ?? false
        kept = saved ? text : nil
        refused = !saved
        return saved
    }

    /// The instructions were drawn, or the edits were discarded.
    func forget() {
        if let target, looked || kept != nil { store?.clear(target) }
        fromDraft = false; kept = nil
    }

    func notice(_ text: String) -> Notice? { kept == text ? .kept : fromDraft ? .loaded : nil }

    /// What closing the window on this text asks.
    func question(_ text: String) -> UnfinishedWriting.EditorQuestion {
        UnfinishedWriting.editorClose(value: text, opened: opened, draft: target.flatMap { store?.read($0) }, canKeepDraft: target != nil)
    }
}

extension AppModel {
    /// Closing an instruction window by its ×, Cancel or Escape: true to close. Edits that would go are asked about
    /// first, and a draft the device would not keep leaves the window open.
    func mayCloseEditor(_ draft: DdlWindowDraft, text: () -> String) async -> Bool {
        guard !usesDrawDefaults else { return true }
        InkuEditorComposition.commitAll()
        let question = draft.question(text())
        guard question != .none else { return true }
        switch await editorConfirmer.ask(display.closeQuestion([.instructions], keepsDraft: question == .discardOrDraft)) {
        case .run: return true
        case .stay: return false
        case .secondary: return draft.save(text())
        }
    }

    /// Works that are gone leave no draft; after a restore the database says which are left.
    func forgetDraftsOfMissingWorks() async {
        guard let database = try? auxiliaryDatabase() else { return }
        for id in ddlDrafts.works {
            do { if try await database.work(id: id) == nil { ddlDrafts.clear(.work(id)) } }
            catch { NSLog("Could not look for a draft's work: %@", error.localizedDescription) }
        }
    }
}

@MainActor extension DisplaySettings {
    /// The question before a window with unsaved writing closes.
    func closeQuestion(_ lost: [WritingField], keepsDraft: Bool) -> InkuConfirmation {
        InkuConfirmation(heading: webCopy("leaveWritingCloseHeading", "書きかけを捨てて閉じますか？"), message: leaveWritingMessage(lost),
                         runLabel: webCopy("leaveWritingCloseRun", "捨てて閉じる"), destructive: true,
                         stayLabel: webCopy("leaveWritingStay", "書き続ける"),
                         secondaryLabel: keepsDraft ? webCopy("leaveWritingKeepDraft", "下書きを保存して閉じる") : nil)
    }

    /// The Web names the browser here; the app names the device.
    func draftNotice(_ notice: DdlWindowDraft.Notice) -> String {
        switch notice {
        case .loaded: webCopy("ddlDraftLoaded", "保存した下書きを読み込みました。")
        case .kept: Self.onMac ? label("この Mac に下書きを保存しました。", "Saved a draft on this Mac.")
            : label("この iPad に下書きを保存しました。", "Saved a draft on this iPad.")
        }
    }
    var draftRefusal: String {
        Self.onMac ? label("この Mac に下書きを保存できませんでした。", "This Mac could not save the draft.")
            : label("この iPad に下書きを保存できませんでした。", "This iPad could not save the draft.")
    }
    private static var onMac: Bool {
        #if os(macOS)
        true
        #else
        false
        #endif
    }
}
