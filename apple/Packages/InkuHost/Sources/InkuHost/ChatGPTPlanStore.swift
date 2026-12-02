import CryptoKit
import Darwin
import Foundation
import Security

/// Only this nonsecret identity is persisted in queued requests and executions.
public struct ChatGPTPlanSession: Codable, Sendable, Equatable {
    public let profileID: String
    public let generation: Int64
    public init(profileID: String, generation: Int64) { self.profileID = profileID; self.generation = generation }
}

public struct ChatGPTPlanProfile: Identifiable, Sendable, Equatable {
    public let id: String
    public let label: String
    public let email: String?
    public let clientID: String
    public let state: String
    public let generation: Int64
    public let scopes: [String]
    public let expiresAt: Date
    public init(id: String, label: String, email: String?, clientID: String, state: String, generation: Int64,
                scopes: [String], expiresAt: Date) {
        self.id = id; self.label = label; self.email = email; self.clientID = clientID; self.state = state
        self.generation = generation; self.scopes = scopes; self.expiresAt = expiresAt
    }
}

public struct ChatGPTPlanState: Sendable {
    public let enabled: Bool
    public let activeProfileID: String?
    public let profiles: [ChatGPTPlanProfile]
    public let pendingRegistrations: [String]
    /// Each unfinished registration's client id (core `sign_in_connection_view` shows it, as the Web does).
    public let pendingClientIDs: [String: String]
    public init(enabled: Bool, activeProfileID: String?, profiles: [ChatGPTPlanProfile], pendingRegistrations: [String],
                pendingClientIDs: [String: String] = [:]) {
        self.enabled = enabled; self.activeProfileID = activeProfileID; self.profiles = profiles
        self.pendingRegistrations = pendingRegistrations; self.pendingClientIDs = pendingClientIDs
    }
}

public struct ChatGPTPlanModel: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let label: String
    public init(id: String, label: String) { self.id = id; self.label = label }
}

/// Server chatgpt_models.publication: the active profile's saved catalog with its published marks.
public struct ChatGPTPlanPublication: Sendable, Equatable {
    /// A ChatGPT plan model takes images, so a model without a saved choice serves both purposes.
    public static let defaultPurposes: [String] = {
        (try? ChatGPTPolicy.call("sign_in_usable", ["profile": .object([:]), "model": .string("")])["purposes"].array?.compactMap(\.string)) ?? []
    }()
    public let profileID: String
    public let generation: Int64
    public let models: [ChatGPTPlanModel]
    public let published: Set<String>
    /// Every catalog model's purposes, in `llm`, `vision` order.
    public let purposes: [String: [String]]
    public let assessedModels: [String: ProviderModelSettings]
    /// Core `chatgpt_publication`'s answer as it came, for core `sign_in_publication_draft` (empty when not from core).
    public let coreAnswer: Data
    public init(profileID: String, generation: Int64, models: [ChatGPTPlanModel], published: Set<String>,
                purposes: [String: [String]] = [:], assessedModels: [String: ProviderModelSettings] = [:], coreAnswer: Data = Data()) {
        self.profileID = profileID; self.generation = generation; self.models = models; self.published = published
        self.assessedModels = assessedModels; self.coreAnswer = coreAnswer
        self.purposes = Dictionary(uniqueKeysWithValues: models.map { ($0.id, Self.ordered(purposes[$0.id] ?? Self.defaultPurposes)) })
    }
    /// In catalog order, as Server's drawing and Vision catalogs list them.
    public var publishedModels: [ChatGPTPlanModel] { models.filter { published.contains($0.id) } }
    public func purposes(of id: String) -> [String] { purposes[id] ?? Self.defaultPurposes }
    static func ordered(_ purposes: [String]) -> [String] { defaultPurposes.filter(purposes.contains) }
}

struct ChatGPTStoredProfile: Codable, Sendable {
    var id: String
    var issuer: String
    var subject: String
    var email: String?
    var clientID: String
    var label: String
    var state: String
    var generation: Int64
    var accessToken: String?
    var refreshToken: String?
    var idToken: String?
    var scopes: [String]
    var expiresAt: Date
    var earliestRefreshAt: Date
    var models: [ChatGPTPlanModel]?
    var modelsExpireAt: Date?
    /// Server `published_models`: the models this profile publishes for drawing. Absent in a vault saved before it.
    var publishedModels: [String]?
    /// The purposes chosen per model (`llm`, `vision`); a model without an entry serves both.
    var modelPurposes: [String: [String]]?
    /// The members core keeps that Swift does not read (`oidc_nonce`, `model_metadata`, ...), as a JSON object, so a
    /// sign-in flow's write keeps them (step 5).
    var coreExtras: String?
    var publicValue: ChatGPTPlanProfile {
        .init(id: id, label: label, email: email, clientID: clientID, state: state,
              generation: generation, scopes: scopes, expiresAt: expiresAt)
    }
}

struct ChatGPTVaultState: Codable, Sendable {
    var schema = "inku.chatgpt-plan.v1"
    var enabled = false
    var hostID: String?
    var activeProfileID: String?
    var profiles: [String: ChatGPTStoredProfile] = [:]
    var pendingRegistrations: [String: String] = [:]
    var publicValue: ChatGPTPlanState {
        .init(enabled: enabled, activeProfileID: activeProfileID,
              profiles: profiles.values.map(\.publicValue).sorted { $0.id < $1.id },
              pendingRegistrations: pendingRegistrations.keys.filter { profiles[$0] == nil }.sorted(),
              pendingClientIDs: pendingRegistrations.filter { profiles[$0.key] == nil })
    }
}

/// A synchronous, atomic Keychain item is the vault key, never a plaintext token fallback.
protocol ChatGPTVaultKeyStore: Sendable {
    func readKey() throws -> Data?
    func saveKey(_ key: Data) throws
}

struct ChatGPTKeychainVaultKeyStore: ChatGPTVaultKeyStore {
    let account: String
    private var query: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "app.inku.chatgpt-plan.vault-key",
         kSecAttrAccount as String: account, kSecAttrSynchronizable as String: false]
    }
    func readKey() throws -> Data? {
        var query = query; query[kSecReturnData as String] = true; query[kSecMatchLimit as String] = kSecMatchLimitOne
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess, let data = result as? Data, data.count == 32 else { throw HostError("chatgpt_credentials_unavailable") }
        return data
    }
    func saveKey(_ key: Data) throws {
        var query = query; query[kSecValueData as String] = key
        query[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let status = SecItemAdd(query as CFDictionary, nil)
        guard status == errSecSuccess else { throw HostError("chatgpt_credentials_write_failed") }
    }
}

struct ChatGPTVaultFileIdentity: Equatable {
    let device: dev_t
    let inode: ino_t
    let size: off_t
    let modifiedSeconds: time_t
    let modifiedNanoseconds: Int
    init(_ info: stat) {
        device = info.st_dev; inode = info.st_ino; size = info.st_size
        modifiedSeconds = info.st_mtimespec.tv_sec; modifiedNanoseconds = info.st_mtimespec.tv_nsec
    }
}

private final class ChatGPTVaultCache: @unchecked Sendable {
    private let lock = NSLock()
    private var entry: (ChatGPTVaultFileIdentity, ChatGPTVaultState)?
    func value(for identity: ChatGPTVaultFileIdentity) -> ChatGPTVaultState? {
        lock.withLock { entry.flatMap { $0.0 == identity ? $0.1 : nil } }
    }
    func set(_ value: ChatGPTVaultState, identity: ChatGPTVaultFileIdentity) {
        lock.withLock { entry = (identity, value) }
    }
    func clear() { lock.withLock { entry = nil } }
}

/// Profiles, identity and rotated tokens have a single atomic encrypted-file commit.
struct ChatGPTPlanStore: Sendable {
    private static let maximumBytes = 1_048_576
    /// The core's registration limit (`sign_in_auth_constants`); the vault never holds more of either kind.
    static let registrations: Int = {
        guard let value = (try? ChatGPTPolicy.call("sign_in_auth_constants"))?["registrations"].number.flatMap(Int.init) else {
            preconditionFailure("the core answers the registration limit")
        }
        return value
    }()
    let directory: URL
    let keys: any ChatGPTVaultKeyStore
    private let cache = ChatGPTVaultCache()
    var stateURL: URL { directory.appendingPathComponent("profiles.sealed") }
    init(directory: URL, keys: (any ChatGPTVaultKeyStore)? = nil) {
        self.directory = directory
        let account = SHA256.hash(data: Data(Self.accountPath(directory).utf8)).map { String(format: "%02x", $0) }.joined()
        self.keys = keys ?? ChatGPTKeychainVaultKeyStore(account: account)
    }

    /// The vault key's Keychain account is named by the folder. iOS moves the app's sandbox to a new path on every
    /// install and update while keeping its files (ios-app step 5 screen check, 2026-11-09), so on iOS the folder is
    /// named from the app's home; with the full path the key was lost and the sealed vault could not be opened.
    static func accountPath(_ directory: URL) -> String {
        let path = directory.standardizedFileURL.path
        #if os(iOS)
        let home = URL(fileURLWithPath: NSHomeDirectory(), isDirectory: true).standardizedFileURL.path
        if path.hasPrefix(home + "/") { return "~" + path.dropFirst(home.count) }
        #endif
        return path
    }
    func load() throws -> ChatGPTVaultState {
        try loadWithIdentity().value
    }
    func loadWithIdentity() throws -> (value: ChatGPTVaultState, identity: ChatGPTVaultFileIdentity?) {
        guard FileManager.default.fileExists(atPath: stateURL.path) else { cache.clear(); return (.init(), nil) }
        try checkDirectory()
        let descriptor = Darwin.open(stateURL.path, O_RDONLY | O_NOFOLLOW)
        guard descriptor >= 0 else { throw HostError("chatgpt_credentials_unavailable") }
        defer { Darwin.close(descriptor) }
        var info = stat()
        guard fstat(descriptor, &info) == 0, info.st_mode & S_IFMT == S_IFREG,
              info.st_mode & 0o077 == 0, info.st_uid == getuid(), info.st_size <= Self.maximumBytes else { throw HostError("chatgpt_credentials_unavailable") }
        let identity = ChatGPTVaultFileIdentity(info)
        if let cached = cache.value(for: identity) { return (cached, identity) }
        guard let key = try keys.readKey() else { throw HostError("chatgpt_credentials_unavailable") }
        var data = Data(); var buffer = [UInt8](repeating: 0, count: 16384)
        while true {
            let count = Darwin.read(descriptor, &buffer, buffer.count)
            guard count >= 0 else { throw HostError("chatgpt_credentials_unavailable") }
            if count == 0 { break }
            guard data.count + count <= Self.maximumBytes else { throw HostError("chatgpt_storage_full") }
            data.append(contentsOf: buffer.prefix(count))
        }
        do {
            let value = try JSONDecoder().decode(ChatGPTVaultState.self,
                from: AES.GCM.open(AES.GCM.SealedBox(combined: data), using: SymmetricKey(data: key)))
            guard value.schema == "inku.chatgpt-plan.v1", value.profiles.count <= Self.registrations,
                  value.pendingRegistrations.count <= Self.registrations else {
                throw HostError("chatgpt_credentials_unavailable")
            }
            cache.set(value, identity: identity)
            return (value, identity)
        } catch { throw HostError("chatgpt_credentials_unavailable") }
    }
    func write(_ value: ChatGPTVaultState) throws {
        try ensureDirectory()
        guard value.profiles.count <= Self.registrations, value.pendingRegistrations.count <= Self.registrations else {
            throw HostError("chatgpt_profile_limit")
        }
        let key: Data
        if let existing = try keys.readKey() { key = existing }
        else {
            var bytes = [UInt8](repeating: 0, count: 32)
            guard SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes) == errSecSuccess else { throw HostError("chatgpt_credentials_write_failed") }
            key = Data(bytes); try keys.saveKey(key)
        }
        let encoder = JSONEncoder(); encoder.outputFormatting = [.sortedKeys]
        guard let data = try AES.GCM.seal(encoder.encode(value), using: SymmetricKey(data: key)).combined,
              data.count <= Self.maximumBytes else { throw HostError("chatgpt_storage_full") }
        let temporary = directory.appendingPathComponent(".profiles-" + UUID().uuidString)
        let descriptor = Darwin.open(temporary.path, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0o600)
        guard descriptor >= 0 else { throw HostError("chatgpt_credentials_write_failed") }
        defer { Darwin.close(descriptor); try? FileManager.default.removeItem(at: temporary) }
        try data.withUnsafeBytes { bytes in
            var offset = 0
            while offset < bytes.count {
                let count = Darwin.write(descriptor, bytes.baseAddress!.advanced(by: offset), bytes.count - offset)
                guard count > 0 else { throw HostError("chatgpt_credentials_write_failed") }; offset += count
            }
        }
        guard fsync(descriptor) == 0, Darwin.rename(temporary.path, stateURL.path) == 0 else { throw HostError("chatgpt_credentials_write_failed") }
        let directoryFD = Darwin.open(directory.path, O_RDONLY | O_NOFOLLOW)
        guard directoryFD >= 0 else { throw HostError("chatgpt_credentials_write_failed") }
        defer { Darwin.close(directoryFD) }
        guard fsync(directoryFD) == 0 else { throw HostError("chatgpt_credentials_write_failed") }
        var info = stat()
        if fstat(descriptor, &info) == 0 { cache.set(value, identity: ChatGPTVaultFileIdentity(info)) }
        else { cache.clear() }
    }
    func ensureDirectory() throws {
        if !FileManager.default.fileExists(atPath: directory.path) {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true,
                attributes: [.posixPermissions: 0o700])
        }
        try checkDirectory()
    }
    private func checkDirectory() throws {
        var info = stat()
        guard lstat(directory.path, &info) == 0, info.st_mode & S_IFMT == S_IFDIR,
              info.st_mode & 0o077 == 0, info.st_uid == getuid() else { throw HostError("chatgpt_credentials_unavailable") }
    }
    func lease(_ name: String, deadline: Date, check: @escaping @Sendable () async throws -> Void = {}) async throws -> ChatGPTFileLease {
        guard name.range(of: "^[A-Za-z0-9-]{1,80}$", options: .regularExpression) != nil else { throw HostError("chatgpt_session_stale") }
        try ensureDirectory()
        let location = directory.appendingPathComponent(name + ".lock")
        let descriptor = Darwin.open(location.path, O_RDWR | O_CREAT | O_NOFOLLOW, 0o600)
        guard descriptor >= 0 else { throw HostError("chatgpt_credentials_unavailable") }
        var adopted = false; defer { if !adopted { Darwin.close(descriptor) } }
        var info = stat()
        guard fstat(descriptor, &info) == 0, info.st_mode & S_IFMT == S_IFREG,
              info.st_mode & 0o077 == 0, info.st_uid == getuid() else { throw HostError("chatgpt_credentials_unavailable") }
        while true {
            try Task.checkCancellation(); try await check()
            guard Date() < deadline else { throw ChatGPTWire.transport(.timeout) }
            if flock(descriptor, LOCK_EX | LOCK_NB) == 0 { adopted = true; return ChatGPTFileLease(descriptor) }
            guard errno == EWOULDBLOCK || errno == EAGAIN else { throw HostError("chatgpt_credentials_unavailable") }
            try await Task.sleep(for: .milliseconds(100))
        }
    }
}

final class ChatGPTFileLease: @unchecked Sendable {
    private let descriptor: Int32
    init(_ descriptor: Int32) { self.descriptor = descriptor }
    deinit { flock(descriptor, LOCK_UN); Darwin.close(descriptor) }
}
