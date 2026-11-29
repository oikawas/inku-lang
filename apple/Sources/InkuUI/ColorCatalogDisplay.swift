import InkuHost

/// Resolve names for display only; drawing continues to require a current ID.
enum ColorCatalogDisplay {
    static func name(id: String?, recorded: String? = nil) -> String? {
        guard let id else { return recorded }
        guard let result = try? PipelineDefaults.call(.object(["action": .string("color_catalog"), "id": .string(id)])) else {
            return recorded ?? id
        }
        let current = result["catalog"]["name"].string
        if result["renamed_from"].string != nil { return current ?? recorded ?? id }
        return recorded ?? current ?? id
    }
}
