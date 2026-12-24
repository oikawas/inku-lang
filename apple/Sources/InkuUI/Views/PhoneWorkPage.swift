import InkuPersistence
import SwiftUI

/// Stands in for the iPhone's work page with the present viewer; the page itself has the same name and arguments.
@MainActor
struct PhoneWorkPage: View {
    let model: AppModel
    let work: SavedWork
    let runStatus: String
    var handoffPicture: CanvasPicture? = nil
    let onBack: () -> Void
    let onMove: (Int) -> Void
    let onInstructions: (String?) -> Void
    let onSeries: () -> Void
    let onShare: (SavedWork) -> Void
    let onBand: (PhoneRunBand) -> Void

    var body: some View {
        PhoneWorkViewer(model: model, work: work, isTrash: work.trashed, writingLocked: false, sharing: false,
                        runStatus: runStatus, onClose: onBack, onMove: onMove, onFirst: {}, onLast: {}, onBand: onBand,
                        onShare: onShare, onRefine: { _ in onSeries() }, onAction: { _, _ in },
                        onLineage: { _ in onSeries() }, onCreate: { _ in }, onDelete: { _, _ in },
                        handoffPicture: handoffPicture)
    }
}
