import AppKit
import Combine
import Foundation

/// One tab: an in-memory text buffer, the file it is backed by (if any), and
/// autosave behavior. All file access goes through NoteStorage.
@MainActor
public final class NoteTab: ObservableObject, Identifiable {
    public let id = UUID()

    @Published public var text: String
    @Published public private(set) var url: URL?
    @Published public var errorMessage: String?

    private let storage: NoteStorage

    public init(text: String = "", url: URL? = nil, storage: NoteStorage = RustNoteStorage()) {
        self.text = text
        self.url = url
        self.storage = storage
    }

    public var displayName: String {
        url?.lastPathComponent ?? "Untitled"
    }

    /// Writes the buffer back to its file. Untitled buffers are skipped until
    /// they are saved somewhere.
    public func autosave() {
        guard let url else { return }
        save(to: url)
    }

    public func save(to url: URL) {
        do {
            try storage.save(text, to: url)
            self.url = url
            errorMessage = nil
        } catch {
            errorMessage = error.localizedDescription
        }
    }
}
