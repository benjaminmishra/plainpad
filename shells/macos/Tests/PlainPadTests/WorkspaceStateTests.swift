import XCTest
@testable import PlainPadKit

final class WorkspaceStateTests: XCTestCase {
    /// The JSON contract is produced by Rust (core/src/lib.rs) and consumed
    /// here; a rename on either side must fail this test, not the app.
    func testDecodesTheCoreStateShape() throws {
        let json = """
        {
          "tabs": [
            {"id": 1, "title": "note.txt", "label": "note.txt", "dirty": false, "path": "/tmp/note.txt"},
            {"id": 2, "title": "Untitled", "label": "Untitled *", "dirty": true, "path": null}
          ],
          "selected": 1,
          "text": "hello",
          "error": null,
          "can_add_tab": true,
          "max_tabs": 10
        }
        """
        let state = try JSONDecoder().decode(WorkspaceState.self, from: Data(json.utf8))
        XCTAssertEqual(state.tabs.map(\.title), ["note.txt", "Untitled"])
        XCTAssertEqual(state.tabs[1].label, "Untitled *")
        XCTAssertEqual(state.tabs[1].dirty, true)
        XCTAssertNil(state.tabs[1].url)
        XCTAssertEqual(state.tabs[0].url?.path, "/tmp/note.txt")
        XCTAssertEqual(state.selected, 1)
        XCTAssertEqual(state.text, "hello")
        XCTAssertNil(state.error)
        XCTAssertTrue(state.canAddTab)
    }

    func testDecodesAnErrorState() throws {
        let json = """
        {"tabs": [{"id": 1, "title": "Untitled", "label": "Untitled", "dirty": false, "path": null}],
         "selected": 0, "text": "", "error": "Could not read file.", "can_add_tab": false, "max_tabs": 10}
        """
        let state = try JSONDecoder().decode(WorkspaceState.self, from: Data(json.utf8))
        XCTAssertEqual(state.error, "Could not read file.")
        XCTAssertFalse(state.canAddTab)
    }
}
