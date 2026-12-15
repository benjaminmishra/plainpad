import XCTest
@testable import PlainPadKit

@MainActor
final class NoteTabTests: XCTestCase {
    private let fileURL = URL(fileURLWithPath: "/tmp/plainpad/note.txt")

    func testDisplayNameUsesFileName() {
        let tab = NoteTab(text: "a", url: fileURL)
        XCTAssertEqual(tab.displayName, "note.txt")
    }

    func testDisplayNameWithoutFileIsUntitled() {
        let tab = NoteTab()
        XCTAssertEqual(tab.displayName, "Untitled")
    }

    func testUntitledBufferWithTextHasUnsavedChanges() {
        XCTAssertTrue(NoteTab(text: "draft").hasUnsavedChanges)
    }

    func testSavedOrEmptyBufferHasNoUnsavedChanges() {
        XCTAssertFalse(NoteTab(text: "draft", url: fileURL).hasUnsavedChanges)
        XCTAssertFalse(NoteTab().hasUnsavedChanges)
    }
}
