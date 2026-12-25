import InkuHost
import InkuPersistence
import SwiftUI

/// The menu dialogs share the Web's target column and independent options area.
@MainActor
struct RefinementDialog<Controls: View, Options: View>: View {
    @Bindable var model: AppModel
    let title: String
    let work: SavedWork
    let closeDisabled: Bool
    let onClose: () -> Void
    var targetTitle = "推敲対象"
    var targetModelName: String? = nil
    var columnWidth: CGFloat = 280
    var targetUnit: ExactJSON? = nil
    /// Above everything and outside what slides: the model comparison's draw and stop buttons (Web `.compare-top`).
    var pinnedControls: AnyView? = nil
    var topControls: AnyView? = nil
    /// What draws the options and stops it. Outside the part of the column that slides (Web `.refine-paint-actions`).
    var bottomControls: AnyView? = nil
    var revealOptions = 0
    @ViewBuilder let controls: () -> Controls
    @ViewBuilder let options: () -> Options
    @State private var topControlsHeight: CGFloat = 0
    @Environment(\.inkuPhoneLayout) private var phone

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(model.display.localized(title)).inkuFont(16, weight: .semibold)
                Spacer()
                Button(action: onClose) { InkuIcon(name: .btnClose).frame(minWidth: 26, minHeight: 26).inkuPhoneTarget() }
                    .buttonStyle(.bordered).accessibilityLabel(model.display.localized("閉じる"))
                    .disabled(closeDisabled).keyboardShortcut(.cancelAction)
            }.padding(.horizontal, 16).inkuPhoneMinimumHeight(48)
            Divider()
            if let pinnedControls { pinnedControls.padding(.horizontal, 16).padding(.top, 12) }
            if !phone, topControls == nil {
                GeometryReader { geometry in
                    columns(targetHeight: columnWidth == 280 ? geometry.size.height * 0.4 : targetUnit == nil ? 150 : nil)
                }.padding(16)
            } else {
            ScrollViewReader { reader in
              GeometryReader { geometry in
                ScrollView {
                    VStack(spacing: 12) {
                        if let topControls {
                            topControls.background {
                                GeometryReader { size in
                                    Color.clear.onAppear { topControlsHeight = size.size.height }
                                        .onChange(of: size.size.height) { _, height in topControlsHeight = height }
                                }
                            }
                        }
                        if phone {
                            // iPhone (ios-app step 7c): the target and its controls above, the options below; the
                            // whole slides up and down as one. The options take their own height and do not slide
                            // by themselves (7c fixes: a swipe over the target moved nothing while the options
                            // slid inside a box of the screen's height).
                            VStack(alignment: .leading, spacing: 12) {
                                RefinementTargetCard(model: model, work: work, title: targetTitle, modelName: targetModelName, unit: targetUnit, wide: columnWidth == 388)
                                    .frame(maxWidth: 280, alignment: .leading)
                                controls()
                                if let bottomControls { bottomControls }
                                options().frame(maxWidth: .infinity).id("refinement-options")
                            }.frame(maxWidth: .infinity, alignment: .leading)
                        } else {
                            columns(targetHeight: nil)
                                .frame(height: max(360, geometry.size.height - 32 - (topControls == nil ? 0 : topControlsHeight + 12)))
                        }
                    }.padding(16)
                }
                .onChange(of: revealOptions) { _, _ in
                    guard phone else { return }
                    withAnimation { reader.scrollTo("refinement-options", anchor: .top) }
                }
              }
            }
            }
        }.background(InkuColor.panel)
        .inkuDialogFrame(minWidth: 700, idealWidth: 1200, minHeight: 520, idealHeight: 780)
    }

    private func columns(targetHeight: CGFloat?) -> some View {
        HStack(alignment: .top, spacing: 14) {
            RefinementColumnLayout {
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        RefinementTargetCard(model: model, work: work, title: targetTitle, modelName: targetModelName, unit: targetUnit,
                                             wide: columnWidth == 388, artworkHeight: targetHeight)
                        controls()
                    }.frame(maxWidth: .infinity, alignment: .leading)
                }
                if let bottomControls {
                    ScrollView { bottomControls.frame(maxWidth: .infinity, alignment: .leading) }.scrollBounceBehavior(.basedOnSize)
                }
            }.frame(width: columnWidth)
            options().frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

/// The target's column: the choices take what is left and slide; what draws keeps its whole height below them. Only in
/// a box too low for both (an iPad's keyboard) does the second slide too, leaving the first a strip.
struct RefinementColumnLayout: Layout {
    static let spacing: CGFloat = 12
    static let leastChoices: CGFloat = 96

    static func heights(choices: CGFloat, drawing: CGFloat?, available: CGFloat) -> (choices: CGFloat, drawing: CGFloat) {
        guard let drawing else { return (min(choices, available), 0) }
        let kept = min(drawing, max(0, available - spacing - min(choices, leastChoices)))
        return (min(choices, max(0, available - spacing - kept)), kept)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let ideal = subviews.map { $0.sizeThatFits(ProposedViewSize(width: proposal.width, height: nil)) }
        let height = ideal.map(\.height).reduce(0, +) + Self.spacing * CGFloat(max(0, subviews.count - 1))
        return CGSize(width: proposal.width ?? ideal.map(\.width).max() ?? 0, height: proposal.height ?? height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let ideal = subviews.map { $0.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil)).height }
        guard let choices = ideal.first else { return }
        let heights = Self.heights(choices: choices, drawing: ideal.count > 1 ? ideal[1] : nil, available: bounds.height)
        subviews[0].place(at: bounds.origin, proposal: ProposedViewSize(width: bounds.width, height: heights.choices))
        guard subviews.count > 1 else { return }
        subviews[1].place(at: CGPoint(x: bounds.minX, y: bounds.minY + heights.choices + Self.spacing),
                          proposal: ProposedViewSize(width: bounds.width, height: heights.drawing))
    }
}

extension View {
    /// Four options wear the paint, one the frame (Web `PaintButton outline`).
    @ViewBuilder func refinementDrawButton(outline: Bool) -> some View {
        if outline { buttonStyle(.bordered) } else { buttonStyle(.borderedProminent) }
    }
}

@MainActor
private struct RefinementTargetCard: View {
    @Bindable var model: AppModel
    let work: SavedWork
    let title: String
    let modelName: String?
    var unit: ExactJSON? = nil
    var wide = false
    /// A tall work leaves room for the choices below it.
    var artworkHeight: CGFloat? = nil
    @State private var composition: CompositionRecordSnapshot?
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(model.display.localized(title)).inkuFont(11).foregroundStyle(.secondary)
            if wide {
                HStack(alignment: .top, spacing: 12) {
                    artwork.frame(maxHeight: artworkHeight).frame(width: 150)
                    compositionDetails
                }
            } else {
                artwork.frame(maxWidth: .infinity, maxHeight: artworkHeight)
                compositionDetails
            }
            if let modelName, !modelName.isEmpty {
                Text(modelName).inkuFont(11).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
            }
            if !wide {
                Text(refinementSeedSummary(work, display: model.display)).inkuFont(11).foregroundStyle(.secondary)
                    .textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            }
        }.padding(8).overlay(Rectangle().stroke(InkuColor.border))
            .task(id: work.id) { composition = try? await model.compositionRecord(work: work) }
    }

    private var artwork: some View {
            ArtworkThumbnail(work: work, thumbnails: model.thumbnails)
                .aspectRatio(work.renderCanvasAspectRatio ?? 1, contentMode: .fit)
                .accessibilityLabel(model.display.localized(title))
                .overlay {
                    if let values = unit?["box"].array?.compactMap({ $0.number.flatMap(Double.init) }), values.count == 4 {
                        GeometryReader { size in
                            Rectangle().stroke(Color.accentColor, lineWidth: 2)
                                .frame(width: max(0, (values[2] - values[0]) * size.size.width), height: max(0, (values[3] - values[1]) * size.size.height))
                                .overlay(alignment: .topLeading) { Text(unit?["title"].string ?? "").inkuFont(10).background(InkuColor.panel) }
                                .offset(x: values[0] * size.size.width, y: values[1] * size.size.height)
                        }.allowsHitTesting(false)
                    }
                }
    }

    @ViewBuilder private var compositionDetails: some View {
            if let answer = (composition?.own ?? composition?.inherited)?["answer"], answer.object != nil {
              VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 4) {
                    Text(model.display.webCopy("compositionTargetNow", "今"))
                    if let form = answer["form"].string { chip(form, CompositionNames.formName(form, language: model.display.preferences.language), title: compositionChipTitle(.form, display: model.display, against: nil)) }
                    if let law = answer["main_law"].string { chip(law, CompositionNames.lawName(law, language: model.display.preferences.language), title: compositionChipTitle(.law, display: model.display, against: nil)) }
                }.inkuFont(11).foregroundStyle(.secondary)
                if let thesis = answer["thesis"].string { Text(thesis).inkuFont(11).fixedSize(horizontal: false, vertical: true) }
              }
            }
    }

    private func chip(_ id: String, _ text: String, title: String) -> some View {
        HStack(spacing: 3) { CompositionFigure(id: id).frame(width: 16, height: 16); Text(text).lineLimit(1) }
            .padding(.horizontal, 5).padding(.vertical, 2).overlay(Capsule().stroke(InkuColor.border2))
            .inkuTooltip(title)
    }
}

@MainActor func refinementSeedSummary(_ work: SavedWork, display: DisplaySettings) -> String {
    var summary = "r \(work.renderSeed ?? "-") / v \(work.compositionSeed ?? display.webCopy("seedBaseLabel", "base"))"
    if let seed = work.interpretationSeed, !seed.isEmpty { summary += " / i \(seed.prefix(8))" }
    return summary
}

/// The seeds that tell these options apart: one all of them share says nothing on their cards (Web `candidateSeedLine`).
func refinementSeedLine(_ work: SavedWork, among all: [SavedWork], base: String) -> String {
    func interpretation(_ work: SavedWork) -> String? { work.interpretationSeed.flatMap { $0.isEmpty ? nil : $0 } }
    func differs(_ read: (SavedWork) -> String?) -> Bool { all.contains { read($0) != read(all[0]) } }
    var parts: [String] = []
    if differs(\.renderSeed) { parts.append("r \(work.renderSeed ?? "-")") }
    if differs(\.compositionSeed) { parts.append("v \(work.compositionSeed ?? base)") }
    if differs(interpretation), let seed = interpretation(work) { parts.append("i \(seed.prefix(8))") }
    return parts.joined(separator: " / ")
}

struct RefinementOption: Identifiable {
    let id: String
    let work: SavedWork
    let label: String
    var details: [String] = []
    var selected = false
    var saved = false
    var observation: PreparedCandidate?
}

/// Preview and adoption are separate buttons. Enlarging never changes the chosen set.
@MainActor
struct RefinementOptionsGrid: View {
    @Bindable var model: AppModel
    let options: [RefinementOption]
    let previewID: String?
    let maxColumns: Int
    let busy: Bool
    let placeholder: String
    var errors: [String] = []
    var status: String = ""
    var compactPlaceholder = false
    /// The work being refined, set beside a pressed option.
    let targetWork: SavedWork
    var targetComposition: ExactJSON? = nil
    /// Only the refinements that read the description again name each option's composition; the others keep the work's
    /// own record, so every card would repeat it.
    var namesComposition = false
    /// iPhone: the target beside the pressed option too.
    var pairsOnPhone = false
    let onPreview: (String?) -> Void
    let onSelect: (String, Bool) -> Void
    let onDiscard: () -> Void
    let onSave: () -> Void
    @State private var observationID: String?
    @Environment(\.inkuPhoneLayout) private var phone
    @Environment(\.inkuTextScale) private var textScale

    private var shown: [RefinementOption] { options.filter { previewID == nil || $0.id == previewID } }
    private var pressedIndex: Int? { previewID.flatMap { id in options.firstIndex { $0.id == id } } }

    /// The option `by` places from the pressed one; nil at the ends.
    static func neighbor(of id: String?, by: Int, in ids: [String]) -> String? {
        guard let id, let index = ids.firstIndex(of: id), ids.indices.contains(index + by) else { return nil }
        return ids[index + by]
    }
    private func neighbor(_ by: Int) -> String? { Self.neighbor(of: previewID, by: by, in: options.map(\.id)) }
    private func step(_ by: Int) {
        if !busy, let id = neighbor(by) { onPreview(id) }
    }

    var body: some View {
        if phone { phoneBody } else { wideBody }
    }

    @ViewBuilder private var header: some View {
        if !status.isEmpty { Text(model.display.message(status)).inkuFont(12).foregroundStyle(.secondary) }
        if !options.isEmpty {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) { actions }.frame(maxWidth: .infinity, alignment: .trailing)
                VStack(alignment: .trailing, spacing: 8) { actions }.frame(maxWidth: .infinity, alignment: .trailing)
            }
        }
    }

    @ViewBuilder private var errorLines: some View {
        ForEach(Array(errors.enumerated()), id: \.offset) { _, error in
            Text(model.display.message(error)).inkuFont(12).foregroundStyle(.red).textSelection(.enabled)
        }
    }

    /// iPhone (ios-app 7c fixes): no box of its own and no sliding of its own. The dialog's one scroll view moves the
    /// target and the options together; two columns of square pictures, or the enlarged one at its paper's ratio.
    private var phoneBody: some View {
        VStack(alignment: .leading, spacing: 12) {
            header
            if shown.isEmpty {
                Text(model.display.localized(placeholder)).inkuFont(12).foregroundStyle(.secondary)
                    .multilineTextAlignment(.center).frame(maxWidth: .infinity, minHeight: 180)
                    .background(InkuColor.bg2)
                    .overlay(Rectangle().stroke(InkuColor.border, style: StrokeStyle(dash: [4])))
            } else if previewID != nil {
                ForEach(shown) { option in optionCell(option, height: nil) }
            } else {
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: min(2, shown.count)), spacing: 10) {
                    ForEach(shown) { option in optionCell(option, height: nil) }
                }
            }
            errorLines
        }.padding(2)
    }

    private var wideBody: some View {
        GeometryReader { geometry in
            VStack(alignment: .leading, spacing: 12) {
                header
                // Above the options, as Web's status: the empty placeholder fills the viewport, and a failure below it
                // was out of sight on iPad and Mac (Build 418, an old work's layout dialog).
                errorLines
                GeometryReader { viewport in
                  ScrollView {
                    VStack(alignment: .leading, spacing: 10) {
                        if shown.isEmpty {
                            Text(model.display.localized(placeholder)).inkuFont(12).foregroundStyle(.secondary)
                                .multilineTextAlignment(.center).frame(maxWidth: .infinity, minHeight: compactPlaceholder ? 180 : max(180, viewport.size.height - 4))
                                .background(InkuColor.bg2)
                                .overlay(Rectangle().stroke(InkuColor.border, style: StrokeStyle(dash: [4])))
                        } else if let index = pressedIndex {
                            comparison(options[index], number: index + 1, viewport: viewport.size)
                        } else {
                            let count = previewID == nil ? max(1, min(maxColumns, shown.count)) : 1
                            let rows = (shown.count + count - 1) / count
                            let height = max(150, (viewport.size.height - 4 - CGFloat(rows - 1) * 10) / CGFloat(rows))
                            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: count), spacing: 10) {
                                ForEach(shown) { option in optionCell(option, height: height) }
                            }
                        }
                    }.padding(2)
                  }.id(previewID == nil ? "grid:" + (options.first?.id ?? "empty") : "preview")
                }
            }
        }
    }

    /// Web `.compare-grid`: the target and the pressed option side by side, the same size, each with its record.
    private func comparison(_ option: RefinementOption, number: Int, viewport: CGSize) -> some View {
        // Where a side cannot hold its head on one line, both heads take two, so the pictures still start together.
        let width = max(1, (viewport.width - 18) / 2 - 20)
        let narrow = width < 270 * textScale
        let headHeight: CGFloat = (narrow ? 72 : 34) * max(1, textScale)
        let aspect = CGFloat(targetWork.renderCanvasAspectRatio ?? 1)
        // Low enough that the names and the thesis below stay in view.
        let artHeight = min(width / aspect, max(180, viewport.height - headHeight - 120))
        return HStack(alignment: .top, spacing: 14) {
            side {
                Text(model.display.webCopy("refineCompareTarget", "対象")).inkuFont(11).foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, minHeight: headHeight, alignment: .leading)
                art(targetWork, height: artHeight)
                if namesComposition { compositionFacts(targetComposition, compare: nil, showReason: true) }
            }
            side {
                Group {
                    if narrow {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 6) { stepButtons(number) }
                            pickButton(option)
                        }
                    } else {
                        HStack(spacing: 6) { stepButtons(number); Spacer(minLength: 0); pickButton(option) }
                    }
                }.frame(maxWidth: .infinity, minHeight: headHeight, alignment: .leading)
                Button { onPreview(nil) } label: { art(option.work, height: artHeight).contentShape(Rectangle()) }
                    .buttonStyle(.plain).disabled(busy)
                    .accessibilityLabel(model.display.webCopy("refinePreviewBack", "一覧へ戻る"))
                    .modifier(observationMenu(option))
                ForEach(Array(([option.label] + option.details).enumerated()), id: \.offset) { _, line in
                    Text(line).inkuFont(12).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                if namesComposition { compositionFacts(option.observation?.composition, compare: targetComposition, showReason: true) }
            }
        }
        #if os(macOS)
        .background(MacRefinementArrows(step: step))
        #else
        .modifier(IOSRefinementArrows(shown: option.id, step: step))
        #endif
    }

    private func side(@ViewBuilder _ content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 8, content: content)
            .padding(10).frame(maxWidth: .infinity, alignment: .topLeading)
            .overlay(Rectangle().stroke(InkuColor.border))
    }

    private func art(_ work: SavedWork, height: CGFloat) -> some View {
        ArtworkCanvas(svg: work.svg, renderer: model.displayRenderer, style: .viewer, showsZoomControls: false,
                      aspectRatio: work.renderCanvasAspectRatio)
            .allowsHitTesting(false).accessibilityHidden(true)
            .frame(maxWidth: .infinity).frame(height: height).background(InkuColor.bg2)
    }

    @ViewBuilder private func stepButtons(_ number: Int) -> some View {
        Text(model.display.webCopyFormat("refineCompareOption", "候補 %@", String(number))).inkuFont(11).foregroundStyle(.secondary)
            .lineLimit(1).fixedSize()
        stepButton(-1, icon: .navArrowLeft, label: model.display.webCopy("refinePreviousOption", "前の候補"))
        stepButton(1, icon: .navArrowRight, label: model.display.webCopy("refineNextOption", "次の候補"))
    }

    private func stepButton(_ by: Int, icon: InkuIconName, label: String) -> some View {
        Button { step(by) } label: { InkuIcon(name: icon).frame(minWidth: 18, minHeight: 20) }
            .buttonStyle(.bordered).disabled(busy || neighbor(by) == nil).accessibilityLabel(label)
    }

    @ViewBuilder private func pickButton(_ option: RefinementOption) -> some View {
        let picked = option.selected && !option.saved
        let button = Button { onSelect(option.id, !option.selected) } label: {
            Text(option.saved ? model.display.webCopy("refineOptionSaved", "保存済み")
                 : picked ? model.display.webCopy("refineOptionPicked", "選択中") : model.display.webCopy("refinePickOption", "この候補を選ぶ"))
                .inkuFont(12).lineLimit(1).fixedSize().frame(minHeight: 20)
        }.disabled(busy || option.saved).accessibilityAddTraits(option.selected ? [.isSelected] : [])
        if picked { button.buttonStyle(.borderedProminent) } else { button.buttonStyle(.bordered) }
    }

    @ViewBuilder private var actions: some View {
        if previewID != nil {
            Button(model.display.localized("一覧へ戻る")) { onPreview(nil) }.disabled(busy)
        }
        Button(model.display.localized("すべて破棄して閉じる"), action: onDiscard).disabled(busy)
            .inkuTooltip(model.display.tooltip("未保存の候補をすべて捨てて閉じます。保存済みの候補は履歴に残ります。", serverKey: "tooltipRefineDiscardAndClose"))
        Button(model.display.localized("選んだ候補を保存して閉じる"), action: onSave)
            .disabled(busy || !options.contains { $0.selected && !$0.saved })
            .buttonStyle(.borderedProminent)
            .inkuTooltip(model.display.tooltip("チェックした候補を履歴に保存して閉じます。選ばなかった候補は破棄します。保存した候補には、スターと選んだ理由を残せます。", serverKey: "tooltipVariationGridSaveSelected"))
    }

    /// A card with its observation menu. `height` nil: the picture sets the height (iPhone).
    private func optionCell(_ option: RefinementOption, height: CGFloat?) -> some View {
        optionCard(option, height: height).modifier(observationMenu(option))
    }

    private func observationMenu(_ option: RefinementOption) -> RefinementObservationMenu {
        RefinementObservationMenu(model: model, option: option, shownID: $observationID)
    }

    private func optionCard(_ option: RefinementOption, height: CGFloat?) -> some View {
        Button { onPreview(previewID == option.id ? nil : option.id) } label: {
            VStack(alignment: .leading, spacing: 0) {
                if previewID == option.id {
                    let canvas = ArtworkCanvas(svg: option.work.svg, renderer: model.displayRenderer, style: .workspace, showsZoomControls: false,
                        aspectRatio: option.work.renderCanvasAspectRatio)
                        .allowsHitTesting(false).accessibilityHidden(true)
                    if pairsOnPhone {
                        HStack(alignment: .top, spacing: 8) {
                            VStack(alignment: .leading) {
                                ArtworkCanvas(svg: targetWork.svg, renderer: model.displayRenderer, style: .workspace, showsZoomControls: false,
                                              aspectRatio: targetWork.renderCanvasAspectRatio).aspectRatio(1, contentMode: .fit).allowsHitTesting(false)
                                compositionFacts(targetComposition, compare: nil, showReason: true)
                            }
                            VStack(alignment: .leading) {
                                canvas.aspectRatio(1, contentMode: .fit)
                                compositionFacts(option.observation?.composition, compare: targetComposition, showReason: true)
                            }
                        }
                    } else if height == nil {
                        canvas.aspectRatio(CGFloat(option.work.renderCanvasAspectRatio ?? 1), contentMode: .fit)
                    } else {
                        canvas.frame(minHeight: 0, maxHeight: .infinity)
                    }
                } else if height == nil {
                    ArtworkThumbnail(work: option.work, thumbnails: model.thumbnails).aspectRatio(1, contentMode: .fit)
                } else {
                    ArtworkThumbnail(work: option.work, thumbnails: model.thumbnails)
                        .frame(minHeight: 0, maxHeight: .infinity)
                }
                VStack(alignment: .leading, spacing: 1) {
                    Text(option.label).inkuFont(10).lineLimit(1)
                    ForEach(Array(option.details.enumerated()), id: \.offset) { _, line in
                        Text(line).inkuFont(10).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    }
                    if phone || namesComposition, previewID != option.id, let composition = option.observation?.composition {
                        compositionFacts(composition, compare: targetComposition, showReason: false)
                    }
                    let seeds = phone ? refinementSeedSummary(option.work, display: model.display)
                        : refinementSeedLine(option.work, among: options.map(\.work), base: model.display.webCopy("seedBaseLabel", "base"))
                    if !seeds.isEmpty { Text(seeds).inkuFont(10).foregroundStyle(.secondary).lineLimit(1) }
                }.padding(.horizontal, 8).padding(.vertical, 6)
            }.frame(maxWidth: .infinity, alignment: .leading).frame(height: height).contentShape(Rectangle())
        }.buttonStyle(.plain).disabled(busy)
            .accessibilityLabel(model.display.localized(previewID == option.id ? "拡大を戻す" : "候補を拡大") + ": " + option.label)
            .background(InkuColor.bg2)
            .overlay(Rectangle().stroke(option.selected ? Color.accentColor : InkuColor.border2, lineWidth: option.selected ? 2 : 1))
            .opacity(option.saved ? 0.62 : 1)
            .overlay(alignment: .topTrailing) { selectButton(option) }
    }

    @ViewBuilder private func compositionFacts(_ record: ExactJSON?, compare: ExactJSON?, showReason: Bool) -> some View {
        if let record {
            let answer = record["answer"]
            if record["state"].string == "fallback" {
                Text(model.display.webCopy("compositionFallback", "構図なし")).inkuFont(10).foregroundStyle(.secondary)
            } else {
                HStack(spacing: 4) {
                    if let form = answer["form"].string {
                        Text(CompositionNames.formName(form, language: model.display.preferences.language))
                            .foregroundStyle(compare != nil && compare?["answer"]["form"].string != form ? Color.accentColor : Color.secondary)
                            .inkuTooltip(compositionChipTitle(.form, display: model.display, against: compare))
                    }
                    if let law = answer["main_law"].string {
                        Text(CompositionNames.lawName(law, language: model.display.preferences.language))
                            .foregroundStyle(compare != nil && compare?["answer"]["main_law"].string != law ? Color.accentColor : Color.secondary)
                            .inkuTooltip(compositionChipTitle(.law, display: model.display, against: compare))
                    }
                }.inkuFont(10)
                if let thesis = answer["thesis"].string { Text(thesis).inkuFont(10).lineLimit(showReason ? nil : 2) }
                if showReason, let reason = answer["reason"].string { Text(reason).inkuFont(10).foregroundStyle(.secondary) }
            }
        }
    }

    private func selectButton(_ option: RefinementOption) -> some View {
        let symbol = option.saved ? "✔" : (option.selected ? "✓" : "+")
        let number = (options.firstIndex { $0.id == option.id } ?? 0) + 1
        let label = phone ? model.display.localized(option.saved ? "保存済み" : option.selected ? "選択を外す" : "この候補を保存")
            : option.saved ? model.display.webCopy("refineOptionSaved", "保存済み")
            : model.display.webCopyFormat("refinePickOptionNumber", "候補 %@ を選ぶ", String(number))
        return Button { onSelect(option.id, !option.selected) } label: {
            Text(symbol).inkuFont(15, weight: .semibold).frame(width: 30, height: 30).inkuPhoneTarget()
        }.buttonStyle(.bordered).buttonBorderShape(.circle)
            .tint(option.selected ? Color.accentColor : Color.secondary).padding(6)
            .disabled(busy || option.saved)
            .accessibilityLabel(label + ": " + option.label)
            .accessibilityValue(model.display.localized(option.selected ? "選択済み" : "未選択"))
            .inkuTooltip(option.saved ? model.display.tooltip("保存済み") : "")
    }
}

/// The measured record of an option's model, from the right-click menu.
@MainActor
private struct RefinementObservationMenu: ViewModifier {
    let model: AppModel
    let option: RefinementOption
    @Binding var shownID: String?

    func body(content: Content) -> some View {
        content
            .contextMenu {
                if option.observation != nil {
                    Button(model.display.localized("モデルの実測記録")) { shownID = option.id }
                }
            }
            .popover(isPresented: Binding(get: { shownID == option.id }, set: { if !$0 { shownID = nil } })) {
                if let observation = option.observation {
                    ProviderObservationView(model: model, metrics: observation.providerMetrics,
                        workID: option.saved ? option.work.id : nil, executionID: observation.executionID)
                        .padding(16).inkuFixedWidth(360).inkuPopoverContent()
                }
            }
    }
}

private enum CompositionChipTerm { case form, law }

/// CompositionChips.svelte:20-21: the term (画の型・主の法則), and against a target the target's value ("画の型（対象: 相手の型）").
@MainActor private func compositionChipTitle(_ term: CompositionChipTerm, display: DisplaySettings, against target: ExactJSON?) -> String {
    let language = display.preferences.language
    let name = term == .form ? display.webCopy("compositionFormTerm", "画の型") : display.webCopy("compositionMainLawTerm", "主の法則")
    guard let target else { return display.tooltipValue(name) }
    let value = term == .form ? target["answer"]["form"].string.map { CompositionNames.formName($0, language: language) }
        : target["answer"]["main_law"].string.map { CompositionNames.lawName($0, language: language) }
    guard let value else { return display.tooltipValue(name) }
    return display.tooltipValue(display.webCopyFormat("compositionChipVersusTarget", "%@（対象: %@）", name, value))
}
