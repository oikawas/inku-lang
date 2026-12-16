import SwiftUI
import InkuHost
import InkuPersistence
import Observation

@MainActor @Observable
final class DdlHoverState {
    var index: Int?
}

@MainActor
struct DdlHoverPreview: View {
    let hover: DdlHoverState
    let enabled: Bool
    let calls: [PluginCall]
    let model: AppModel
    let text: String

    var body: some View {
        if enabled, let index = hover.index,
           let call = calls.first(where: { NSLocationInRange(index, $0.range) }) {
            PluginCallPreview(call: call, model: model, language: model.instructionLanguage(for: text))
                .allowsHitTesting(false).padding(8)
        }
    }
}

/// Web DdlViewer: the displayed work's instructions in a compact editor (no line numbers). The author edits a
/// draft; drawing happens only through "Draw from instructions". Read-only while drawing or without a saved work.
@MainActor
struct DdlBoxEditor: View {
    @Bindable var model: AppModel
    let work: SavedWork
    let editable: Bool
    var growsToFit = false
    @State private var pluginCalls: [PluginCall] = []
    @State private var pluginCallsRevision = 0
    @State private var pluginSource = ""
    @State private var hover = DdlHoverState()
    @Environment(\.inkuTooltipsCovered) private var tooltipsCovered
    private var highlighter: DdlHighlighter { model.ddlHighlighter.withCalls(pluginSource == text ? pluginCalls : []) }
    @State private var completionStates: [CompletionRangeState] = []
    @State private var completionSource = ""
    @State private var rangeStatus = RangeEditorStatus()
    /// Web `invalidSource`: an invalid range in the editor, or any unreadable numeric range in the text.
    private var invalidSource: Bool { rangeStatus.invalid || CompositionRanges.scan(text).contains { $0.bounds == nil } }

    init(model: AppModel, work: SavedWork, editable: Bool, growsToFit: Bool = false) {
        self.model = model
        self.work = work
        self.editable = editable
        self.growsToFit = growsToFit
    }

    private var text: String { model.ddlBoxText(for: work) }
    private var activeLines: [Int] {
        guard model.compositionBoxWorkID == work.id, text == model.compositionBoxSource,
              let number = model.activeCompositionThing else { return [] }
        return CompositionThings.lines(model.compositionUnits, for: number)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            InkuTextEditor(text: Binding(get: { model.ddlBoxText(for: work) }, set: { model.setDdlBoxText($0, for: work) }),
                           isEditable: editable, accessibilityLabel: model.display.webCopy("ddlEditorInstructions", "指示書"),
                           style: .ddlCompact,
                           marks: { [highlighter, completionStates, completionSource, activeLines, highlight = model.placementBox.highlight] source in
                               let lineIndex = BatchEditorLineIndex(source)
                               let length = (source as NSString).length
                               let marks = activeLines.compactMap { line -> InkuEditorMark? in
                                   guard lineIndex.starts.indices.contains(line) else { return nil }
                                   let start = lineIndex.starts[line]
                                   let end = line + 1 < lineIndex.starts.count ? lineIndex.starts[line + 1] : length
                                   return InkuEditorMark(range: NSRange(location: start, length: max(0, end - start)), style: .compositionThing)
                               }
                               let active = highlight.flatMap { NSMaxRange($0) <= source.utf16.count ? InkuEditorMark(range: $0, style: .compositionThing) : nil }
                               return (active.map { [$0] } ?? []) + highlighter.marks(source) + (source == completionSource ? CompletionRangeStyle.marks(completionStates) : []) + marks
                           },
                           marksKey: .placement(model.saijikiRevision, pluginCallsRevision, pluginSource == text, completionStates, completionSource, model.activeCompositionThing, model.placementBox.highlight),
                           insertion: Binding(get: { model.ddlBoxInsertion }, set: { model.ddlBoxInsertion = $0 }),
                           reveal: Binding(get: { model.placementBox.visible ? model.placementBox.reveal : model.revealCompositionLine }, set: { model.revealCompositionLine = $0 }),
                           rangeTable: CompositionRanges.table, placementDraft: model.placementBox, placementWorkID: work.id,
                           onRangeStatus: { status in
                               rangeStatus = status
                               if let span = status.placementSpan { model.placementBox.select(span: span, source: text) }
                               model.rangePreview = status.preview
                           },
                           completions: model.ddlCompletions, onCharacterHover: { index, line in
                               hover.index = index
                               if let index, model.placementBox.query?.source.utf8.elementsEqual(text.utf8) == true,
                                  let row = model.placementBox.states?.rows.first(where: { NSLocationInRange(index, $0.span) }) {
                                   model.placementBox.selected = row.id
                               }
                               guard model.compositionBoxWorkID == work.id, text == model.compositionBoxSource, let line else {
                                   if model.activeCompositionThing != nil { model.activeCompositionThing = nil }
                                   return
                               }
                               let thing = CompositionThings.thing(model.compositionUnits, atLine: line)
                               if model.activeCompositionThing != thing { model.activeCompositionThing = thing }
                           }, growsToFit: growsToFit)
                .frame(minHeight: 100, maxHeight: growsToFit ? nil : 220)
                .overlay(alignment: .leading) { Rectangle().fill(.quaternary).frame(width: 2) }
                .overlay(alignment: .topTrailing) {
                    DdlHoverPreview(hover: hover, enabled: !tooltipsCovered && model.display.preferences.showTooltips && pluginSource == text,
                                    calls: pluginCalls, model: model, text: text)
                }
            if work.id == model.selectedWorkID {
                PlacementControls(model: model, work: work, draft: model.placementBox,
                    text: Binding(get: { text }, set: { model.setDdlBoxText($0, for: work) }),
                    blocked: !editable || invalidSource || rangeStatus.composing)
            }
            if completionSource == text { CompletionRangeSummary(display: model.display, states: completionStates) }
            if invalidSource {
                Text(model.display.localized("横1/3〜2/3、縦2/3〜1 の形で、0〜1の数を、始まりを終わりより小さく書いてください。「-」「－」も使えます。枠は最後の有効な範囲です"))
                    .inkuFont(12).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
        }
        // Web DdlViewer `paintBlocked`: an invalid range or an IME composition holds drawing back.
        .onChange(of: invalidSource || rangeStatus.composing || !model.placementBox.ready(text, workID: work.id), initial: true) { _, blocked in model.ddlBoxRangeBlocked = blocked }
        .onDisappear { model.rangePreview = nil; model.ddlBoxRangeBlocked = false }
        // Web DdlEditor: completion states are asked 180 ms after the text settles.
        .task(id: [work.id, text, model.completionRecordKey]) {
            try? await Task.sleep(for: .milliseconds(180))
            guard !Task.isCancelled else { return }
            let source = text
            let calls = await model.pluginCalls(source: source, workID: work.id)
            guard !Task.isCancelled, text == source else { return }
            pluginCalls = calls; pluginCallsRevision &+= 1; pluginSource = source
            completionStates = model.completionRangeStates(source: source)
            completionSource = source
        }
    }
}
