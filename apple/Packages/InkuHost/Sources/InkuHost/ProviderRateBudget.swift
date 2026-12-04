import Foundation
import InkuPersistence

struct ProviderRateEnvironment: Sendable {
    let clock: @Sendable () -> Date
    let sleep: @Sendable (TimeInterval) async throws -> Void
    static let live = Self(clock: { Date() }, sleep: { try await Task.sleep(for: .seconds($0)) })
}

/// The DB transaction, rather than this actor's memory, owns shared admission state.
actor ProviderRateBudget {
    static let window: TimeInterval = 62
    nonisolated let environment: ProviderRateEnvironment
    private let database: InkuDatabase
    init(database: InkuDatabase, environment: ProviderRateEnvironment = .live) {
        self.database = database; self.environment = environment
    }
    nonisolated func now() -> Date { environment.clock() }

    /// CountTokens is not a generation reservation. Still verify durable accounting
    /// before its HTTP call, so a broken ledger cannot cause any provider send.
    /// The daily limit is judged at reservation, after the count, as Server does.
    func prepare(provider: ProviderSettings) async throws {
        _ = try await database.providerRateState(providerID: provider.id)
    }

    func reserve(provider: ProviderSettings, inputTokens: Int, deadline: Date) async throws -> String {
        let limits = provider.effectiveRateLimits
        guard inputTokens >= 0 else { throw HostError("rate_limited") }
        try ProviderAdmission.preflight(.integer(inputTokens), limits: limits)
        let token = UUID().uuidString
        while true {
            try Task.checkCancellation()
            let now = now(), timestamp = now.timeIntervalSince1970
            let delay = try await database.changeProviderRateState(providerID: provider.id) { state in
                let result = try ProviderAdmission.call(.object(["action": .string("admit"), "state": ProviderAdmission.state(state),
                    "now": .number(String(timestamp)), "kind": .string(provider.kind.rawValue), "limits": ProviderAdmission.limits(limits),
                    "input_tokens": .integer(inputTokens), "id": .string(token)]))
                switch result["decision"].string {
                case "reject": throw HostError("rate_limited")
                case "admit":
                    guard timestamp < deadline.timeIntervalSince1970 else { throw HostError("rate_limited") }
                    try ProviderAdmission.apply(result["state"], to: &state)
                    return 0.0
                case "wait":
                    guard let delay = result["seconds"].number.flatMap(Double.init), delay.isFinite, delay > 0 else { throw PersistenceError.corruptDatabase }
                    try ProviderAdmission.apply(result["state"], to: &state)
                    return delay
                default: throw PersistenceError.corruptDatabase
                }
            }
            if delay <= 0 { return token }
            // Server waits without its own deadline; the attempt deadline ends the wait as rate_limited.
            try await environment.sleep(delay)
        }
    }

    func settle(providerID: String, reservation: String, used: Int?) async throws {
        let now = now().timeIntervalSince1970
        try await database.changeProviderRateState(providerID: providerID) { state in
            if let used, used < 0 { throw PersistenceError.invalidRecord("negative provider usage") }
            let result = try ProviderAdmission.call(.object(["action": .string("settle"), "state": ProviderAdmission.state(state),
                "now": .number(String(now)), "id": .string(reservation), "input_tokens": used.map { .integer($0) } ?? .null]))
            try ProviderAdmission.apply(result["state"], to: &state)
        }
    }
    func coolDown(providerID: String, seconds: TimeInterval) async throws {
        let now = now().timeIntervalSince1970
        let delay = seconds.isFinite ? max(Self.window, seconds) : Self.window
        try await database.changeProviderRateState(providerID: providerID) { state in
            let result = try ProviderAdmission.call(.object(["action": .string("pause"), "state": ProviderAdmission.state(state),
                "now": .number(String(now)), "seconds": .number(String(delay))]))
            try ProviderAdmission.apply(result["state"], to: &state)
        }
    }
    static func day(_ date: Date, kind: ProviderKind) throws -> String {
        let result = try ProviderAdmission.call(.object(["action": .string("day"), "now": .number(String(date.timeIntervalSince1970)), "kind": .string(kind.rawValue)]))
        guard let day = result["day"].string else { throw PersistenceError.corruptDatabase }
        return day
    }

    static func retryAfter(_ header: String?, raw: Data, now: Date) -> TimeInterval {
        let input: ExactJSON = .object(["action": .string("retry"), "now": .number(String(now.timeIntervalSince1970)),
            "retry_after": .optional(header), "raw_bytes": .array(raw.map { .integer($0) })])
        return (try? ProviderAdmission.call(input)["seconds"].number.flatMap(Double.init)) ?? window
    }
}
