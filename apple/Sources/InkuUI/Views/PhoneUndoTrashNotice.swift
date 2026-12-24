import SwiftUI

/// The works one press moved to the trash, for `PhoneUndoTrashNotice`.
struct PhoneTrashedWorks: Equatable, Identifiable {
    let id = UUID()
    let ids: [String]

    /// nil when they could not be moved.
    @MainActor static func trash(_ ids: [String], in model: AppModel) async -> PhoneTrashedWorks? {
        guard let first = ids.first else { return nil }
        await model.library.trash(ids: ids)
        guard let database = try? model.auxiliaryDatabase(), (try? await database.work(id: first))?.trashed == true else { return nil }
        return PhoneTrashedWorks(ids: ids)
    }

    @MainActor func restore(in model: AppModel) async { await model.library.restore(ids: ids) }
}

/// The iPhone's line after moving works to the trash: how many, and "undo", for about five seconds.
@MainActor
struct PhoneUndoTrashNotice: View {
    let model: AppModel
    @Binding var trashed: PhoneTrashedWorks?
    private var display: DisplaySettings { model.display }

    var body: some View {
        if let works = trashed {
            HStack(spacing: 12) {
                Text(display.label("\(works.ids.count) 枚をごみ箱へ移した", works.ids.count == 1 ? "Moved 1 work to the trash" : "Moved \(works.ids.count) works to the trash"))
                    .frame(maxWidth: .infinity, alignment: .leading)
                Button(display.label("元に戻す", "Undo")) {
                    trashed = nil
                    Task { await works.restore(in: model) }
                }
                .buttonStyle(.borderless).fontWeight(.semibold).frame(minHeight: 44)
                .disabled(model.library.mutating)
            }
            .inkuFont(13).padding(.horizontal, 16)
            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12))
            .padding(.horizontal, 12).padding(.bottom, 8)
            .task(id: works.id) {
                try? await Task.sleep(for: .seconds(5))
                if !Task.isCancelled, trashed?.id == works.id { trashed = nil }
            }
        }
    }
}
