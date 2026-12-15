import AppKit

/// Receives file-open events from Finder and the command line, which can
/// arrive before the SwiftUI scene has appeared. The pending URL is delivered
/// as soon as the view installs its handler.
final class AppDelegate: NSObject, NSApplicationDelegate {
    var onOpenFile: ((URL) -> Void)? {
        didSet { deliverPendingFile() }
    }

    private var pendingFile: URL?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)

        // Ignore macOS-injected arguments such as -psn_0_12345.
        if let argument = CommandLine.arguments.dropFirst().first, !argument.hasPrefix("-") {
            openFile(URL(fileURLWithPath: argument))
        }
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        urls.forEach(openFile)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }

    private func openFile(_ url: URL) {
        if let onOpenFile {
            onOpenFile(url)
        } else {
            pendingFile = url
        }
    }

    private func deliverPendingFile() {
        guard let pendingFile, let onOpenFile else { return }
        self.pendingFile = nil
        onOpenFile(pendingFile)
    }
}
