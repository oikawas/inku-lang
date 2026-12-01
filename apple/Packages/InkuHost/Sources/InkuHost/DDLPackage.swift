import Foundation
import InkuCore

public struct ImportedMacroDefinition: Sendable, Equatable {
    public let definition: ExactJSON
    public let note: String
    public init(definition: ExactJSON, note: String) { self.definition = definition; self.note = note }

    /// The shared catalog reads definition JSON as a string, retaining UInt64 lexemes.
    public func canonicalCandidate(index: Int) -> ExactJSON {
        .object(["source_id": .string("imported:\(index)"), "definition_json": .string(definition.text),
                 "summary": .string(note)])
    }
}

/// A portable package is local to the next new work, never an installation.
public struct DDLPackageImport: Sendable, Equatable {
    public static let maximumBytes = 4 * 1024 * 1024
    public static let maximumPlugins = 64
    public let source: String
    public let sourceIsNull: Bool
    public let ddlSourceOrigin: String?
    public let language: String?
    public let plugins: [ImportedMacroDefinition]
    public let migratedEdits: Int?
    public let approximatedWords: [ExactJSON]
    public let approximatedDefinitionReferenceCount: Int
    public private(set) var names: [String] = []

    private init(source: String, sourceIsNull: Bool, ddlSourceOrigin: String?, language: String?, plugins: [ImportedMacroDefinition], migratedEdits: Int?, approximatedWords: [ExactJSON], approximatedDefinitionReferenceCount: Int, names: [String]) {
        self.source = source
        self.sourceIsNull = sourceIsNull
        self.ddlSourceOrigin = ddlSourceOrigin
        self.language = language
        self.plugins = plugins
        self.migratedEdits = migratedEdits
        self.approximatedWords = approximatedWords
        self.approximatedDefinitionReferenceCount = approximatedDefinitionReferenceCount
        self.names = names
    }


    public static func read(url: URL) throws -> Self {
        try Task.checkCancellation()
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        // One extra byte detects oversize files without loading an unbounded document.
        var bytes = Data()
        while bytes.count <= maximumBytes {
            try Task.checkCancellation()
            let count = min(65_536, maximumBytes + 1 - bytes.count)
            guard let chunk = try file.read(upToCount: count), !chunk.isEmpty else { break }
            bytes.append(chunk)
        }
        return try parse(bytes)
    }

    public static func parse(_ data: Data) throws -> Self {
        try parse(data, core: PluginWorkCore.call)
    }

    static func parse(_ data: Data, core: (ExactJSON) throws -> ExactJSON) throws -> Self {
        try Task.checkCancellation()
        guard data.count <= maximumBytes else { throw HostError("ddl_import_too_large") }
        guard let text = String(data: data, encoding: .utf8) else { throw HostError("ddl_import_invalid_utf8") }
        let result = try core(.object(["action": .string("ddl_import"), "text": .string(text)]))
        let sourceIsNull = result["ddl"] == .null
        guard sourceIsNull || result["ddl"].string != nil, let rows = result["plugins"].array,
              let names = result["names"].array, let words = result["approximated_words"].array,
              let count = result["approximated_definition_reference_count"].number.flatMap(Int.init) else {
            throw HostError("ddl_export_invalid")
        }
        let plugins = try rows.map { row -> ImportedMacroDefinition in
            guard row["definition"].object != nil else { throw HostError("ddl_export_invalid_plugin") }
            return ImportedMacroDefinition(definition: row["definition"], note: row["note"].string ?? "")
        }
        try Task.checkCancellation()
        return Self(source: result["ddl"].string ?? "", sourceIsNull: sourceIsNull,
                    ddlSourceOrigin: result["ddl_source_origin"].string, language: result["language"].string, plugins: plugins,
                    migratedEdits: result["migrated_edits"].number.flatMap(Int.init), approximatedWords: words,
                    approximatedDefinitionReferenceCount: count, names: names.compactMap(\.string))
    }


    public var canonicalCandidates: [ExactJSON] { plugins.enumerated().map { $0.element.canonicalCandidate(index: $0.offset) } }
    public func resolveCatalog(language: String) throws -> ExactJSON {
        let request: ExactJSON = .object(["maximum_entries": .integer(Self.maximumPlugins), "language": .string(language),
            "canonical": .array(canonicalCandidates), "legacy": .array([]), "bundled_packages": .array([])])
        let result = try ExactJSON(data: InkuCore.resolveMacroCatalog(request.data))
        guard result["schema"].string == "inku.macro-catalog-resolution.v1", result["error"] == .null else {
            throw HostError(result["error"].string ?? "macro_catalog_invalid")
        }
        return result
    }
}
