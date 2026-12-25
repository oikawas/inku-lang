import SwiftUI

/// Says that a change to saved works did not happen (Web `noticeHistoryMutationFailed`). The library, the history
/// strip and the lineage each hold one and hand it to their stars, marks and menus; where there is none (the iPhone),
/// a failure stays in `LibraryModel.errorText` as before.
@MainActor @Observable
final class LibraryChangeNotice {
    private(set) var reason: String?

    /// Makes the change and shows why it failed. The mark on screen is the saved one, so it is as it was.
    func change(_ library: LibraryModel, _ operation: (LibraryModel) async -> Void) async {
        if let failure = await library.failure(of: operation) { reason = failure }
    }
    func close() { reason = nil }
}

extension LibraryModel {
    /// The change, with its failure in the notice's window where there is one.
    func change(notice: LibraryChangeNotice?, _ operation: (LibraryModel) async -> Void) async {
        if let notice { await notice.change(self, operation) } else { await operation(self) }
    }
}

extension View {
    /// Shows the failures of `notice` over this view and hands it to the marks and menus inside.
    func libraryChangeNotice(_ notice: LibraryChangeNotice, display: DisplaySettings) -> some View {
        environment(notice)
            .alert(display.webCopy("historyMutationFailed", fallback: "作品を変更できませんでした"),
                   isPresented: Binding(get: { notice.reason != nil }, set: { if !$0 { notice.close() } }),
                   presenting: notice.reason) { _ in
                Button(display.webCopy("confirmOk", "OK")) { notice.close() }
            } message: { Text($0) }
    }
}
