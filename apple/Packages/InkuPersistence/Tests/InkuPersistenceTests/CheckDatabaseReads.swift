import InkuPersistence

// Checks inspect full work rows through the same metadata and single-work reads as the app.
extension InkuDatabase {
    func list(limit: Int = 100, offset: Int = 0) throws -> [SavedWork] {
        guard limit > 0, offset >= 0, limit + offset <= 1000 else {
            throw PersistenceError.invalidRecord("invalid fixture page")
        }
        return try recentMetadata(limit: limit + offset).dropFirst(offset).compactMap { try work(id: $0.id) }
    }
}
