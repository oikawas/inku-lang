import SwiftUI
import InkuPersistence

func workPackFilename(work: SavedWork?, now: Date = Date(), timeZone: TimeZone = .current) -> String {
    let formatter = DateFormatter()
    formatter.locale = Locale(identifier: "en_US_POSIX")
    formatter.calendar = Calendar(identifier: .gregorian)
    formatter.timeZone = timeZone
    formatter.dateFormat = "yyyyMMdd-HHmm"
    let date = work.map { Date(timeIntervalSince1970: Double($0.at) / 1000) } ?? now
    let identity = work.map { String($0.id.prefix(12)) } ?? "works"
    return "inku-\(identity)-\(formatter.string(from: date)).inkupack"
}

/// Common saved-work formats. Native multi-work PNG remains in the supplemental export sheet.
@MainActor
struct SavedWorkExportMenu: View {
    @Bindable var model: AppModel
    let count: Int
    var title: String? = nil
    var symbolOnly = false
    var includesWorkPack = false
    var librarySelectionStyle = false
    let onAction: (String) -> Void

    var body: some View {
        Menu {
            if includesWorkPack { Button(model.display.label("作品パックに書き出す", "Export work pack")) { onAction("export-workpack") } }
            if count == 1 {
                Section("SVG") {
                    Menu(model.display.webCopy("svgExportHelpTitle", "SVGの用途と特徴")) {
                        ForEach(["Display", "Editable", "Compat", "Live"], id: \.self) { profile in
                            Text(copy("svgExport" + profile + "Name", profile) + ": "
                                 + copy("svgExport" + profile + "Use", "") + " — "
                                 + copy("svgExport" + profile + "Feature", ""))
                        }
                    }
                    ForEach(["Display", "Editable", "Compat", "Live"], id: \.self) { profile in
                        Button(copy("svgExport" + profile + "Name", profile) + "　" + copy("svgExport" + profile + "Sub", "")) {
                            onAction("export-svg:" + profile.lowercased())
                        }
                    }
                }
                Section("PNG") {
                    ForEach(model.display.preferences.savedPNGTemplates) { template in
                        Button(template.name + "　\(template.pixelHeight)px") { onAction("export-png:\(template.pixelHeight)") }
                            .help(model.display.pngTemplateDescription(template))
                    }
                }
                Button(copy("historyCardExport", "共有カード")) { onAction("export-format:shareCard") }
                Button(copy("savedWorkExportDdl", "DDL（プラグイン定義付き）")) { onAction("export-format:ddl") }
            }
            if count == 1 {
                Button(copy("savedWorkExportLayerAnimation", "行ごとのアニメーション")) { onAction("export-line-animation") }
            } else {
            Menu(copy("savedWorkExportTransitionAnimation", "作品の切り替えアニメーション")) {
                Button("APNG") { onAction("export-format:apng") }
                Button("GIF") { onAction("export-format:gif") }
            }
            }
            if count > 1 {
                Button(copy("savedWorkExportContactSheet", "コンタクトシート（閲覧用）")) { onAction("export-format:reviewSheet") }
                Button(copy("savedWorkExportAiContactSheet", "コンタクトシート（AI用・説明付き）")) { onAction("export-format:aiSheet") }
            }
        } label: {
            if symbolOnly { InkuMenuIcon.image(.btnExport) }
            else if librarySelectionStyle {
                Text(title ?? model.display.localized("書き出す")).modifier(LibraryGhostSurface())
            } else { Text(title ?? model.display.localized("書き出す")) }
        }
        .inkuBorderlessMenu(includingIOS: true).fixedSize()
        .accessibilityLabel(title ?? model.display.localized("書き出す"))
        .disabled(count == 0)
    }
    private func copy(_ key: String, _ fallback: String) -> String { model.display.webCopy(key, fallback) }
}
