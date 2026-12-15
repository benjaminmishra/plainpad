import AppKit
import SwiftUI

/// Keeps the window title in sync with the open note's name.
/// SwiftUI's navigationTitle does not reliably set the title on macOS 12.
struct WindowTitle: NSViewRepresentable {
    let title: String

    func makeNSView(context: Context) -> NSView {
        NSView()
    }

    func updateNSView(_ view: NSView, context: Context) {
        // Not attached to a window yet on the first update; retry next runloop turn.
        DispatchQueue.main.async { view.window?.title = title }
    }
}
