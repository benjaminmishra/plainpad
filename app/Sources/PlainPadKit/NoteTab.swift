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

    public init(text: String = "", url: URL? = nil) {
        self.text = text
        self.url = url
    }

    public var displayName: String {
        url?.lastPathComponent ?? "Untitled"
    }

    /// True for an untitled buffer with text that closing would discard.
    public var hasUnsavedChanges: Bool {
        url == nil && !text.isEmpty
    }
}
