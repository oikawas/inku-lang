import InkuPersistence

extension AppModel {
    /// The author opens a work: the strip, the arrows, the Library, the lineage and a work's menu all come here, and
    /// what must be settled before the work on screen is left belongs here. `selectWork` itself only shows the work;
    /// the start of the app, the iPhone and the end of a drawing use it directly.
    ///
    /// `leaving` runs just before the work is shown (back from the batch's pictures, for one), `then` once it is on
    /// screen. Neither runs when the work is not opened;
    /// `then` has no default, so that a trailing closure is always `then`. Returns whether this work is the one on screen.
    @discardableResult
    func openWorkForAuthor(_ work: SavedWork, leaving: () -> Void = {}, then: () async -> Void) async -> Bool {
        guard !isBrowsingLocked else { return false }
        leaving()
        await selectWork(work)
        guard selectedWorkID == work.id else { return false }
        await then()
        return true
    }
}
