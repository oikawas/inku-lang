import CryptoKit
import Foundation
import InkuHost
import InkuPersistence
import Observation

private struct BackupManifest: Codable, Sendable {
    var lastSuccess: Date?
    var files: [String] = []
    // Optional so manifests written by older versions remain readable.
    var pendingDeletion: [String]?
}

public struct LocalBackupGeneration: Identifiable, Sendable, Equatable {
    public let name: String
    public let modifiedAt: Date?
    public let byteCount: Int64
    public var id: String { name }
    public var isManual: Bool { name.hasPrefix("inku-manual-") }
}

private struct BackupSnapshot: Sendable {
    let lastSuccess: Date?
    let generations: [LocalBackupGeneration]
    let totalBytes: Int64
}

struct LogCleanupError: LocalizedError {
    let deleted: Int
    let underlying: Error
    var errorDescription: String? { underlying.localizedDescription }
}

private actor LocalMaintenanceStore {
    private let directory: URL
    init(directory: URL) { self.directory = directory }
    private var manifestURL: URL { directory.appendingPathComponent("automatic-backups.json") }
    func manifest() throws -> BackupManifest {
        guard FileManager.default.fileExists(atPath: manifestURL.path) else { return BackupManifest() }
        return try JSONDecoder().decode(BackupManifest.self, from: Data(contentsOf: manifestURL))
    }
    func nextBackupURL(now: Date) throws -> URL {
        let folder = directory.appendingPathComponent("automatic-backups", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder.appendingPathComponent("inku-auto-\(Int64(now.timeIntervalSince1970 * 1000))-\(UUID().uuidString).sqlite")
    }
    func nextManualBackupURL(now: Date) throws -> URL {
        let automatic = try nextBackupURL(now: now)
        return automatic.deletingLastPathComponent().appendingPathComponent(automatic.lastPathComponent.replacingOccurrences(of: "inku-auto-", with: "inku-manual-"))
    }
    func recordManual(url: URL) throws {
        let metadata = try url.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey])
        guard metadata.isRegularFile == true, metadata.isSymbolicLink != true, (metadata.fileSize ?? 0) > 0 else { throw HostError("backup_output_unavailable") }
        var record = try manifest()
        record.files.append(url.lastPathComponent)
        try JSONEncoder().encode(record).write(to: manifestURL, options: .atomic)
    }
    func snapshot() throws -> BackupSnapshot {
        var record = try manifest()
        try finishPendingDeletions(&record)
        let folder = directory.appendingPathComponent("automatic-backups", isDirectory: true)
        guard FileManager.default.fileExists(atPath: folder.path) else {
            return BackupSnapshot(lastSuccess: record.lastSuccess, generations: [], totalBytes: 0)
        }
        let keys: Set<URLResourceKey> = [.isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey, .contentModificationDateKey]
        let files = try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: Array(keys), options: [.skipsHiddenFiles])
        var generations: [LocalBackupGeneration] = []
        var totalBytes: Int64 = 0
        let owned = Set(record.files)
        for file in files where owned.contains(file.lastPathComponent) && (file.lastPathComponent.hasPrefix("inku-auto-") || file.lastPathComponent.hasPrefix("inku-manual-")) && file.pathExtension == "sqlite" {
            let metadata = try file.resourceValues(forKeys: keys)
            guard metadata.isRegularFile == true, metadata.isSymbolicLink != true else { continue }
            let bytes = Int64(max(0, metadata.fileSize ?? 0))
            let sum = totalBytes.addingReportingOverflow(bytes)
            guard !sum.overflow else { throw HostError("backup_size_out_of_range") }
            totalBytes = sum.partialValue
            generations.append(LocalBackupGeneration(name: file.lastPathComponent, modifiedAt: metadata.contentModificationDate, byteCount: bytes))
        }
        generations.sort { $0.name > $1.name }
        return BackupSnapshot(lastSuccess: record.lastSuccess, generations: generations, totalBytes: totalBytes)
    }
    func retainedURL(name: String) throws -> URL {
        guard !name.contains("/"), !name.contains("\\"), (name.hasPrefix("inku-auto-") || name.hasPrefix("inku-manual-")), name.hasSuffix(".sqlite"),
              try manifest().files.contains(name) else { throw HostError("backup_not_found") }
        let folder = directory.appendingPathComponent("automatic-backups", isDirectory: true)
        let folderValues = try folder.resourceValues(forKeys: [.isDirectoryKey, .isSymbolicLinkKey])
        guard folderValues.isDirectory == true, folderValues.isSymbolicLink != true else { throw HostError("backup_not_found") }
        let url = folder.appendingPathComponent(name)
        let values = try url.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey])
        guard values.isRegularFile == true, values.isSymbolicLink != true else { throw HostError("backup_not_found") }
        return url
    }
    func deleteRetained(name: String) throws {
        _ = try retainedURL(name: name)
        var record = try manifest()
        if !(record.pendingDeletion ?? []).contains(name) { record.pendingDeletion = (record.pendingDeletion ?? []) + [name] }
        try JSONEncoder().encode(record).write(to: manifestURL, options: .atomic)
        try finishPendingDeletions(&record)
    }
    private func finishPendingDeletions(_ record: inout BackupManifest) throws {
        for name in record.pendingDeletion ?? [] {
            guard record.files.contains(name), !name.contains("/"), !name.contains("\\"),
                  (name.hasPrefix("inku-auto-") || name.hasPrefix("inku-manual-")), name.hasSuffix(".sqlite") else {
                throw HostError("backup_not_found")
            }
            let folder = directory.appendingPathComponent("automatic-backups", isDirectory: true)
            let folderValues = try folder.resourceValues(forKeys: [.isDirectoryKey, .isSymbolicLinkKey])
            guard folderValues.isDirectory == true, folderValues.isSymbolicLink != true else { throw HostError("backup_not_found") }
            let url = folder.appendingPathComponent(name)
            if FileManager.default.fileExists(atPath: url.path) {
                let metadata = try url.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey])
                guard metadata.isRegularFile == true, metadata.isSymbolicLink != true else { throw HostError("backup_not_found") }
                try FileManager.default.removeItem(at: url)
            }
            record.files.removeAll { $0 == name }
            record.pendingDeletion?.removeAll { $0 == name }
            try JSONEncoder().encode(record).write(to: manifestURL, options: .atomic)
        }
    }
    func completed(url: URL, retention: Int, at: Date) throws {
        let metadata = try url.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey])
        guard (1...100).contains(retention), metadata.isRegularFile == true, metadata.isSymbolicLink != true,
              (metadata.fileSize ?? 0) > 0 else { throw HostError("backup_output_unavailable") }
        var record = try manifest()
        record.lastSuccess = at
        record.files.append(url.lastPathComponent)
        let automatic = record.files.filter { $0.hasPrefix("inku-auto-") }
        let removed = Array(automatic.prefix(max(0, automatic.count - retention)))
        // Record the verified replacement and the owned deletion intent before
        // deleting anything, so an interrupted pass can resume safely.
        var pending = record.pendingDeletion ?? []
        for name in removed where !pending.contains(name) { pending.append(name) }
        record.pendingDeletion = pending
        try JSONEncoder().encode(record).write(to: manifestURL, options: .atomic)
        try finishPendingDeletions(&record)
    }
    func log(work: SavedWork) throws {
        let folder = directory.appendingPathComponent("result-logs", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let name = SHA256.hash(data: Data(work.id.utf8)).map { String(format: "%02x", $0) }.joined()
        let file = folder.appendingPathComponent(name + ".json")
        guard !FileManager.default.fileExists(atPath: file.path) else { return }
        try JSONEncoder().encode(work).write(to: file, options: .atomic)
    }

    func log(execution: DrawingLogRecord) throws {
        let folder = directory.appendingPathComponent("drawing-logs", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true,
                                               attributes: [.posixPermissions: 0o700])
        let name = SHA256.hash(data: Data(execution.id.utf8)).map { String(format: "%02x", $0) }.joined()
        let file = folder.appendingPathComponent(name + ".json")
        let decoder = JSONDecoder(); decoder.dateDecodingStrategy = .iso8601
        if FileManager.default.fileExists(atPath: file.path),
           let previous = try? decoder.decode(DrawingLogRecord.self, from: Data(contentsOf: file)),
           previous.databaseRevision >= execution.databaseRevision { return }
        let encoder = JSONEncoder(); encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(execution).write(to: file, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
    }

    private func logFolder(_ name: String) throws -> URL? {
        let folder = directory.appendingPathComponent(name, isDirectory: true)
        guard FileManager.default.fileExists(atPath: folder.path) else { return nil }
        let values = try folder.resourceValues(forKeys: [.isDirectoryKey, .isSymbolicLinkKey])
        guard values.isDirectory == true, values.isSymbolicLink != true else { return nil }
        return folder
    }

    private func removeLog(at url: URL, olderThan cutoff: Date? = nil) throws -> Bool {
        let name = url.lastPathComponent
        guard name.hasSuffix(".json") else { return false }
        let stem = name.dropLast(5)
        guard stem.utf8.count == 64, stem.utf8.allSatisfy({ (48...57).contains($0) || (65...70).contains($0) || (97...102).contains($0) }) else { return false }
        let values = try url.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey, .contentModificationDateKey])
        guard values.isRegularFile == true, values.isSymbolicLink != true else { return false }
        if let cutoff { guard let modified = values.contentModificationDate, modified < cutoff else { return false } }
        try FileManager.default.removeItem(at: url)
        return true
    }

    func removeLog(folder name: String, id: String) throws {
        guard let folder = try logFolder(name) else { return }
        let hash = SHA256.hash(data: Data(id.utf8)).map { String(format: "%02x", $0) }.joined()
        let file = folder.appendingPathComponent(hash + ".json")
        guard FileManager.default.fileExists(atPath: file.path) else { return }
        _ = try removeLog(at: file)
    }

    func removeLogs(olderThan cutoff: Date) throws -> Int {
        var count = 0
        do {
            for name in ["result-logs", "drawing-logs"] {
                guard let folder = try logFolder(name) else { continue }
                for file in try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.isRegularFileKey, .isSymbolicLinkKey, .contentModificationDateKey]) {
                    if try removeLog(at: file, olderThan: cutoff) { count += 1 }
                }
            }
        } catch { throw LogCleanupError(deleted: count, underlying: error) }
        return count
    }
}

@MainActor @Observable
public final class LocalMaintenance {
    public private(set) var backupStatus = ""
    public private(set) var logStatus = ""
    public private(set) var backupDirectory: URL?
    public private(set) var backupLastSuccess: Date?
    public private(set) var backupGenerations: [LocalBackupGeneration] = []
    public private(set) var backupTotalBytes: Int64 = 0
    /// The database file's size now, for Web `dbBackupEstimatedBytes` (size × generations kept).
    public private(set) var databaseBytes: Int64?
    public private(set) var backupInfoLoaded = false
    public private(set) var backupInfoError: String?
    public private(set) var backupError: String?
    @ObservationIgnored private var store: LocalMaintenanceStore?
    @ObservationIgnored private var checkingBackup = false
    @ObservationIgnored private var backupRunning = false
    @ObservationIgnored private var clock: @Sendable () -> Date
    @ObservationIgnored private var calendar: @Sendable () -> Calendar
    public init(directory: URL? = nil, now: @escaping @Sendable () -> Date = { Date() },
                calendar: @escaping @Sendable () -> Calendar = { .current }) {
        clock = now
        self.calendar = calendar
        if let directory {
            store = LocalMaintenanceStore(directory: directory)
            backupDirectory = directory.appendingPathComponent("automatic-backups", isDirectory: true)
        }
    }

    public func connect(app: AppModel) {
        guard store == nil, let directory = app.localDataDirectory() else { return }
        store = LocalMaintenanceStore(directory: directory)
        backupDirectory = directory.appendingPathComponent("automatic-backups", isDirectory: true)
    }
    public func nextBackupDate(preferences: DisplayPreferences) -> Date? {
        guard preferences.automaticBackup, backupInfoLoaded else { return nil }
        return try? preferences.nextAutomaticBackupDate(lastSuccess: backupLastSuccess, now: clock(), calendar: calendar())
    }
    public func refreshBackupInfo(app: AppModel) async {
        connect(app: app)
        await refreshBackupInfo()
        let bytes = app.databaseFileURL.flatMap {
            (try? FileManager.default.attributesOfItem(atPath: $0.path)[.size] as? NSNumber)?.int64Value
        }
        if databaseBytes != bytes { databaseBytes = bytes }
    }
    public func refreshBackupInfo() async {
        guard let store else {
            let message = "バックアップの保存先を利用できません。"
            if backupInfoError != message { backupInfoError = message }
            return
        }
        do {
            let snapshot = try await store.snapshot()
            try Task.checkCancellation()
            if backupLastSuccess != snapshot.lastSuccess { backupLastSuccess = snapshot.lastSuccess }
            if backupGenerations != snapshot.generations { backupGenerations = snapshot.generations }
            if backupTotalBytes != snapshot.totalBytes { backupTotalBytes = snapshot.totalBytes }
            if !backupInfoLoaded { backupInfoLoaded = true }
            if backupInfoError != nil { backupInfoError = nil }
        } catch is CancellationError { }
        catch {
            let message = "バックアップの状態を読み込めませんでした: \(error.localizedDescription)"
            if backupInfoError != message { backupInfoError = message }
        }
    }
    public func deleteRetainedBackup(name: String, display: DisplaySettings? = nil) async {
        guard let store else { return }
        do { try await store.deleteRetained(name: name); backupError = nil; backupStatus = display?.webCopy("settingsDbBackupDeleted", "バックアップを削除しました。") ?? ""; await refreshBackupInfo() }
        catch { backupError = error.localizedDescription }
    }
    public func restoreRetainedBackup(name: String, app: AppModel) async {
        guard let store, !app.isBusy else { return }
        do {
            let source = try await store.retainedURL(name: name)
            let safety = try await store.nextManualBackupURL(now: clock())
            guard await app.backup(to: safety, cleanup: false) else { return }
            try await store.recordManual(url: safety)
            backupStatus = app.display.webCopy("settingsDbBackupRestoring", "リカバリしています…")
            let revision = app.restorationRevision
            await app.restore(from: source)
            await refreshBackupInfo(app: app)
            if app.restorationRevision != revision {
                backupStatus = app.display.label("リカバリしました。置き換える前の DB は \(safety.lastPathComponent) として保存しました。",
                                                 "Restored. The database it replaced was saved as \(safety.lastPathComponent).")
                backupError = nil
            }
        } catch { backupError = error.localizedDescription }
    }
    public func checkBackup(app: AppModel, automationRunning: Bool) async {
        guard !checkingBackup else { return }
        checkingBackup = true
        defer { checkingBackup = false }
        await refreshBackupInfo(app: app)
        guard !app.isBusy, !automationRunning else { return }
        await checkAutomaticBackup(preferences: app.display.preferences) { url in
            guard !app.isBusy else { return false }
            return await app.backup(to: url)
        }
    }

    /// The database owner supplies a verified snapshot operation; the schedule and retention own only automatic files.
    public func checkAutomaticBackup(preferences: DisplayPreferences, create: @MainActor (URL) async throws -> Bool) async {
        guard !backupRunning, let store, preferences.automaticBackup else { return }
        backupRunning = true
        defer { backupRunning = false }
        do {
            let manifest = try await store.manifest()
            let now = clock()
            let due = try preferences.nextAutomaticBackupDate(lastSuccess: manifest.lastSuccess, now: now, calendar: calendar())
            guard due <= now else { return }
            try Task.checkCancellation()
            let url = try await store.nextBackupURL(now: now)
            guard try await create(url) else {
                backupError = "自動バックアップを保存できませんでした。"
                backupStatus = "自動バックアップを保存できませんでした。"
                return
            }
            try await store.completed(url: url, retention: preferences.automaticBackupRetention, at: clock())
            backupStatus = "自動バックアップを保存しました。"
            backupError = nil
            await refreshBackupInfo()
        } catch is CancellationError {} catch {
            backupError = error.localizedDescription
            backupStatus = "自動バックアップ: \(error.localizedDescription)"
        }
    }
    public func log(work: SavedWork?, enabled: Bool) async {
        guard let store, enabled, let work, work.lineageNodeID != nil else { return }
        do { try await store.log(work: work); logStatus = "" }
        catch { logStatus = "生成結果のログを保存できませんでした: \(error.localizedDescription)" }
    }

    public func log(execution: DrawingLogRecord, enabled: Bool) async {
        guard let store, enabled else { return }
        do { try await store.log(execution: execution); logStatus = "" }
        catch { logStatus = "描画ログのファイルを保存できませんでした。" }
    }

    func removeDeletedWorkLogs(ids: [String], database: InkuDatabase) async {
        guard let store else { return }
        do {
            for id in ids {
                guard try await database.work(id: id) == nil else { continue }
                try await store.removeLog(folder: "result-logs", id: id)
                if let location = try? WorkIdentity.location(id),
                   try await !database.hasSavedWorks(executionID: location.executionID) {
                    try await store.removeLog(folder: "drawing-logs", id: location.executionID)
                }
            }
        } catch { logStatus = "ログのファイルを片付けられませんでした: \(error.localizedDescription)" }
    }

    func removeOldLogs(olderThan cutoff: Date) async throws -> Int {
        guard let store else { throw HostError("log_directory_unavailable") }
        do { return try await store.removeLogs(olderThan: cutoff) }
        catch { logStatus = "ログのファイルを片付けられませんでした: \(error.localizedDescription)"; throw error }
    }
}
