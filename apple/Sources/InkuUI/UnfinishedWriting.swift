import Foundation
import InkuHost

/// What the author wrote and has not saved, and which of it a step away would lose
/// (Web `features/work/unfinished-writing.ts`). A box is compared with the text the app itself last put there, not
/// with the work on the canvas. The screens ask before such a step, and only then.
///
/// `batch` is the batch tab's text; `picture` and `folder` are a chosen picture and a chosen folder that have not been
/// drawn yet; `title` is the title being typed for a work, lost only when the app is left; `moved` is what was moved in
/// the picture and is not kept; `examples` is the settings' unsaved examples, lost only when the app ends. `allCases` is the order the names are read in.
public enum WritingField: String, CaseIterable, Sendable {
    case description, instructions, sourceNote, batch, picture, folder, title, moved, examples
}

/// One box: its text, and the text the app put there (or saved) last.
struct WritingBox: Equatable, Sendable {
    var text: String?
    var settled: String?
    /// The text was sent and is being drawn: it becomes a saved work.
    var drawing = false

    /// Whether the box holds writing that exists nowhere else. An emptied box holds none.
    var holdsUnsavedWriting: Bool {
        let written = Self.trimmed(text)
        return !written.isEmpty && !drawing && written != Self.trimmed(settled)
    }

    static func trimmed(_ text: String?) -> String { (text ?? "").trimmingCharacters(in: .whitespacesAndNewlines) }
}

/// What a drawing does to the boxes once its work is saved: a box named here takes the saved work's text, and any
/// other box that holds unsaved writing keeps it. Nothing changes while the drawing has not been saved.
public struct RunWriting: Equatable, Sendable {
    /// The boxes whose text the drawing was made from.
    public var sent: Set<WritingField>
    /// The boxes the author lets go of when starting it, by the question asked before.
    public var given: Set<WritingField>
    var taken: Set<WritingField> { sent.union(given) }

    /// A drawing whose words come from a window or from the app: it leaves the boxes alone.
    public static let none = Self(sent: [], given: [])
    public static let description = Self(sent: [.description], given: [.instructions])
    public static let picture = Self(sent: [.picture, .sourceNote], given: [.instructions])
    public static let instructions = Self(sent: [.instructions], given: [])
    /// The window of new instructions.
    public static let newInstructions = Self(sent: [.instructions], given: [.description])
    public static let demo = Self(sent: [], given: [.instructions])
    static let everything = Self(sent: Set(WritingField.allCases), given: [])
}

enum UnfinishedWriting {
    static func fields(_ boxes: [WritingField: WritingBox]) -> [WritingField] {
        WritingField.allCases.filter { boxes[$0]?.holdsUnsavedWriting == true }
    }

    /// Opening a work replaces the description and the instructions. The picture tab's picture and source note go only
    /// when a picture's work takes that tab; where the work is not known yet (`imageWork` nil), it may.
    static func lostByOpening(_ writing: [WritingField], imageWork: Bool?, batch: Bool) -> [WritingField] {
        let pictureTab = !batch && imageWork != false
        return writing.filter {
            [.description, .instructions, .moved].contains($0) || (pictureTab && [.sourceNote, .picture].contains($0))
        }
    }

    enum Tab: Sendable {
        case single, batch, folder, image
        /// `AppModel.activeDrawTab`.
        init(drawTab: String) {
            switch drawTab {
            case "image": self = .image
            case "batch_text": self = .batch
            case "batch_image": self = .folder
            default: self = .single
            }
        }
        /// The boxes "New" empties here, beside the instructions of the work shown.
        var boxes: Set<WritingField> {
            switch self {
            case .single: [.description]
            case .batch: [.batch]
            case .folder: [.folder]
            case .image: [.sourceNote, .picture]
            }
        }
    }

    static func lostByNew(_ writing: [WritingField], tab: Tab) -> [WritingField] {
        writing.filter { [.instructions, .moved].contains($0) || tab.boxes.contains($0) }
    }

    /// What a run the author starts replaces when its results are shown. The boxes it is drawn from are not lost: they
    /// become the work. `draw` is the drawing of one work from the boxes; it replaces only the picture.
    enum StartedRun: CaseIterable, Sendable { case draw, demo, batch, batchAgain, folder, fork, newInstructions }

    static func lostByRun(_ writing: [WritingField], _ run: StartedRun) -> [WritingField] {
        writing.filter {
            $0 == .moved || (run != .draw && $0 == .instructions) || (run == .batchAgain && $0 == .batch)
                || (run == .newInstructions && $0 == .description)
        }
    }

    enum EditorQuestion: Equatable, Sendable { case none, discard, discardOrDraft }

    /// What closing the instruction editor asks: nothing, or with the draft offered where one can be kept.
    static func editorClose(value: String, opened: String, draft: String?, canKeepDraft: Bool) -> EditorQuestion {
        let value = WritingBox.trimmed(value)
        if value.isEmpty || value == WritingBox.trimmed(opened) || (draft != nil && value == WritingBox.trimmed(draft)) { return .none }
        return canKeepDraft ? .discardOrDraft : .discard
    }

    enum Step: Sendable { case open, new, replace }
    struct Question: Equatable, Sendable {
        let heading: String
        let message: String
        let runLabel: String
        let cancelLabel: String
    }
}

@MainActor extension DisplaySettings {
    /// The question's text: which boxes hold the writing that would go.
    func leaveWritingMessage(_ lost: [WritingField]) -> String {
        func names(_ from: [WritingField: String]) -> [String] { lost.compactMap { from[$0] } }
        let written = names([.description: webCopy("inputSectionLabel", "記述"), .instructions: webCopy("leaveWritingInstructions", "指示書"),
                             .sourceNote: webCopy("imageProvenanceLabel", "来歴"), .batch: webCopy("leaveWritingBatch", "バッチの記述"),
                             .title: webCopy("workTitleLabel", "作品名"), .examples: webCopy("examplesTitle", "例文")])
        let undrawn = names([.picture: webCopy("leaveWritingPicture", "選んだ画像"), .folder: webCopy("leaveWritingFolder", "選んだフォルダの画像")])
        var lines: [String] = []
        if !written.isEmpty { lines.append(webCopyList("leaveWritingMessage", written)) }
        if !undrawn.isEmpty { lines.append(webCopyList("leaveWritingUndrawn", undrawn)) }
        if lost.contains(.moved) { lines.append(webCopy("grabLeaveMessage", "動かした物は、まだ残していません。")) }
        return lines.joined(separator: "\n")
    }

    /// The lines another question takes over, when going on from it loses something too.
    func lossByGoingOn(_ lost: [WritingField]) -> [String] {
        guard !lost.isEmpty else { return [] }
        return [leaveWritingMessage(lost), lost.allSatisfy { $0 == .moved }
            ? webCopy("grabLeaveGoes", "続けると、動かした物は元に戻ります。") : webCopy("leaveWritingGoes", "続けると、書きかけは消えます。")]
    }

    /// The question asked before such a step. What was moved is not writing: where it goes alone, the words say so.
    func leaveQuestion(_ lost: [WritingField], _ step: UnfinishedWriting.Step) -> UnfinishedWriting.Question {
        let moved = lost.contains(.moved), only = moved && lost.count == 1
        let heading: String, run: String
        switch step {
        case .open:
            heading = only ? webCopy("grabLeaveOpenHeading", "動かした物を捨てて移りますか？") : webCopy("leaveWritingOpenHeading", "書きかけを捨てて移りますか？")
            run = webCopy("leaveWritingOpenRun", "捨てて移る")
        case .new:
            heading = only ? webCopy("grabLeaveNewHeading", "動かした物を捨てて新しく始めますか？") : webCopy("leaveWritingNewHeading", "書きかけを捨てて新しく始めますか？")
            run = webCopy("leaveWritingNewRun", "捨てて始める")
        case .replace:
            heading = webCopy("leaveWritingReplaceHeading", "書きかけを捨てて入れ替えますか？")
            run = webCopy("leaveWritingReplaceRun", "捨てて入れ替える")
        }
        return .init(heading: heading, message: leaveWritingMessage(lost), runLabel: run,
                     cancelLabel: only ? webCopy("grabLeaveStay", "動かし続ける")
                        : moved ? webCopy("leaveWritingStayHere", "このまま続ける") : webCopy("leaveWritingStay", "書き続ける"))
    }
}

@MainActor extension DisplaySettings {
    func leaveConfirmation(_ lost: [WritingField], _ step: UnfinishedWriting.Step) -> InkuConfirmation {
        let question = leaveQuestion(lost, step)
        return InkuConfirmation(heading: question.heading, message: question.message, runLabel: question.runLabel,
                                destructive: true, stayLabel: question.cancelLabel)
    }
}

/// The instructions the author is editing, and the work they are an edit of; without a work they belong to none.
struct InstructionsBox: Equatable, Sendable {
    var workID: String?
    var text: String
    /// The work's own instructions, or the ones the app put here.
    var settled: String
    /// The file the text was read from, with the macros it brings; a drawing without a parent needs them.
    var imported: DDLPackageImport? = nil
    var holdsWriting: Bool { WritingBox(text: text, settled: settled).holdsUnsavedWriting }
}

/// The boxes as a run started from them. A box the author rewrote since is not the run's any more.
struct RunBoxes: Sendable {
    var writing: RunWriting
    var description: String
    var instructions: String?
    var provenance: String
    var picture: Data?
    /// The instructions sent, when the run was drawn from them; a window sends its own, not the box's.
    var source: String?
}
