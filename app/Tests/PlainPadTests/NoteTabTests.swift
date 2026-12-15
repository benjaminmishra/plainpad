import XCTest
@testable import PlainPadKit

@MainActor
final class NoteTabTests: XCTestCase {
    private let fileURL = URL(fileURLWithPath: "/tmp/plainpad/note.txt")

    func testDisplayNameUsesFileName() {
        let tab = NoteTab(text: "a", url: fileURL, storage: FakeNoteStorage())
        XCTAssertEqual(tab.displayName, "note.txt")
    }

    func testDisplayNameWithoutFileIsUntitled() {
        let tab = NoteTab(storage: FakeNoteStorage())
        XCTAssertEqual(tab.displayName, "Untitled")
    }

    func testAutosaveWritesBufferToItsFile() {
        let storage = FakeNoteStorage()
        let tab = NoteTab(text: "draft", url: fileURL, storage: storage)
        tab.text = "edited"
        tab.autosave()
        XCTAssertEqual(storage.files[fileURL], "edited")
    }

    func testAutosaveWithoutFileDoesNothing() {
        let storage = FakeNoteStorage()
        let tab = NoteTab(text: "draft", storage: storage)
        tab.text = "edited"
        tab.autosave()
        XCTAssertTrue(storage.savedTo.isEmpty)
    }

    func testSaveAsAssignsTheNewFile() {
        let storage = FakeNoteStorage()
        let tab = NoteTab(text: "draft", storage: storage)
        tab.save(to: fileURL)
        XCTAssertEqual(tab.url, fileURL)
        XCTAssertEqual(storage.files[fileURL], "draft")
    }

    func testSaveFailureSurfacesError() {
        let storage = FakeNoteStorage()
        storage.failOnSave = true
        let tab = NoteTab(text: "draft", url: fileURL, storage: storage)
        tab.autosave()
        XCTAssertNotNil(tab.errorMessage)
    }
}
