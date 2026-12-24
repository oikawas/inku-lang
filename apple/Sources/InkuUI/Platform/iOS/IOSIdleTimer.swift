#if os(iOS)
import UIKit

/// The screen stays on while anything here needs it: a run, or the exhibit's music.
@MainActor
enum InkuIdleTimer {
    enum Holder { case run, exhibit }
    private static var holders: Set<Holder> = []

    static func hold(_ holder: Holder, _ on: Bool) {
        if on { holders.insert(holder) } else { holders.remove(holder) }
        UIApplication.shared.isIdleTimerDisabled = !holders.isEmpty
    }
}
#endif
