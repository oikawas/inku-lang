import Foundation
import InkuPersistence
import Observation

/// An editor's draft does not become authoring input until the author confirms it.
@MainActor @Observable
public final class DdlEditingSession: Identifiable {
    public nonisolated let id = UUID()
    let placement = PlacementDraft()
    public var draft: String
    private let initialText: String
    private let sourceWorkID: String?
    private let sourceRevision: String
    private let sourceWork: SavedWork?
    /// The text the window opened with, and the draft kept of its work.
    let window: DdlWindowDraft
    public var work: SavedWork? { sourceWork }

    public init(model: AppModel) {
        initialText = model.ddlText
        draft = initialText
        window = DdlWindowDraft(nil, nil, initial: initialText)
        sourceWorkID = model.displayedWork?.id
        sourceRevision = model.authoringRevision
        sourceWork = nil
    }

    public convenience init(work: SavedWork, draft: String? = nil, placementRecord: Data? = nil) {
        self.init(work: work, draft: draft, placementRecord: placementRecord, drafts: nil)
    }

    /// The draft kept of this work opens in place of the box's text. The box's placement belongs to that text and
    /// does not come with it.
    init(work: SavedWork, draft: String? = nil, placementRecord: Data? = nil, drafts: DdlDraftStore?) {
        initialText = work.ddl ?? ""
        window = DdlWindowDraft(drafts, .work(work.id), initial: draft ?? initialText)
        placement.record = window.openedFromDraft ? nil : placementRecord
        self.draft = window.opened
        sourceWorkID = work.id
        sourceRevision = "0"
        sourceWork = work
    }

    public func canSubmit(to model: AppModel) -> Bool {
        if let sourceWork {
            return !model.isBusy && !sourceWork.trashed && !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        }
        return model.canEditCurrentDDL && model.displayedWork?.id == sourceWorkID
            && model.authoringRevision == sourceRevision
            && !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    public func insert(_ word: String) {
        guard !word.isEmpty else { return }
        if !draft.isEmpty, draft.last?.isWhitespace == false { draft += "\n" }
        draft += word
    }

    public func cancel() { draft = initialText }

    /// Web DdlEditorDialog: discard returns to the work's saved instructions; a new DDL has none.
    public var discardTarget: String? { sourceWork == nil ? nil : initialText }

    public func commit(to model: AppModel) async -> Bool {
        guard canSubmit(to: model) else { return false }
        if let work = sourceWork ?? model.displayedWork, !work.trashed {
            return await model.drawEditedDDL(work: work, source: draft, presentation: .editor, placementDraft: placement.record)
        }
        let previousInput = model.ddlText
        model.ddlText = draft
        guard model.canCommitDDL else { model.ddlText = previousInput; return false }
        await model.commitDDL(wildOverride: model.wild, presentation: .editor)
        let committed = model.errorText == nil && model.visibleDDL == draft
        if !committed, model.displayedWork?.id == sourceWorkID, model.authoringRevision == sourceRevision {
            model.ddlText = previousInput
        }
        return committed
    }
}
