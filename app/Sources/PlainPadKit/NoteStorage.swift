import Foundation

public enum NoteStorageError: LocalizedError {
    case loadFailed(URL)
    case saveFailed(URL)
    case invalidEncoding(URL)

    public var errorDescription: String? {
        switch self {
        case .loadFailed(let url):
            return "Could not read \(url.lastPathComponent)."
        case .saveFailed(let url):
            return "Could not save \(url.lastPathComponent)."
        case .invalidEncoding(let url):
            return "\(url.lastPathComponent) is not valid UTF-8 text."
        }
    }
}

/// Persistence boundary for notes. The Rust core is the production
/// implementation; tests substitute an in-memory one.
public protocol NoteStorage {
    func defaultNoteURL() -> URL?
    /// Returns nil when the file does not exist; throws when it exists but
    /// cannot be read, so callers never confuse "missing" with "unreadable".
    func loadIfExists(_ url: URL) throws -> String?
    func load(_ url: URL) throws -> String
    func save(_ text: String, to url: URL) throws
}
