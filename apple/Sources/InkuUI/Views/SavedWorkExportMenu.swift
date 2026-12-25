import SwiftUI
import InkuPersistence

/// Web `savedWorkFilename`: the work's own id and the time it was made.
func savedWorkFilename(_ work: SavedWork, extension fileExtension: String, timeZone: TimeZone = .current) -> String {
    exportFilename(identity: String(work.id.prefix(12)), date: Date(timeIntervalSince1970: Double(work.at) / 1000),
                   extension: fileExtension, timeZone: timeZone)
}

func workPackFilename(work: SavedWork?, now: Date = Date(), timeZone: TimeZone = .current) -> String {
    work.map { savedWorkFilename($0, extension: "inkupack", timeZone: timeZone) }
        ?? exportFilename(identity: "works", date: now, extension: "inkupack", timeZone: timeZone)
}

private func exportFilename(identity: String, date: Date, extension fileExtension: String, timeZone: TimeZone) -> String {
    let formatter = DateFormatter()
    formatter.locale = Locale(identifier: "en_US_POSIX")
    formatter.calendar = Calendar(identifier: .gregorian)
    formatter.timeZone = timeZone
    formatter.dateFormat = "yyyyMMdd-HHmm"
    return "inku-\(identity)-\(formatter.string(from: date)).\(fileExtension)"
}

/// Common saved-work formats. Native multi-work PNG remains in the supplemental export sheet.
@MainActor
struct SavedWorkExportMenu: View {
    @Bindable var model: AppModel
    let count: Int
    var title: String? = nil
    var symbolOnly = false
    /// For several works; a single work's menu always has the work pack, under "more".
    var includesWorkPack = false
    let onAction: (String) -> Void
    @AppStorage(LastExport.key) private var lastExport = ""
    @Environment(WorkspaceUIState.self) private var ui: WorkspaceUIState?
    /// The menu closes at a press, so where it has a title the title says that a sound is being made.
    private var preparingSound: Bool { count == 1 && ui?.onpuWavExport.preparing == true }
    private var soundPreparing: String { copy("onpuPreparing", "音譜を用意しています…") }

    var body: some View {
        Menu {
            if count == 1 { singleWork } else { severalWorks }
        } label: {
            if symbolOnly { InkuMenuIcon.image(.btnExport) }
            else if title == nil {
                // An entry among the canvas's other actions, which all carry an icon.
                Label { Text(preparingSound ? soundPreparing : model.display.localized("書き出す")) } icon: { InkuMenuIcon.image(.btnExport) }
            } else { Text(preparingSound ? soundPreparing : title ?? model.display.localized("書き出す")) }
        }
        .inkuBorderlessMenu(includingIOS: true).fixedSize()
        .accessibilityLabel(title ?? model.display.localized("書き出す"))
        .accessibilityValue(preparingSound ? soundPreparing : "")
        .disabled(count == 0)
    }

    /// Web SavedWorkExportMenu.svelte: the last form first, then five forms; the ones with few choices open in place.
    @ViewBuilder private var singleWork: some View {
        let templates = model.display.preferences.savedPNGTemplates
        if let last = LastExport(json: lastExport), let action = last.action(templates: templates) {
            Button(model.display.webCopyFormat("savedWorkExportSameAsLast", "前回と同じ：%@",
                                               last.name(templates: templates, display: model.display))) { onAction(action) }
                .disabled(last == .wav && preparingSound)
            Divider()
        }
        Menu("PNG") {
            ForEach(templates) { template in
                Button(template.name + "　\(template.pixelHeight)px") { onAction(LastExport.pngAction(template)) }
                    .help(model.display.pngTemplateDescription(template))
            }
        }
        Menu("SVG") {
            Menu(copy("svgExportHelpTitle", "SVGの用途と特徴")) {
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
        Button(copy("historyCardExport", "共有カード")) { onAction("export-format:shareCard") }
        Button(copy("savedWorkExportLayerAnimation", "行ごとのアニメーション")) { onAction("export-line-animation") }
        Menu(copy("savedWorkExportMore", "そのほか")) {
            Button(copy("savedWorkExportDdl", "DDL（プラグイン定義付き）")) { onAction("export-format:ddl") }
            Button(preparingSound ? soundPreparing : copy("onpuExportWav", "音譜（ループする WAV）")) { onAction("export-wav") }
                .disabled(preparingSound)
            Button(copy("savedWorkExportWorkPack", "作品パックに書き出す")) { onAction("export-workpack") }
        }
    }

    @ViewBuilder private var severalWorks: some View {
        if includesWorkPack { Button(model.display.label("作品パックに書き出す", "Export work pack")) { onAction("export-workpack") } }
        Menu(copy("savedWorkExportTransitionAnimation", "作品の切り替えアニメーション")) {
            Button("APNG") { onAction("export-format:apng") }
            Button("GIF") { onAction("export-format:gif") }
        }
        if count > 1 {
            Button(copy("savedWorkExportContactSheet", "コンタクトシート（閲覧用）")) { onAction("export-format:reviewSheet") }
            Button(copy("savedWorkExportAiContactSheet", "コンタクトシート（AI用・説明付き）")) { onAction("export-format:aiSheet") }
        }
    }

    private func copy(_ key: String, _ fallback: String) -> String { model.display.webCopy(key, fallback) }
}
