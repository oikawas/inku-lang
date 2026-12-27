import Foundation
import Observation
import SwiftUI

/// What goes when the app ends now.
struct EndingLoss: Equatable, Sendable {
    /// The boxes, and the texts of the open windows, in reading order.
    var writing: [WritingField] = []
    /// A refinement window shows options that are not saved.
    var candidates = false
    /// Things moved are on their way into a work. No step inside the app loses them.
    var saving = false
    var isEmpty: Bool { writing.isEmpty && !candidates && !saving }
}

/// One way out of the app asks at most once. Two askers lead here on the Mac: the main window's dialog for its close
/// button, and the app delegate for ⌘Q, a log out and a restart.
@MainActor @Observable final class AppEnding {
    /// The texts of the windows over the main one, while they are open.
    private var windows: [UUID: @MainActor () -> WritingField?] = [:]
    /// Things moved are being saved (`GrabSession`); set where the session is made.
    var savesUnderWay: @MainActor () -> Bool = { false }
    /// The demo replaces the pictures by itself; it is not asked about.
    var demoRunning: @MainActor () -> Bool = { false }
    /// Open sheets the app may end behind. Any other sheet has work under way and stops ⌘Q, as a sheet always has.
    private(set) var sheets: Set<UUID> = []
    /// The author let everything go; the end that follows does not ask again.
    private(set) var letGo = false
    /// Opens the main window again.
    @ObservationIgnored private var openMain: (@MainActor () -> Void)?
    private var mainOpen = false
    @ObservationIgnored private var asking = false

    func windowOpened(_ id: UUID, holding: @escaping @MainActor () -> WritingField?) { windows[id] = holding }
    func windowClosed(_ id: UUID) { windows[id] = nil }
    func sheetOpened(_ id: UUID) { sheets.insert(id) }
    func sheetClosed(_ id: UUID) { sheets.remove(id) }
    var windowWriting: [WritingField] { windows.values.compactMap { $0() } }

    func mainWindowOpened(reopen: @escaping @MainActor () -> Void) { openMain = reopen; mainOpen = true; letGo = false }
    /// The main window closed: true when the author chose to end the app there.
    func mainWindowClosed() -> Bool { mainOpen = false; return letGo }
    func letGoNow() { letGo = true }
    /// The app did not end after all.
    func goesOn() { letGo = false }

    /// The delegate's answer to a request to end the app. `ask` waits for the author; a request while it waits is
    /// refused, and the one already asked goes on. Staying brings back a main window that was closed.
    func mayEnd(asking question: @MainActor () -> InkuConfirmation?, _ ask: @MainActor (InkuConfirmation) -> InkuConfirmation.Answer) -> Bool {
        guard !asking else { return false }
        guard !letGo, let question = question() else { return true }
        asking = true
        defer { asking = false }
        guard ask(question) != .run else { return true }
        if !mainOpen { openMain?() }
        return false
    }
}

/// A refinement window's model, found through the runs it started.
@MainActor protocol HoldsCandidates: AnyObject { var hasUnsaved: Bool { get } }
extension RefinementModel: HoldsCandidates {}
extension ComparisonModel: HoldsCandidates {}
extension ToolChangeModel: HoldsCandidates {}
extension CompositionFormModel: HoldsCandidates {}
extension SavedScoreVariantModel: HoldsCandidates {}

extension AppModel {
    /// What the end of the app would lose. Text a drawing was sent from counts: its work is not saved yet. Unsaved
    /// examples count during the demo too, which does not touch them.
    func lostByEnding() -> EndingLoss {
        guard !usesDrawDefaults else { return EndingLoss() }
        let examples: [WritingField] = self.examples.dirty ? [.examples] : []
        guard !ending.demoRunning() else { return EndingLoss(writing: examples) }
        let written = Set(unfinishedWriting(countingSent: true) + ending.windowWriting + examples)
        return EndingLoss(writing: WritingField.allCases.filter(written.contains), candidates: runStops.holdsCandidates,
                          saving: ending.savesUnderWay())
    }

    /// The question before the app ends, or nil when nothing goes.
    func endingQuestion() -> InkuConfirmation? {
        let loss = lostByEnding()
        return loss.isEmpty ? nil : display.endingQuestion(loss)
    }
}

@MainActor extension DisplaySettings {
    func endingQuestion(_ loss: EndingLoss) -> InkuConfirmation {
        let writes = loss.writing.contains { $0 != .moved }, moves = loss.writing.contains(.moved)
        var lines = loss.writing.isEmpty ? [] : [leaveWritingMessage(loss.writing)]
        if loss.candidates { lines.append(label("推敲の候補は、まだ保存していません。", "The refinement options are not saved yet.")) }
        if loss.saving { lines.append(label("動かした物を保存している途中です。", "The things you moved are still being saved.")) }
        let onlyMoves = !writes && !loss.candidates
        let onlyCandidates = loss.candidates && loss.writing.isEmpty && !loss.saving
        return InkuConfirmation(heading: onlyMoves ? label("動かした物を捨てて終了しますか？", "Discard the moves and quit?")
                                    : onlyCandidates ? label("推敲の候補を捨てて終了しますか？", "Discard the refinement options and quit?")
                                    : label("書きかけを捨てて終了しますか？", "Discard your changes and quit?"),
                                message: lines.joined(separator: "\n"), runLabel: label("捨てて終了", "Discard and quit"), destructive: true,
                                stayLabel: writes && !moves ? webCopy("leaveWritingStay", "書き続ける")
                                    : moves && onlyMoves ? webCopy("grabLeaveStay", "動かし続ける")
                                    : webCopy("leaveWritingStayHere", "このまま続ける"))
    }
}

/// A sheet the app may end behind, after the question.
private struct InkuSheetEnding: ViewModifier {
    let model: AppModel
    @State private var id = UUID()

    func body(content: Content) -> some View {
        content
            .onAppear { model.ending.sheetOpened(id) }
            .onDisappear { model.ending.sheetClosed(id) }
    }
}

/// Counts the text of an open window among what the end of the app loses.
private struct InkuWindowWriting: ViewModifier {
    let model: AppModel
    let holding: @MainActor () -> WritingField?
    @State private var id = UUID()

    func body(content: Content) -> some View {
        content
            .onAppear { model.ending.windowOpened(id, holding: holding) }
            .onDisappear { model.ending.windowClosed(id) }
    }
}

extension View {
    /// Not for a sheet with work under way that the end would cut short (an export, an import).
    @ViewBuilder func inkuAppMayEnd(_ model: AppModel, when allowed: Bool = true) -> some View {
        if allowed { modifier(InkuSheetEnding(model: model)) } else { self }
    }

    func inkuWindowWriting(_ model: AppModel, _ holding: @escaping @MainActor () -> WritingField?) -> some View {
        modifier(InkuWindowWriting(model: model, holding: holding))
    }
}
