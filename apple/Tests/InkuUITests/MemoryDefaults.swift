import Foundation

/// Settings that live as long as the test. A suite of its own leaves an empty file in the Preferences folder, even
/// after `removePersistentDomain`.
final class MemoryDefaults: UserDefaults {
    private var values: [String: Any] = [:]

    override func object(forKey key: String) -> Any? { values[key] }
    override func string(forKey key: String) -> String? { values[key] as? String }
    override func dictionary(forKey key: String) -> [String: Any]? { values[key] as? [String: Any] }
    override func set(_ value: Any?, forKey key: String) { values[key] = value }
    override func removeObject(forKey key: String) { values[key] = nil }
    override func dictionaryRepresentation() -> [String: Any] { values }
}
