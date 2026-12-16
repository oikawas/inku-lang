import InkuHost
import InkuPersistence
import SwiftUI

/// One description's works, laid out as Web `HistoryManager.svelte` does: in columns by form (the core form order, other forms,
/// then no record), in columns by drawing model (most works first), or in one newest-first run. Inherited records keep
/// their own marker.
@MainActor
struct DescriptionLibraryGroup: View {
    @Bindable var model: AppModel
    let group: LibraryGroup
    let members: [InkuPersistence.LibraryItem]
    let records: [String: CompositionRecordSnapshot]
    let naming: ModelNaming
    var order: DescriptionOrder = .composition
    let onOpen: (SavedWork) -> Void
    let onPreview: (SavedWork) -> Void
    var selecting = false
    var contextMenu: ((SavedWork) -> AnyView)? = nil
    private var language: String { model.display.preferences.language }

    /// What the column rules read: the shown record's form (own, else the ancestor's) and the drawing model.
    static func entries(members: [InkuPersistence.LibraryItem], records: [String: CompositionRecordSnapshot]) -> [DescriptionEntry] {
        members.map { item in
            let form = records[item.id].flatMap { ($0.own ?? $0.inherited)?["answer"]["form"].string }?
                .trimmingCharacters(in: .whitespacesAndNewlines)
            return DescriptionEntry(id: item.id, at: item.work.at, form: form?.isEmpty == false ? form : nil, model: item.work.stage2Model)
        }
    }

    /// The ids in the order the chosen layout shows them, for the iPhone's continuous viewing order.
    static func orderedIDs(members: [InkuPersistence.LibraryItem], records: [String: CompositionRecordSnapshot], order: DescriptionOrder) -> [String] {
        DescriptionColumns.orderedIDs(entries(members: members, records: records), order: order, knownForms: CompositionNames.formIDs)
    }

    var body: some View {
        let entries = Self.entries(members: members, records: records)
        let byID = Dictionary(members.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        VStack(alignment: .leading, spacing: 8) {
            Text(group.representative.work.effectiveSourceText).inkuFont(13, weight: .semibold).lineLimit(2)
            switch order {
            case .chronological:
                // Web `.description-timeline`: no columns, newest first, wrapping.
                WrappingHStack(spacing: 10) {
                    ForEach(DescriptionColumns.timeline(entries), id: \.self) { id in
                        if let item = byID[id] { memberCard(item) }
                    }
                }
            case .model:
                columns(DescriptionColumns.byModel(entries), byID: byID) { key in modelHead(key) }
            case .composition:
                columns(DescriptionColumns.byForm(entries, knownForms: CompositionNames.formIDs), byID: byID) { key in formHead(key) }
            }
        }.frame(maxWidth: .infinity, alignment: .leading)
    }

    /// Web `.description-column`: 160 wide, a head and the works under it.
    private func columns<Head: View>(_ columns: [DescriptionColumn], byID: [String: InkuPersistence.LibraryItem],
                                     @ViewBuilder head: @escaping (String?) -> Head) -> some View {
        ScrollView(.horizontal) {
            HStack(alignment: .top, spacing: 10) {
                ForEach(columns, id: \.key) { column in
                    VStack(alignment: .leading, spacing: 6) {
                        head(column.key)
                        ForEach(column.ids, id: \.self) { id in
                            if let item = byID[id] { memberCard(item) }
                        }
                    }.frame(width: 160, alignment: .topLeading)
                }
            }
        }
    }

    /// Web `description-column-head`: the form's figure (16) and name; "no record" is words only.
    private func formHead(_ form: String?) -> some View {
        HStack(spacing: 6) {
            if let form {
                CompositionFigure(id: form).frame(width: 16, height: 16)
                Text(CompositionNames.formName(form, language: language))
            } else {
                Text(model.display.webCopy("historyDescriptionNoRecord", "構図の記録なし"))
            }
        }.inkuFont(11, weight: .semibold).foregroundStyle(.secondary).lineLimit(1)
    }

    /// Web `description-model-head`: the model on one line and its provider under it; the tooltip is the full name.
    private func modelHead(_ reference: String?) -> some View {
        let parts = reference.map { DescriptionColumns.modelHeadParts(naming.shortModel($0)) }
        return VStack(alignment: .leading, spacing: 0) {
            Text(parts?.model ?? model.display.webCopy("historyDescriptionModelNoRecord", "モデルの記録なし"))
                .inkuFont(11, weight: .semibold).foregroundStyle(.secondary).lineLimit(1)
            if let provider = parts?.provider {
                Text(provider).inkuFont(10).foregroundStyle(.tertiary).lineLimit(1)
            }
        }
        .inkuTooltip(model.display.tooltipValue(reference.map(naming.displayName) ?? ""))
    }

    @ViewBuilder private func memberCard(_ item: InkuPersistence.LibraryItem) -> some View {
        if let contextMenu {
            itemButton(item).contextMenu { contextMenu(item.work) }
        } else {
            itemButton(item)
        }
    }

    private func itemButton(_ item: InkuPersistence.LibraryItem) -> some View {
                                    Button { onPreview(item.work) } label: {
                                        VStack(alignment: .leading, spacing: 4) {
                                            ArtworkThumbnail(work: item.work, thumbnails: model.thumbnails)
                                                .aspectRatio(item.work.renderCanvasAspectRatio ?? 1, contentMode: .fit)
                                                .frame(width: 110, height: 110)
                                                .overlay(alignment: .topTrailing) {
                                                    if selecting {
                                                        Image(systemName: model.library.selectedIDs.contains(item.id) ? "checkmark.circle.fill" : "circle")
                                                            .padding(5).background(.thinMaterial, in: Circle())
                                                    }
                                                }
                                            if let record = records[item.id], record.own == nil, record.inherited != nil {
                                                Text(childLabel(record.derivationKind)).inkuFont(10).foregroundStyle(.secondary)
                                            }
                                        }
                                    }.buttonStyle(.plain).onTapGesture(count: 2) { onOpen(item.work) }.id(item.id)
    }

    private func childLabel(_ kind: String?) -> String {
        let name: String
        switch kind {
        case "tool_change": name = model.display.label("てざわり", "Tool")
        case "ground_change": name = model.display.label("支持体", "Ground")
        case "catalog_change": name = model.display.label("色カタログ", "Catalog")
        case "color_arrangement_change": name = model.display.label("配色", "Colors")
        case "canvas_fit": name = model.display.label("紙にはめ込む", "Fit canvas")
        case "replay": name = model.display.label("再描画", "Replay")
        case "placement_change": name = model.display.label("置き直し", "Reposition")
        case "layout_change": name = model.display.label("配置", "Layout")
        default: name = kind ?? ""
        }
        return model.display.webCopyFormat("historyDescriptionChildOf", "%@の子", name)
    }
}
