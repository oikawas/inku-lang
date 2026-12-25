#if os(iOS)
import SwiftUI
import UIKit

/// The fingers over the iPad's canvas while things are moved: one pulls a thing or moves the paper, a second takes the
/// pull back and zooms. Nothing is lit before it is pressed.
struct GrabPointerSurface: UIViewRepresentable {
    let pointer: GrabPointer
    let cursor: GrabPointer.Cursor
    let takesKeys: Bool
    let onPinch: (CGFloat) -> Void

    func makeUIView(context: Context) -> GrabPointerView { GrabPointerView() }
    func updateUIView(_ view: GrabPointerView, context: Context) {
        view.pointer = pointer
        view.onPinch = onPinch
    }
    static func dismantleUIView(_ view: GrabPointerView, coordinator: ()) {
        view.pointer?.stop()
        view.pointer = nil
    }
}

@MainActor final class GrabPointerView: UIView {
    var pointer: GrabPointer?
    var onPinch: ((CGFloat) -> Void)?
    private var fingers = Set<UITouch>()
    /// The finger that pulls; none once a second came down, until all are gone.
    private var first: UITouch?

    init() {
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched))
        pinch.delaysTouchesEnded = false
        addGestureRecognizer(pinch)
    }
    required init?(coder: NSCoder) { nil }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches {
            if fingers.isEmpty {
                first = touch
                pointer?.down(at: touch.location(in: self))
            } else if first != nil {
                first = nil
                pointer?.up(cancelled: true)
            }
            fingers.insert(touch)
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        if let first, touches.contains(first) { pointer?.move(to: first.location(in: self)) }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) { lifted(touches, cancelled: false) }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) { lifted(touches, cancelled: true) }

    private func lifted(_ touches: Set<UITouch>, cancelled: Bool) {
        fingers.subtract(touches)
        guard let first, touches.contains(first) else { return }
        self.first = nil
        pointer?.up(cancelled: cancelled)
    }

    @objc private func pinched(_ pinch: UIPinchGestureRecognizer) {
        if pinch.state == .changed, pointer?.isPressed != true { onPinch?(pinch.scale) }
        pinch.scale = 1
    }
}
#endif
