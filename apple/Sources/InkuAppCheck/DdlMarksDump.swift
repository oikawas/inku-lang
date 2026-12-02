import Foundation
import InkuHost
import InkuPersistence
import InkuUI

private struct DumpMark: Encodable {
    let start: Int
    let length: Int
    let style: String
}
private struct DumpWork: Encodable {
    let id: String
    let marks: [DumpMark]
}

@MainActor
func dumpDdlMarks(databaseURL: URL, outputURL: URL) async throws {
    guard databaseURL.lastPathComponent == "ddl-marks-copy.sqlite",
          FileManager.default.fileExists(atPath: databaseURL.path),
          !FileManager.default.fileExists(atPath: outputURL.path) else {
        throw CheckFailure.message("Expected disposable ddl-marks-copy.sqlite and fresh output")
    }
    let app = AppModel(databaseURL: databaseURL, transport: DdlMarksNoProvider())
    await app.initialize()
    guard !app.saijiki.isEmpty else { throw CheckFailure.message("Saijiki did not load") }
    let database = try InkuDatabase(url: databaseURL)
    var rows: [DumpWork] = []
    var offset = 0
    while true {
        let works = try await database.list(limit: 1000, offset: offset)
        if works.isEmpty { break }
        for work in works {
            let marks = DdlHighlightProbe.marks(work.ddl ?? "", saijiki: app.saijiki).map {
                DumpMark(start: $0.range.location, length: $0.range.length, style: $0.style)
            }
            rows.append(DumpWork(id: work.id, marks: marks))
        }
        offset += works.count
    }
    rows.sort { $0.id < $1.id }
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys]
    try encoder.encode(rows).write(to: outputURL, options: .withoutOverwriting)
    print("DDL marks: \(rows.count) works")
}

private actor DdlMarksNoProvider: ProviderTransport {
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        throw HostError("ddl_marks_dump_must_not_call_provider")
    }
}
