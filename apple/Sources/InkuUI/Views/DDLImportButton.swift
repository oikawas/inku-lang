import InkuHost
import Observation
import SwiftUI

@MainActor
enum DDLImportErrorText {
    static func message(_ error: Error, display: DisplaySettings) -> String {
        guard let failure = error as? HostError else {
            return display.localizedFormat("DDLファイルを読み込めませんでした: %@", error.localizedDescription)
        }
        switch failure.code {
        case "ddl_import_too_large": return display.localized("DDLファイルは4MiB以下で読み込んでください。")
        case "ddl_import_invalid_utf8": return display.localized("UTF-8のテキストファイルを選択してください。")
        case "ddl_export_without_ddl": return display.localized("このDDL packageには指示書がありません。")
        case "ddl_export_requires_v2": return display.label("元の作品から v2 で書き出し直してください。", "Export the original work again in v2 format.")
        case "ddl_export_too_many_plugins": return display.localized("持ち込めるプラグイン定義は64件までです。")
        case "ddl_export_invalid", "ddl_export_invalid_plugin", "imported_macro_catalog_incomplete", "edition_unknown", "migration_refused": return display.localized("プラグイン定義を確認できませんでした。元の作品からもう一度書き出してください。")
        case "authoring_busy", "ddl_import_busy_or_unavailable": return display.localized("描画の準備が完了してから読み込んでください。")
        case "ddl_import_context_changed": return display.localized("読み込み中に制作内容が変わったため、取り込みを中止しました。もう一度ファイルを選択してください。")
        default: return display.localizedFormat("DDLファイルを読み込めませんでした: %@", failure.localizedDescription)
        }
    }
}
import UniformTypeIdentifiers

@MainActor
@Observable
final class DDLImportController {
    private(set) var isReading = false
    private(set) var isCancelling = false
    /// The file dialog is open (`isReading` holds too); the reading status waits for the file.
    private(set) var isChoosing = false
    private(set) var message = ""
    private(set) var importedDocument: DDLPackageImport?
    @ObservationIgnored private var operation: Task<Void, Never>?
    @ObservationIgnored private weak var openDialogs: InkuFileDialogs?
    @ObservationIgnored private var importedSource: String?
    @ObservationIgnored private var importedNames: [String] = []
    @ObservationIgnored private var appliedNames: Set<String> = []

    /// The file dialog, then the same path as a drop. `isReading` holds from the dialog's opening, as the modal panel did.
    func read(app model: AppModel, dialogs: InkuFileDialogs, enabled: Bool = true, onImported: (@MainActor () -> Void)? = nil) {
        guard enabled, !isReading, operation == nil, !model.isBusy else { return }
        clearMessage()
        openDialogs = dialogs
        isReading = true
        isChoosing = true
        Task { @MainActor in
            let url = await dialogs.choose(InkuFileRequest(types: [.json, .plainText, .text],
                                                           message: model.display.localized("DDLファイルを読み込む")))
            openDialogs = nil
            isChoosing = false
            isReading = false
            guard let url else { return }
            _ = read(url: url, app: model, enabled: enabled, onImported: onImported)
        }
    }

    /// Both Finder drops and the file panel enter this bounded, all-or-nothing path.
    @discardableResult
    func read(url: URL, app model: AppModel, enabled: Bool = true, onImported: (@MainActor () -> Void)? = nil) -> Bool {
        guard enabled, !isReading, operation == nil, !model.isBusy else { return false }
        guard url.isFileURL, !url.hasDirectoryPath else {
            rejectDrop(app: model)
            return false
        }
        let context = ImportContext(app: model)
        clearMessage()
        model.errorText = nil
        isReading = true
        isCancelling = false
        operation = Task { @MainActor in
            defer { self.isReading = false; self.isCancelling = false; self.operation = nil }
            do {
                // The existing reader owns the security-scoped access and checks cancellation
                // between bounded chunks, before adopting any source or definitions.
                // An iCloud file is downloaded first on iOS (nothing on macOS).
                let worker = Task.detached(priority: .userInitiated) { try InkuSecurityScope.download(url); return try DDLPackageImport.read(url: url) }
                let imported = try await withTaskCancellationHandler { try await worker.value } onCancel: { worker.cancel() }
                try Task.checkCancellation()
                guard context == ImportContext(app: model) else { throw HostError("ddl_import_context_changed") }
                if onImported == nil { try model.applyDDLImport(imported) }
                self.importedDocument = imported
                self.importedSource = imported.source
                self.importedNames = imported.names
                self.appliedNames = Set(model.importedMacroNames)
                self.message = imported.names.isEmpty ? "DDLを読み込みました。" : "この新しい作品に定義を持ち込みます: " + imported.names.joined(separator: ", ")
                if let count = imported.migratedEdits {
                    self.message += " " + model.display.webCopyFormat("ddlImportMigrated", "旧い歳時記から %@ 箇所を書き換えました。", count)
                }
                // Navigation guards include isReading; release it before the success callback.
                self.isReading = false
                onImported?()
            } catch is CancellationError { self.message = "読み込みを中止しました。" }
            catch {
                guard !Task.isCancelled else { self.message = "読み込みを中止しました。"; return }
                model.errorText = DDLImportErrorText.message(error, display: model.display)
            }
        }
        return true
    }

    func rejectDrop(app model: AppModel) {
        guard !isReading else { return }
        clearMessage()
        model.errorText = model.display.localized("DDLのテキストファイルを1つドロップしてください。フォルダや複数ファイルは取り込めません。")
    }

    func cancel() {
        openDialogs?.cancel()
        guard let operation else { return }
        isCancelling = true
        operation.cancel()
    }

    func clearMessage() {
        message = ""; importedSource = nil; importedNames = []; appliedNames = []
        importedDocument = nil
    }

    func visibleMessage(app model: AppModel, imported: DDLPackageImport?) -> String {
        guard let imported else { return "" }
        var parts: [String] = []
        if !imported.names.isEmpty {
            let names = imported.names.joined(separator: model.display.preferences.language == "ja" ? "、" : ", ")
            let count = imported.names.count
            parts.append(model.display.label("プラグイン定義 \(count) 件（\(names)）を読み込みました。この作品だけで使います。",
                "Loaded \(count) plugin definition\(count == 1 ? "" : "s") (\(names)), used for this work only."))
        }
        if let count = imported.migratedEdits {
            parts.append(model.display.webCopyFormat("ddlImportMigrated", "旧い歳時記から %@ 箇所を書き換えました。", count))
        }
        return parts.joined(separator: " ")
    }

    private struct ImportContext: Equatable {
        let workID: String?
        let previewID: String?
        let inputMode: String
        let source: String
        let description: String
        let language: String
        let revision: String
        let origin: String
        let names: [String]

        @MainActor init(app: AppModel) {
            workID = app.selectedWorkID; previewID = app.previewWork?.id
            inputMode = app.inputMode; source = app.ddlText; description = app.descriptionText
            language = app.language; revision = app.authoringRevision; origin = app.authoringOrigin
            names = app.importedMacroNames
        }
    }
}
