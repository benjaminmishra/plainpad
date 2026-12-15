import Foundation
@testable import PlainPadKit

/// In-memory NoteStorage so tests never touch the Rust core or the disk.
final class FakeNoteStorage: NoteStorage {
    var files: [URL: String]
    var defaultURL: URL?
    var failOnSave = false
    var failOnLoad = false
    private(set) var savedTo: [URL] = []

    init(files: [URL: String] = [:], defaultURL: URL? = URL(fileURLWithPath: "/tmp/plainpad/default-note.txt")) {
        self.files = files
        self.defaultURL = defaultURL
    }

    func defaultNoteURL() -> URL? { defaultURL }

    func loadIfExists(_ url: URL) throws -> String? {
        if failOnLoad { throw NoteStorageError.loadFailed(url) }
        return files[url]
    }

    func load(_ url: URL) throws -> String {
        if failOnLoad { throw NoteStorageError.loadFailed(url) }
        guard let text = files[url] else { throw NoteStorageError.loadFailed(url) }
        return text
    }

    func save(_ text: String, to url: URL) throws {
        if failOnSave { throw NoteStorageError.saveFailed(url) }
        files[url] = text
        savedTo.append(url)
    }
}
