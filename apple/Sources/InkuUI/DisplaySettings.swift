import Foundation
import InkuExport
import InkuHost
import Observation
import SwiftUI

extension EnvironmentValues {
    @Entry var inkuDrawingMotion = true
}

extension ExportOptions {
    public mutating func setSingleWorkPNGTransparent(_ transparent: Bool) { pngAlphaWhite = !transparent }
}

public struct DisplayPreferences: Codable, Sendable, Equatable {
    public var language = "ja"
    /// Web `theme` starts dark; a saved choice is kept.
    public var theme = "dark"
    public var textSizeStep = 1
    public var uiMode = "simple"
    public var settingsDetail: String?
    public var customFeatures: Set<String> = ["history"]
    public var captionVisible = true
    public var captionVertical = false
    public var captionPosition = "left"
    public var historyFields: Set<String> = ["generation", "model"]
    public var keepGenerationInfo = true
    /// Web `generation_info_token_detail` (account `model_settings`): the generation information's tokens show
    /// the total only, or a row for each stage too. Total only by default; here a local preference like
    /// `keepGenerationInfo` (2026-12-07, I-761).
    public var generationInfoTokenDetail = false
    /// Web `auto_title` (account `model_settings`): a new work drawn from a description is given a title written from it
    /// first, with one more LLM request. Off by default; here it is a local preference like `keepGenerationInfo`.
    public var autoTitle = false
    public var sketchExpanded: Bool?
    public var compositionExpanded: Bool?
    public var showTooltips = true
    public var mascot = "incu"
    public var showDrawingMotion = true
    public var batchRetries = 0
    /// Local equivalent of Server client_limit; validated before a refinement starts.
    public var refinementFanoutLimit = 4
    public var clipboardHeight = 1080
    public var clipboardFormat: String?
    public var visionModelReference: String?
    public var auxiliaryVisionModelReference: String?
    /// Carries the old image choice until the author saves draw defaults.
    public var legacyImageVisionModelReference: String?
    public var drawDefaults: [String: DrawOptions]?
    public var imageIncludeFileName: Bool?
    public var imageIncludeExif: Bool?
    public var colophonModelReference: String?
    public var automaticBackup = false
    public var cleanupAfterBackup = true
    public var cleanupGraceDays = 7
    public var cleanupLastAt: Date?
    public var cleanupLastBackup: String?
    public var cleanupLastDeleted: Int?
    public var cleanupLastKept: Int?
    public var cleanupLastLogsDeleted: Int?
    public var cleanupLastSkipped: Bool?
    public var cleanupLastError: String?
    public var backupIntervalHours = 24
    public var backupGenerations = 7
    public var backupSchedule = BackupSchedule()
    public var backupScheduleMode = "calendar"
    public var backupPreferencesVersion = 1
    public var exportHeight = 2160
    public var exportProfile = "display"
    public var exportConfiguration: ExportConfiguration?
    public var exportTemplates: [ExportTemplate]?
    /// Web's single-work PNG switch: true keeps transparency; false paints white.
    public var singleWorkPNGTransparent = false
    public var pngPreferencesVersion = 1
    /// The example descriptions of the languages the author changed (`ExampleTexts`).
    public var exampleDescriptions: [String: [String]]?
    public var animationExportConfiguration: ExportConfiguration?
    public var saveResultLog = false
    /// Older preference files omit this field. Capture always starts disabled.
    public var captureProviderIO: Bool?
    /// Next-work conditions (Web `color_catalog_id` with its `auto` sentinel, `plugin_storage[canvas-aspect].selected`,
    /// `inku-wild`). A catalog or paper that no longer exists falls back to the default when read.
    public var nextCatalogID: String?
    public var nextCatalogMode: String?
    /// Screen choices (Web `settings_tab`, `inku-history-display-mode`), restored on the next launch.
    public var settingsTab: String?
    public var workspaceTab: String?
    public var inputTab: String?
    public var libraryLayout: String?
    public var libraryGrouped: Bool?
    public var libraryGrouping: String?
    /// Web `inku-history-description-order`: how a description's works are laid out inside "by description".
    public var libraryDescriptionOrder: String?
    public var resolvedLibraryGrouping: String {
        if let libraryGrouping, ["timeline", "lineage", "description"].contains(libraryGrouping) { return libraryGrouping }
        return libraryGrouped == true ? "lineage" : "timeline"
    }
    /// Dialog choices (Web `model_inspection_selected_models`, `inku-ai-refine-settings`).
    public var comparisonModels: [String]?
    /// Web `inku-result-log-open`: the result log under the input starts closed.
    public var resultLogOpen: Bool?
    /// Web `inku-work-header-collapsed`: the Work tab's title and thesis lines, folded together by one button.
    /// Open by default; one choice for every work, kept on this device.
    public var workHeaderCollapsed: Bool?
    /// Web `inku-history-strip-collapsed`: the history strip folded to its head (macOS and iPad). Open by default.
    public var historyStripCollapsed: Bool?
    public init() {}

    /// Web `normalizeHistoryStripFields`: the declared order, whichever order the boxes were ticked, at most three.
    public var historyStripFields: [String] {
        let mapping = ["engine": "engine_version", "size": "bytes"]
        let reverse = ["engine_version": "engine", "bytes": "size"]
        let values = historyFields.map { ExactJSON.string(mapping[$0] ?? $0) }
        guard let answer = try? PipelineDefaults.call(.object(["action": .string("normalize_history_strip_fields"), "value": .array(values)])),
              let fields = answer["fields"].array else { preconditionFailure("Core history fields unavailable") }
        return fields.compactMap(\.string).map { reverse[$0] ?? $0 }
    }

    public var textScale: Double { [0.9, 1, 1.1, 1.2, 1.3][min(4, max(0, textSizeStep))] }

    func forPersistence() -> Self {
        var snapshot = self
        if snapshot.auxiliaryVisionModelReference == nil {
            snapshot.auxiliaryVisionModelReference = snapshot.visionModelReference
        }
        if snapshot.drawDefaults == nil, snapshot.legacyImageVisionModelReference == nil {
            snapshot.legacyImageVisionModelReference = snapshot.visionModelReference
        }
        if snapshot.drawDefaults != nil {
            snapshot.nextCatalogID = nil; snapshot.nextCatalogMode = nil; snapshot.legacyImageVisionModelReference = nil
        }
        snapshot.visionModelReference = nil
        return snapshot
    }

    /// Inspect the raw keys before tolerant decoding supplies new defaults.
    public static func decodeInterfaceFile(_ data: Data) throws -> Self {
        guard let raw = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw CocoaError(.coderReadCorrupt)
        }
        var value = try TolerantPreferences.decode(Self.self, from: data, defaults: Self())
        if raw.keys.contains("exportTemplates") {
            value.exportTemplates = ExportTemplate.normalizedRaw(try ExactJSON(data: data)["exportTemplates"])
        }
        if raw.keys.contains("exampleDescriptions") {
            value.exampleDescriptions = ExampleTexts.kept(raw: try ExactJSON(data: data)["exampleDescriptions"])
        }
        if value.auxiliaryVisionModelReference == nil {
            value.auxiliaryVisionModelReference = value.visionModelReference
        }
        if value.drawDefaults == nil, value.legacyImageVisionModelReference == nil {
            value.legacyImageVisionModelReference = value.visionModelReference
        }
        if (raw["pngPreferencesVersion"] as? Int ?? 0) < 1 {
            let configuration = raw["exportConfiguration"] as? [String: Any]
            let options = configuration?["options"] as? [String: Any]
            // A missing field in an existing file used the old transparent default.
            value.singleWorkPNGTransparent = !(options?["pngAlphaWhite"] as? Bool ?? false)
            value.pngPreferencesVersion = 1
        }
        if (raw["backupPreferencesVersion"] as? Int ?? 0) < 1 {
            // An existing file without the new schedule keeps its exact old hourly cycle.
            value.backupScheduleMode = raw["backupSchedule"] == nil ? "legacyHours" : "calendar"
            value.backupPreferencesVersion = 1
        }
        return value
    }

    public var savedPNGTemplates: [ExportTemplate] { ExportTemplate.normalized(exportTemplates) }

    public func clipboardExportOptions(height: Int) -> ExportOptions {
        var options = exportDefaults.options
        options.format = clipboardFormat == "card" ? .shareCard : .png
        options.pixelHeight = height
        if options.format == .png {
            options.pngAlphaWhite = true
            options.exportKindOverride = "clipboard"
        }
        return options
    }
}

/// Local interface preferences are independent of the immutable work records.
@MainActor @Observable
public final class DisplaySettings {
    public var preferences = DisplayPreferences() { didSet { persist() } }
    public private(set) var saveError: String?
    /// Grows with every save that failed, also when the reason is the same as the last one's.
    private(set) var saveFailures = 0
    private(set) var drawDefaultsSaveFailed = false
    /// What the file holds.
    @ObservationIgnored private var savedPreferences = DisplayPreferences()
    @ObservationIgnored private var savedRevision = 0
    @ObservationIgnored private var failedRevision: Int?
    @ObservationIgnored private var returning = false
    @ObservationIgnored private var drawDefaultsPending = false
    /// The save that carries examples not written yet.
    @ObservationIgnored private var examplesRevision: Int?
    @ObservationIgnored private var lastSave: Task<Void, Never>?
    /// Why the last save failed, without the words around it.
    @ObservationIgnored private var lastFailure: String?
    @ObservationIgnored private var fileURL: URL?
    @ObservationIgnored private var previewingTextSize = false
    @ObservationIgnored private var rememberedSettingsTab: String?
    @ObservationIgnored private var rememberedInputTab: String?
    @ObservationIgnored private var rememberedWorkspaceTab: String?
    @ObservationIgnored private var rememberedLibraryLayout: String?
    @ObservationIgnored private var rememberedLibraryGrouped: Bool?
    @ObservationIgnored private let fileWriter = DisplayPreferencesFileWriter()
    @ObservationIgnored private var saveRevision = 0
    public init() {}

    public func connect(directory: URL?) {
        guard let directory else { return }
        let url = directory.appendingPathComponent("interface.json")
        do {
            if FileManager.default.fileExists(atPath: url.path) {
                preferences = try DisplayPreferences.decodeInterfaceFile(Data(contentsOf: url))
            }
            saveError = nil
        } catch {
            TolerantPreferences.setAside(url)
            saveError = "表示設定を読み込めませんでした: \(error.localizedDescription)"
        }
        fileURL = url
        savedPreferences = preferences
        savedRevision = saveRevision
        failedRevision = nil
        rememberedSettingsTab = nil
        rememberedInputTab = nil
        rememberedWorkspaceTab = nil
        rememberedLibraryLayout = nil
        rememberedLibraryGrouped = nil
    }

    public var colorScheme: ColorScheme? {
        switch preferences.theme { case "dark": .dark; case "light": .light; default: nil }
    }
    public func visible(_ feature: String) -> Bool {
        if preferences.uiMode == "full" { return true }
        guard preferences.uiMode == "custom" else { return feature == "history" }
        let aliases = ["detail_status": "diagnostics", "input_modes": "automation", "auxiliary": "saijiki"]
        let canonical = aliases.first(where: { $0.value == feature })?.key ?? feature
        return preferences.customFeatures.contains(canonical)
            || aliases[canonical].map { preferences.customFeatures.contains($0) } == true
    }
    public func label(_ japanese: String, _ english: String) -> String {
        preferences.language == "en" ? english : japanese
    }
    /// The selected Settings page does not change the visible workspace. Keep it outside the observable preferences
    /// so choosing a page does not rebuild every history tile and the canvas.
    public var settingsTab: String? { rememberedSettingsTab ?? preferences.settingsTab }
    public func rememberSettingsTab(_ tab: String) {
        guard settingsTab != tab else { return }
        rememberedSettingsTab = tab
        persist()
    }
    /// Input tab selection is owned by AutomationModel. Persist it without invalidating unrelated display consumers.
    public var inputTab: String? { rememberedInputTab ?? preferences.inputTab }
    public func rememberInputTab(_ tab: String) {
        guard inputTab != tab else { return }
        rememberedInputTab = tab
        persist()
    }
    public var workspaceTab: String? { rememberedWorkspaceTab ?? preferences.workspaceTab }
    public var libraryLayout: String? { rememberedLibraryLayout ?? preferences.libraryLayout }
    public var libraryGrouped: Bool? { rememberedLibraryGrouped ?? preferences.libraryGrouped }
    public var libraryGrouping: String {
        if preferences.libraryGrouping != nil { return preferences.resolvedLibraryGrouping }
        return libraryGrouped == true ? "lineage" : "timeline"
    }
    public var libraryDescriptionOrder: DescriptionOrder { DescriptionOrder.of(preferences.libraryDescriptionOrder) }
    public func rememberLibraryDescriptionOrder(_ order: DescriptionOrder) {
        guard libraryDescriptionOrder != order else { return }
        preferences.libraryDescriptionOrder = order.rawValue
        persist()
    }
    public func rememberLibraryGrouping(_ grouping: String) {
        guard libraryGrouping != grouping else { return }
        preferences.libraryGrouping = grouping
        persist()
    }
    public func rememberWorkspaceTab(_ tab: String) {
        guard workspaceTab != tab else { return }
        rememberedWorkspaceTab = tab; persist()
    }
    public func rememberLibraryLayout(_ layout: String) {
        guard libraryLayout != layout else { return }
        rememberedLibraryLayout = layout; persist()
    }
    public func previewTextSize(_ step: Int) {
        previewingTextSize = true
        preferences.textSizeStep = min(4, max(0, step))
        previewingTextSize = false
    }
    public func saveTextSize() { persist() }
    public func resetTextSize() { preferences.textSizeStep = 1 }
    public func retrySave() { persist() }
    /// After a save that failed: the preferences go back to what the file holds, and nothing is written, so this
    /// cannot fail in turn. The drawing defaults stay as chosen; their page says so itself and saves them again.
    /// Returns whether anything went back.
    func returnToSavedPreferences() -> Bool {
        guard failedRevision == saveRevision else { return false }
        var saved = savedPreferences
        if drawDefaultsPending { saved.drawDefaults = preferences.drawDefaults }
        guard saved != preferences else { return false }
        returning = true
        preferences = saved
        returning = false
        saveError = nil
        return true
    }
    func saveDrawDefaults(_ defaults: [String: DrawOptions]) {
        drawDefaultsPending = true
        preferences.drawDefaults = defaults
        if fileURL == nil { drawDefaultsSaveFailed = true }
    }

    /// Waits until the examples are in the file. Returns why they are not, and then they are as before; the examples'
    /// own page says so, and no other notice does.
    func saveExampleDescriptions(_ kept: [String: [String]]) async -> String? {
        guard fileURL != nil else { return label("設定の保存先がありません。", "There is no place to save the settings.") }
        examplesRevision = saveRevision + 1
        let revision = saveRevision + 1
        preferences.exampleDescriptions = kept.isEmpty ? nil : kept
        // A save that starts meanwhile carries the examples too, and may be the one that is written.
        while savedRevision < revision, let save = lastSave {
            await save.value
            if save == lastSave { break }
        }
        return savedRevision >= revision ? nil : lastFailure ?? ""
    }

    /// The examples not written go back. True when nothing else is left to save.
    private func returnExamples() -> Bool {
        guard let revision = examplesRevision, savedRevision < revision else { return false }
        examplesRevision = nil
        returning = true
        preferences.exampleDescriptions = savedPreferences.exampleDescriptions
        returning = false
        return !drawDefaultsPending && preferences == savedPreferences
    }

    private func finishSave(error: String?) {
        if error != nil, returnExamples() { return }
        saveError = error
        failedRevision = error == nil ? nil : saveRevision
        if error != nil { saveFailures += 1 }
        if drawDefaultsPending {
            drawDefaultsSaveFailed = error != nil
            drawDefaultsPending = error != nil
        }
    }

    private func persist() {
        guard !previewingTextSize, !returning, let fileURL else { return }
        do {
            var snapshot = preferences.forPersistence()
            if let rememberedSettingsTab { snapshot.settingsTab = rememberedSettingsTab }
            if let rememberedInputTab { snapshot.inputTab = rememberedInputTab }
            if let rememberedWorkspaceTab { snapshot.workspaceTab = rememberedWorkspaceTab }
            if let rememberedLibraryLayout { snapshot.libraryLayout = rememberedLibraryLayout }
            if let rememberedLibraryGrouped { snapshot.libraryGrouped = rememberedLibraryGrouped }
            let data = try JSONEncoder().encode(snapshot)
            saveRevision += 1
            let revision = saveRevision, written = preferences
            lastSave = Task {
                let result = await fileWriter.write(data, to: fileURL, revision: revision)
                if case .failed(let reason) = result { lastFailure = reason }
                if result == .written, revision > savedRevision { savedPreferences = written; savedRevision = revision }
                if saveRevision == revision { finishSave(error: result.error) }
            }
        } catch {
            lastFailure = error.localizedDescription
            finishSave(error: "表示設定を保存できませんでした: \(error.localizedDescription)")
        }
    }
}

/// Atomic file replacement can stall the main thread when a tab choice changes.
/// The actor serializes writes and skips an older snapshot if a newer one arrived first.
private actor DisplayPreferencesFileWriter {
    enum Result: Equatable {
        case written, skipped, failed(String)
        var error: String? { if case .failed(let reason) = self { "表示設定を保存できませんでした: \(reason)" } else { nil } }
    }
    private var latestRevision = 0

    func write(_ data: Data, to url: URL, revision: Int) -> Result {
        guard revision > latestRevision else { return .skipped }
        latestRevision = revision
        do {
            try data.write(to: url, options: .atomic)
            return .written
        } catch {
            return .failed(error.localizedDescription)
        }
    }
}

extension DisplaySettings {
    /// Web `pngTemplateDescription(template, t().pngYAxisDescription)`: an automatic description in the display language.
    func pngTemplateDescription(_ template: ExportTemplate) -> String {
        template.pngDescription { webCopyFormat("pngYAxisDescription", "PNG / Y軸 %@px", $0) }
    }
}
