import Foundation

public enum NoteStorageError: LocalizedError {
    case missingDefaultPath
    case loadFailed(URL)
    case saveFailed(URL)

    public var errorDescription: String? {
        switch self {
        case .missingDefaultPath:
            return "The default note location is unavailable."
        case .loadFailed(let url):
            return "Could not read \(url.lastPathComponent)."
        case .saveFailed(let url):
            return "Could not save \(url.lastPathComponent)."
        }
    }
}

/// Persistence boundary for notes. The Rust core is the production
/// implementation; tests substitute an in-memory one.
public protocol NoteStorage {
    func defaultNoteURL() -> URL?
    func load(_ url: URL) throws -> String
    func save(_ text: String, to url: URL) throws
    func resetDefaultNote() throws
}
