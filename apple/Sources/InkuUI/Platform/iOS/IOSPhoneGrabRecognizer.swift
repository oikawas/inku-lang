#if os(iOS)
import SwiftUI
import UIKit

/// A long press and the finger's way after it, as one gesture. The page's own gestures go on beside it.
struct PhoneGrabRecognizer: UIGestureRecognizerRepresentable {
    let enabled: Bool
    let onTouch: (PhoneGrabTouch) -> Void

    final class Coordinator: NSObject, UIGestureRecognizerDelegate {
        func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer,
                               shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }
    }

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Coordinator { Coordinator() }

    func makeUIGestureRecognizer(context: Context) -> UILongPressGestureRecognizer {
        let recognizer = UILongPressGestureRecognizer()
        recognizer.delegate = context.coordinator
        recognizer.isEnabled = enabled
        return recognizer
    }

    func updateUIGestureRecognizer(_ recognizer: UILongPressGestureRecognizer, context: Context) {
        // Turning a recognizer off ends the hold under way.
        if recognizer.isEnabled != enabled { recognizer.isEnabled = enabled }
    }

    func handleUIGestureRecognizerAction(_ recognizer: UILongPressGestureRecognizer, context: Context) {
        let point = context.converter.localLocation
        switch recognizer.state {
        case .began: onTouch(.began(point))
        case .changed: onTouch(.moved(point))
        case .ended: onTouch(.ended)
        case .cancelled, .failed: onTouch(.cancelled)
        default: break
        }
    }
}
#endif
