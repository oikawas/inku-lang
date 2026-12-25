import SwiftUI

@MainActor
struct ColorCatalogView: View {
    @Bindable var model: AppModel
    @Environment(\.dismiss) private var dismiss
    @Environment(\.inkuWindowSize) private var windowSize
    @State private var draftCatalogID: String
    @State private var draftMode: String
    private var sheetSize: CGSize {
        let available = windowSize ?? CGSize(width: 1212, height: 868)
        return CGSize(width: min(1180, max(640, available.width - 32)), height: min(820, max(440, available.height - 48)))
    }

    init(model: AppModel) {
        self.model = model
        _draftCatalogID = State(initialValue: model.catalogID)
        _draftMode = State(initialValue: model.catalogMode == "auto" ? "auto" : "fixed")
    }

    @Environment(\.inkuPhoneLayout) private var phone

    private var selectedCatalog: ColorCatalogOption? { model.catalogs.first { $0.id == draftCatalogID } }
    private var canConfirm: Bool {
        !model.isBusy && selectedCatalog != nil && ["fixed", "auto"].contains(draftMode)
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(model.display.localized("色カタログ")).inkuFont(14, weight: .semibold)
                Spacer()
                Button { dismiss() } label: { InkuIcon(name: .btnClose).inkuPhoneTarget() }
                    .buttonStyle(.plain)
                    .accessibilityLabel(model.display.localized("閉じる"))
                    .inkuTooltip(model.display.tooltip("閉じる"))
            }
            .padding(.horizontal, 18).padding(.vertical, 14).background(.bar)
            Divider()
            GeometryReader { geometry in
                ScrollView {
                    LazyVStack(spacing: 8) {
                        automaticCard
                        ForEach(model.catalogs) { catalog in
                            catalogCard(catalog, width: geometry.size.width)
                        }
                    }
                    .padding(10)
                }
            }
            Divider()
            HStack { Spacer(); footerActions }
                .padding(.horizontal, 18).padding(.vertical, 12).background(.bar)
        }
        .background(.background)
        .inkuDialogFrame(width: sheetSize.width, height: sheetSize.height)
    }

    /// Web ColorCatalogModal.svelte `choose`: pressing the catalog already chosen settles on it.
    private func choose(mode: String, catalogID: String? = nil) {
        if draftMode == mode, catalogID == nil || catalogID == draftCatalogID { confirm(); return }
        if let catalogID { draftCatalogID = catalogID }
        draftMode = mode
    }

    private func confirm() {
        guard canConfirm else { return }
        model.catalogID = draftCatalogID
        model.catalogMode = draftMode
        dismiss()
    }

    private var footerActions: some View {
        HStack(spacing: 10) {
            Button(model.display.localized("キャンセル")) { dismiss() }.keyboardShortcut(.cancelAction)
            Button(model.display.localized("決定")) { confirm() }
            .buttonStyle(.borderedProminent)
            .keyboardShortcut(.defaultAction)
            .disabled(!canConfirm)
        }.fixedSize(horizontal: true, vertical: false)
    }

    private var automaticCard: some View {
        Button { choose(mode: "auto") } label: {
            VStack(alignment: .leading, spacing: 5) {
                HStack(spacing: 5) {
                    Text(model.display.webCopy("colorCatalogAuto", "記述から自動選択")).inkuFont(12, weight: .semibold)
                    if draftMode == "auto" { Image(systemName: "checkmark").foregroundStyle(.tint) }
                }
                Text(model.display.localized("描くたびに記述を読んで選ぶ")).inkuFont(10).foregroundStyle(.secondary)
            }
            .padding(10).frame(maxWidth: .infinity, alignment: .leading)
            .background(draftMode == "auto" ? Color.accentColor.opacity(0.10) : Color.secondary.opacity(0.03),
                        in: RoundedRectangle(cornerRadius: 6))
            .overlay(RoundedRectangle(cornerRadius: 6).stroke(draftMode == "auto" ? Color.accentColor : Color.secondary.opacity(0.25)))
            .contentShape(RoundedRectangle(cornerRadius: 6))
        }
        .buttonStyle(.plain).disabled(model.isBusy)
        .accessibilityAddTraits(draftMode == "auto" ? [.isSelected] : [])
    }

    private func catalogCard(_ catalog: ColorCatalogOption, width: CGFloat) -> some View {
        let selected = draftMode == "fixed" && draftCatalogID == catalog.id
        return Button { choose(mode: "fixed", catalogID: catalog.id) } label: {
            Group {
                if width >= 640 {
                    HStack(alignment: .top, spacing: 12) {
                        catalogHeading(catalog, selected: selected).frame(width: max(112, (width - 52) * 0.16), alignment: .leading)
                        catalogPalette(catalog, columns: width >= 980 ? 10 : 5)
                    }
                } else {
                    VStack(alignment: .leading, spacing: 7) {
                        catalogHeading(catalog, selected: selected)
                        catalogPalette(catalog, columns: phone ? 3 : 5)
                    }
                }
            }
            .padding(8)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background {
                RoundedRectangle(cornerRadius: 6, style: .continuous).fill(.background)
                if selected {
                    RoundedRectangle(cornerRadius: 6, style: .continuous).fill(Color.accentColor.opacity(0.10))
                }
            }
            .overlay {
                RoundedRectangle(cornerRadius: 6, style: .continuous)
                    .stroke(selected ? Color.accentColor : Color.secondary.opacity(0.25))
            }
            .contentShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
        }
        .buttonStyle(.plain)
        .disabled(model.isBusy)
        .accessibilityLabel(catalogAccessibilityLabel(catalog))
        .accessibilityAddTraits(selected ? [.isSelected] : [])
    }

    private func catalogAccessibilityLabel(_ catalog: ColorCatalogOption) -> String {
        let colors = catalog.palette.map { swatch in
            [swatch.name, model.display.preferences.language == "ja" ? swatch.japaneseName : nil, swatch.code].compactMap { $0 }.joined(separator: ", ")
        }
        return ([catalog.name, catalog.id, catalog.localizedDetail(language: model.display.preferences.language)] + colors)
            .joined(separator: ", ")
    }

    private func catalogHeading(_ catalog: ColorCatalogOption, selected: Bool) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack(alignment: .firstTextBaseline, spacing: 5) {
                Text(catalog.name).inkuFont(12, weight: .semibold)
                if selected { Image(systemName: "checkmark").foregroundStyle(.tint).accessibilityHidden(true) }
            }
            Text(catalog.id).inkuFont(9, design: .monospaced).foregroundStyle(.secondary)
            Text(catalog.localizedDetail(language: model.display.preferences.language))
                .inkuFont(10).foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func catalogPalette(_ catalog: ColorCatalogOption, columns: Int) -> some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(minimum: 0), spacing: 5, alignment: .top), count: columns), spacing: 8) {
            ForEach(Array(catalog.palette.enumerated()), id: \.offset) { _, swatch in
                VStack(spacing: 2) {
                    CatalogSwatchShape(swatch: swatch).frame(height: 38)
                    Text(swatch.code).inkuFont(8, design: .monospaced).foregroundStyle(.secondary).lineLimit(phone ? nil : 1)
                    Text(swatch.name).inkuFont(9).lineLimit(phone ? nil : 1)
                    if model.display.preferences.language == "ja", let japaneseName = swatch.japaneseName, !japaneseName.isEmpty {
                        Text(japaneseName).inkuFont(8).foregroundStyle(.secondary).lineLimit(phone ? nil : 1)
                    }
                }
                .accessibilityElement(children: .combine)
                .accessibilityLabel([swatch.name, model.display.preferences.language == "ja" ? swatch.japaneseName : nil, swatch.code].compactMap { $0 }.joined(separator: ", "))
            }
        }
    }
}

private extension ColorCatalogSwatch {
    var color: Color {
        let hex = code.dropFirst()
        guard code.first == "#", hex.count == 6, let rgb = UInt32(hex, radix: 16) else { return .clear }
        return Color(.sRGB, red: Double((rgb >> 16) & 255) / 255,
                     green: Double((rgb >> 8) & 255) / 255, blue: Double(rgb & 255) / 255, opacity: 1)
    }
}

/// A catalog's name over its colors in one bar, in the catalog's order.
struct ColorCatalogBar: View {
    let catalog: ColorCatalogOption

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(catalog.name).inkuFont(13).lineLimit(1)
            HStack(spacing: 0) {
                ForEach(Array(catalog.palette.enumerated()), id: \.offset) { _, swatch in swatch.color }
            }
            .frame(height: 14)
            .clipShape(RoundedRectangle(cornerRadius: 4))
            // A black or white color at an end keeps its edge on the page.
            .overlay(RoundedRectangle(cornerRadius: 4).stroke(.secondary.opacity(0.5)))
            .accessibilityHidden(true)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct CatalogSwatchShape: View {
    let swatch: ColorCatalogSwatch

    var body: some View {
        RoundedRectangle(cornerRadius: 4)
            .fill(swatch.color)
            .overlay(RoundedRectangle(cornerRadius: 4).stroke(.secondary.opacity(0.3)))
            .accessibilityHidden(true)
    }
}
