import CPlainPadCore
import Foundation

/// NoteStorage backed by the Rust core in core/src/lib.rs.
/// The C declarations come from CPlainPadCore/include/plainpad_core.h.
public struct RustNoteStorage: NoteStorage {
    public init() {}

    public func defaultNoteURL() -> URL? {
        let buffer = pp_default_note_path()
        defer { release(buffer) }
        guard buffer.ok, let ptr = buffer.ptr,
              let path = String(data: Data(bytes: ptr, count: buffer.len), encoding: .utf8)
        else { return nil }
        return URL(fileURLWithPath: path)
    }

    public func loadIfExists(_ url: URL) throws -> String? {
        guard FileManager.default.fileExists(atPath: url.path) else { return nil }
        return try load(url)
    }

    public func load(_ url: URL) throws -> String {
        let path = Array(url.path.utf8)
        let buffer = path.withUnsafeBufferPointer { pp_load_note($0.baseAddress, $0.count) }
        defer { release(buffer) }
        guard buffer.ok, let ptr = buffer.ptr else {
            throw NoteStorageError.loadFailed(url)
        }
        guard let text = String(data: Data(bytes: ptr, count: buffer.len), encoding: .utf8) else {
            throw NoteStorageError.invalidEncoding(url)
        }
        return text
    }

    public func save(_ text: String, to url: URL) throws {
        let path = Array(url.path.utf8)
        let bytes = Array(text.utf8)
        let saved = path.withUnsafeBufferPointer { pathBuffer in
            bytes.withUnsafeBufferPointer { textBuffer in
                pp_save_note(pathBuffer.baseAddress, pathBuffer.count, textBuffer.baseAddress, textBuffer.count)
            }
        }
        guard saved else { throw NoteStorageError.saveFailed(url) }
    }

    private func release(_ buffer: PpBuffer) {
        guard buffer.ok else { return }
        pp_free(buffer.ptr, buffer.len)
    }
}
