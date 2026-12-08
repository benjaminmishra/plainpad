import CPlainPadCore
import Foundation

/// NoteStorage backed by the Rust core in core/src/lib.rs.
/// The C declarations come from CPlainPadCore/include/plainpad_core.h.
public struct RustNoteStorage: NoteStorage {
    public init() {}

    public func defaultNoteURL() -> URL? {
        let buffer = pp_default_note_path()
        defer { release(buffer) }
        guard buffer.ok, let ptr = buffer.ptr else { return nil }
        let path = String(decoding: Data(bytes: ptr, count: buffer.len), as: UTF8.self)
        return URL(fileURLWithPath: path)
    }

    public func load(_ url: URL) throws -> String {
        let path = Array(url.path.utf8)
        let buffer = path.withUnsafeBufferPointer { pp_load_note($0.baseAddress, $0.count) }
        defer { release(buffer) }
        guard buffer.ok, let ptr = buffer.ptr else {
            throw NoteStorageError.loadFailed(url)
        }
        return String(decoding: Data(bytes: ptr, count: buffer.len), as: UTF8.self)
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

    public func resetDefaultNote() throws {
        guard pp_reset_default_note() else {
            throw NoteStorageError.missingDefaultPath
        }
    }

    private func release(_ buffer: PpBuffer) {
        guard buffer.ok else { return }
        pp_free(buffer.ptr, buffer.len)
    }
}
