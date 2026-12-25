import Foundation
import InkuHost
import InkuPersistence

extension AppModel {
    /// The author opens a work: the strip, the arrows, the Library, the lineage and a work's menu all come here, and
    /// what must be settled before the work on screen is left belongs here. `selectWork` itself only shows the work;
    /// the start of the app, the iPhone and the end of a drawing use it directly. Unsaved writing the work would replace is
    /// asked about first; staying changes nothing.
    ///
    /// `leaving` runs just before the work is shown (back from the batch's pictures, for one), `then` once it is on
    /// screen. Neither runs when the work is not opened;
    /// `then` has no default, so that a trailing closure is always `then`. Returns whether this work is the one on screen.
    @discardableResult
    func openWorkForAuthor(_ work: SavedWork, leaving: () -> Void = {}, then: () async -> Void) async -> Bool {
        guard !isBrowsingLocked, await mayLose(lostByOpening(work), .open), !isBrowsingLocked else { return false }
        // Opened over itself, a work shows as it is saved. A save already sent goes on.
        if let grab = grabInUse, grab.isOpen, grab.phase != .saved { grab.end() }
        leaving()
        await selectWork(work)
        guard selectedWorkID == work.id else { return false }
        await then()
        return true
    }
}

/// The questions before a step the author starts. The functions that show, empty or draw never ask; their entrances in
/// the window and its menus do. One question for one press, and none on the iPhone, whose boxes hold no such writing.
extension AppModel {
    /// What the boxes hold, with a word still being composed in them.
    private func writingNow() -> [WritingField] {
        guard !usesDrawDefaults else { return [] }
        InkuEditorComposition.commitAll()
        return unfinishedWriting()
    }

    /// True to go on: nothing would be lost, or the author let it go. What was moved has then been put back.
    func mayLose(_ lost: [WritingField], _ step: UnfinishedWriting.Step, in presentation: CanvasFitPresentation = .workspace) async -> Bool {
        guard !usesDrawDefaults, !lost.isEmpty else { return true }
        let question = display.leaveQuestion(lost, step)
        guard await confirmer(presentation).ask(InkuConfirmation(heading: question.heading, message: question.message,
            runLabel: question.runLabel, destructive: true, stayLabel: question.cancelLabel)) == .run else { return false }
        letGo(lost)
        return true
    }

    /// The window's questions, and those of an instruction window over it.
    func confirmer(_ presentation: CanvasFitPresentation) -> InkuConfirmer {
        presentation == .editor ? editorConfirmer : windowConfirmer
    }

    private func lostByOpening(_ work: SavedWork) async -> [WritingField] {
        let writing = writingNow()
        var isImage: Bool?
        if writing.contains(.picture) || writing.contains(.sourceNote) {
            isImage = (try? await savedConfiguration(workID: work.id)).map { $0.imageDDL != nil }
        }
        // Here a picture's work takes the picture tab from the batch tab too.
        return UnfinishedWriting.lostByOpening(writing, imageWork: isImage, batch: false)
    }

    /// Before "New" in the tab in front.
    func mayStartNew() async -> Bool {
        await mayLose(UnfinishedWriting.lostByNew(writingNow(), tab: .init(drawTab: activeDrawTab)), .new)
    }

    func lostByRun(_ run: UnfinishedWriting.StartedRun) -> [WritingField] { UnfinishedWriting.lostByRun(writingNow(), run) }

    /// Before the demo, a batch, or a work held by its instructions is drawn from its description.
    func mayStart(_ run: UnfinishedWriting.StartedRun) async -> Bool { await mayLose(lostByRun(run), .new) }

    /// Before a past batch takes the batch's box.
    func mayReplaceBatchText() async -> Bool { await mayLose(writingNow().filter { $0 == .batch }, .replace) }

    /// Before a folder's pictures are drawn. The notice about sending pictures, when it is due, names what goes too.
    func mayStartFolder() async -> Bool { await maySendPictures(losing: lostByRun(.folder)) }

    private func maySendPictures(losing lost: [WritingField]) async -> Bool {
        guard !imageWarningAcknowledged else { return await mayLose(lost, .new) }
        let answer = await windowConfirmer.ask(InkuConfirmation(heading: display.webCopy("imageUploadNoticeHeading", "画像のアップロード"),
            message: ([imageUploadNotice] + display.lossByGoingOn(lost)).joined(separator: "\n"),
            runLabel: display.webCopy("imageUploadNoticeContinue", "了解して描画する"), destructive: !lost.isEmpty))
        guard answer == .run else { return false }
        imageWarningAcknowledged = true
        letGo(lost)
        return true
    }

    private var imageUploadNotice: String {
        display.webCopy("imageUploadNoticeMessage", "画像から描画を行う場合、画像データがAIにアップロードされます。アップロードされたデータの扱いは、ユーザーが指定したモデルと、それをホストするプロバイダの規約に準じます。\nセンシティブなデータをアップロードしないでください。")
    }

    enum DrawStart: Equatable { case draw, instructions, stay }

    /// Before one work is drawn from the description or from the picture. Edited instructions would go, so they can be
    /// drawn instead.
    func askBeforeDrawing(fromPicture: Bool) async -> DrawStart {
        guard !usesDrawDefaults else { return .draw }
        let moved = lostByRun(.draw)
        guard unfinishedWriting().contains(.instructions) else {
            return await (fromPicture ? maySendPictures(losing: moved) : mayLose(moved, .new)) ? .draw : .stay
        }
        let notice = fromPicture && !imageWarningAcknowledged
        let answer = await windowConfirmer.ask(InkuConfirmation(
            heading: notice ? display.webCopy("imageUploadNoticeHeading", "画像のアップロード") : display.webCopy("confirmDdlOverwriteHeading", "編集した指示書"),
            message: ((notice ? [imageUploadNotice] : []) + [display.webCopy("confirmDdlOverwriteMessage", "指示書の編集結果が失われます、よろしいですか？")]
                + (moved.isEmpty ? [] : [display.leaveWritingMessage(moved)])).joined(separator: "\n"),
            runLabel: display.webCopy("confirmDdlOverwriteRun", "編集を捨てて描く"), destructive: true,
            secondaryLabel: canDrawInstructions ? display.webCopy("ddlPaintButton", "指示書から描画") : nil))
        switch answer {
        case .run:
            if notice { imageWarningAcknowledged = true }
            letGo(moved)
            return .draw
        case .secondary:
            letGo(moved)
            return .instructions
        case .stay: return .stay
        }
    }

    private var canDrawInstructions: Bool { !ddlBoxRangeBlocked && DDLSource.hasBody(instructionsBox?.text ?? "") }

    /// Draws the instructions of the new-instructions window. They take the boxes over, so what else is in them is asked
    /// about, in the question about the paper when there is one.
    func drawNewDDLForAuthor(_ source: String, imported: DDLPackageImport?, placementDraft: Data?, writing: RunWriting) async -> Bool {
        await drawNewDDL(source, imported: imported, placementDraft: placementDraft, writing: writing,
                         losing: lostByRun(writing == .newInstructions ? .newInstructions : .draw))
    }
}
