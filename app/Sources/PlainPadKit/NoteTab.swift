import Combine
import Foundation

/// One tab: an in-memory text buffer and the file it belongs to.
/// Persistence is owned by Workspace, so every tab is saved through one path
/// and reports failures through one error channel.
@MainActor
public final class NoteTab: ObservableObject, Identifiable {
    public let id = UUID()

    @Published public var text: String
    @Published public internal(set) var url: URL?

    /// The text as last written to disk; drives unsaved-change detection.
    private var savedText: String

    public init(text: String = "", url: URL? = nil) {
        self.text = text
        self.url = url
        self.savedText = text
    }

    public var displayName: String {
        url?.lastPathComponent ?? "Untitled"
    }

    /// True when closing would lose text: never-saved buffers and buffers
    /// whose last save failed.
    public var hasUnsavedChanges: Bool {
        text != savedText
    }

    public func markSaved() {
        savedText = text
    }
}
