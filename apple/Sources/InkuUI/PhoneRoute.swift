import InkuPersistence

/// A page over the iPhone's library.
enum PhoneRoute: Hashable {
    /// The work on view (`LibraryPreviewModel.work`), or the drawing that is about to become one.
    case work
    /// The instructions of the work on view, at a section's title or at their head.
    case instructions(section: String?)
    case series(key: String, workID: String)
    case saijiki
}

/// The pages in order. A back button and a swipe can both ask to close the same page; it closes once.
struct PhoneRoutePath: Equatable {
    private(set) var routes: [PhoneRoute] = []

    init(_ routes: [PhoneRoute] = []) { self.routes = routes }

    mutating func open(_ route: PhoneRoute) { if routes.last != route { routes.append(route) } }
    /// Closes the page and whatever it opened.
    mutating func close(_ route: PhoneRoute) {
        if let index = routes.lastIndex(of: route) { routes.removeSubrange(index...) }
    }
    /// A work opened from anywhere stands directly over the library.
    mutating func showWork() { routes = [.work] }
}

extension PhoneDrawState {
    /// Where the library's "作る" leads.
    enum MakeTarget { case guide, review, words, unavailable }

    var makeTarget: MakeTarget {
        switch self {
        case .noConnection, .keyMissing, .signIn, .modelUnavailable: .guide
        case .needsReview: .review
        case .drawing, .otherRun: .unavailable
        case .empty, .editing, .completedHere, .completedElsewhere, .stopped, .stoppedInBackground, .failed: .words
        }
    }
}

/// The lines under a picture of the iPhone's library: its words, "From a photo", or its first instruction.
struct PhoneTileTitle: Equatable {
    let text: String
    let isWords: Bool

    @MainActor init(_ work: SavedWork, fromPhoto: Bool, display: DisplaySettings) {
        if fromPhoto {
            text = display.label("写真から", "From a photo"); isWords = false
        } else {
            text = LibraryWorkPresentation.title(work, untitled: display.localized("無題"))
            isWords = !LibraryWorkPresentation.usesDDLTitle(work)
        }
    }

    /// What VoiceOver reads for a tile: how many works a series has, its star, then the words.
    @MainActor static func spoken(count: Int = 1, starred: Bool, _ texts: String?..., display: DisplaySettings) -> String {
        ([count > 1 ? display.label("\(count) 枚", "\(count) works") : nil, starred ? display.label("スター", "Star") : nil] + texts)
            .compactMap { $0 }.joined(separator: display.label("、", ", "))
    }
}
