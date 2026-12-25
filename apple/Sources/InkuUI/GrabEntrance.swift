import InkuHost
import InkuPersistence

/// Where moving the things of the work on the canvas starts and ends. `AppModel.grab` is the one session: the window's
/// views, its menus and the questions before a step all reach it there.
extension GrabSession {
    /// The model owns the session, so the session does not keep the model.
    @MainActor static func canvas(_ model: AppModel) -> GrabSession {
        GrabSession(source: .canvas(model), painter: .init(renderer: model.displayRenderer), outcome: .init(
            saved: { [weak model] work in await model?.showSavedRefinement(work) },
            // The save has refreshed the strip already, and the canvas stays the author's.
            savedAway: { _ in },
            lost: { [weak model] notice in
                guard let model else { return }
                let display = model.display
                // Not `errorText`: opening the next work empties that.
                model.grabLost.say(notice == .gone ? GrabCopy.text(notice, display: display) : display.webCopy("grabLostMessage", ""))
            }))
    }
}

/// Why the things of a work cannot be moved now (Web `grabBlockedBy`).
enum GrabBlock: Equatable {
    case drawing, unsaved, trashed, threeDimensional

    static func of(workID: String?, unsaved: Bool = false, trashed: Bool, drawing: Bool, threeDimensional: Bool) -> GrabBlock? {
        if drawing { return .drawing }
        if workID?.isEmpty != false || unsaved { return .unsaved }
        if trashed { return .trashed }
        return threeDimensional ? .threeDimensional : nil
    }

    @MainActor func text(_ display: DisplaySettings) -> String {
        switch self {
        case .drawing: display.webCopy("grabBlockedDrawing", "")
        case .unsaved: display.webCopy("grabBlockedUnsaved", "")
        case .trashed: display.webCopy("grabBlockedTrashed", "")
        // The Web opens its 3D over the page; here it takes the picture's place.
        case .threeDimensional: display.label("3D で表示している間は、物を動かせません。", "Things can’t be moved in the 3D view.")
        }
    }
}

extension AppModel {
    /// Counts what is moved among the unsaved writing, and a save under way among what the end of the app would lose.
    /// Called once, where the session is made.
    func countMoves(of session: GrabSession) {
        writingSources[.moved] = { [weak session] in session?.writing }
        ending.savesUnderWay = { [weak session] in session?.hasSavesUnderWay ?? false }
    }

    /// The author let this go: things moved are put back before the step goes on. The boxes are emptied by the step itself.
    func letGo(_ lost: [WritingField]) {
        if lost.contains(.moved) { grabInUse?.end() }
    }

    /// Before the canvas shows another work and the boxes stay as they are: only what was moved would go.
    func mayLeaveMoves(for workID: String?, _ step: UnfinishedWriting.Step = .open) async -> Bool {
        guard grabInUse?.workID != workID else { return true }
        return await mayLose(unfinishedWriting().filter { $0 == .moved }, step)
    }

    /// What replacing the database takes away: the pictures go, and the boxes keep their words.
    var lostByRestoring: [WritingField] { usesDrawDefaults ? [] : unfinishedWriting().filter { $0 == .moved } }

    /// `locked`: a batch, a folder or the demo runs.
    func grabBlock(for work: SavedWork?, locked: Bool, threeDimensional: Bool) -> GrabBlock? {
        GrabBlock.of(workID: work?.id, unsaved: work != nil && work?.id == previewWork?.id, trashed: work?.trashed == true,
                     drawing: isBusy || locked, threeDimensional: threeDimensional)
    }

    /// Out of moving things, back to the saved picture; what was moved and is not kept is asked about. Not while it is
    /// being kept.
    func leaveGrab() async {
        guard grab.isOpen, !grab.isKeeping else { return }
        let workID = grab.workID
        if grab.hasUnkeptMoves {
            guard await windowConfirmer.ask(InkuConfirmation(heading: display.webCopy("grabLeaveHeading", ""),
                message: display.webCopy("grabLeaveMessage", ""), runLabel: display.webCopy("grabLeaveRun", ""), destructive: true,
                stayLabel: display.webCopy("grabLeaveStay", ""))) == .run else { return }
        }
        guard !grab.isKeeping, grab.workID == workID else { return }
        grab.end()
    }
}

extension WorkspaceUIState {
    /// The work tab shows the 3D view, which its full screen is a part of, and not the picture.
    var showsThreeDimensions: Bool { (canvasThreeDimensional && Ddl3DInstallation.available) || canvasFullScreen }
}

extension SavedWorkActionState {
    /// What waits while things are moved: the refinements, the instructions and the picture's other views.
    static func waitsForGrab(_ action: String) -> Bool {
        ["layout", "ddl", "draw-ddl", "color", "color-arrangement", "ground", "tool", "model", "composition-form", "description",
         "sketch", "presentation"].contains(action) || action.hasPrefix("placement-")
    }
}
