import AppKit

/// Receives file-open events from Finder and the command line, which can
/// arrive before the SwiftUI scene has appeared. Pending URLs are delivered
/// in order as soon as the view installs its handler.
final class AppDelegate: NSObject, NSApplicationDelegate {
    var onOpenFile: ((URL) -> Void)? {
        didSet { deliverPendingFiles() }
    }

    /// Asked before quitting; returns false to cancel.
    var shouldTerminate: (() -> Bool)?

    /// Called when the app loses focus so pending autosaves flush promptly.
    var onResignActive: (() -> Void)?

    private var pendingFiles: [URL] = []

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)

        // Ignore macOS-injected arguments such as -psn_0_12345.
        for argument in CommandLine.arguments.dropFirst() where !argument.hasPrefix("-") {
            openFile(URL(fileURLWithPath: argument))
        }
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        urls.forEach(openFile)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }

    func applicationWillResignActive(_ notification: Notification) {
        onResignActive?()
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let shouldTerminate else { return .terminateNow }
        return shouldTerminate() ? .terminateNow : .terminateCancel
    }

    private func openFile(_ url: URL) {
        if let onOpenFile {
            onOpenFile(url)
        } else {
            pendingFiles.append(url)
        }
    }

    private func deliverPendingFiles() {
        guard let onOpenFile else { return }
        let files = pendingFiles
        pendingFiles = []
        files.forEach(onOpenFile)
    }
}
