import XCTest
@testable import PlainPadKit

final class WorkspaceStateTests: XCTestCase {
    /// The JSON contract is produced by Rust (core/src/ffi.rs) and consumed
    /// here; a rename on either side must fail this test, not the app.
    func testDecodesTheCoreStateShape() throws {
        let json = """
        {
          "tabs": [
            {"id": 1, "title": "note.txt", "label": "note.txt", "dirty": false, "path": "/tmp/note.txt"},
            {"id": 2, "title": "Untitled", "label": "Untitled *", "dirty": true, "path": null}
          ],
          "selected": 1,
          "error": null,
          "can_add_tab": true,
          "max_tabs": 10,
          "autosave_delay_ms": 400,
          "autosave_pending": true
        }
        """
        let state = try JSONDecoder().decode(WorkspaceState.self, from: Data(json.utf8))
        XCTAssertEqual(state.tabs.map(\.title), ["note.txt", "Untitled"])
        XCTAssertEqual(state.tabs[1].label, "Untitled *")
        XCTAssertEqual(state.tabs[1].dirty, true)
        XCTAssertNil(state.tabs[1].url)
        XCTAssertEqual(state.tabs[0].url?.path, "/tmp/note.txt")
        XCTAssertEqual(state.selected, 1)
        XCTAssertNil(state.error)
        XCTAssertTrue(state.canAddTab)
        XCTAssertEqual(state.maxTabs, 10)
        XCTAssertEqual(state.autosaveDelayMs, 400)
        XCTAssertTrue(state.autosavePending)
    }

    func testDecodesAnErrorState() throws {
        let json = """
        {"tabs": [{"id": 1, "title": "Untitled", "label": "Untitled", "dirty": false, "path": null}],
         "selected": 0, "error": "Could not read file.", "can_add_tab": false, "max_tabs": 10,
         "autosave_delay_ms": 400, "autosave_pending": false}
        """
        let state = try JSONDecoder().decode(WorkspaceState.self, from: Data(json.utf8))
        XCTAssertEqual(state.error, "Could not read file.")
        XCTAssertFalse(state.canAddTab)
        XCTAssertFalse(state.autosavePending)
    }

    @MainActor
    func testWorkspaceDefersAutosaveAndSyncsTextWithoutChromeChurn() throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("plainpad-swift-test-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let noteURL = tempDir.appendingPathComponent("sample.txt")
        try "initial".write(to: noteURL, atomically: true, encoding: .utf8)

        let defaults = UserDefaults(suiteName: "plainpad-test-\(UUID().uuidString)")!
        let workspace = Workspace(defaults: defaults)
        workspace.open(noteURL)
        XCTAssertEqual(workspace.text, "initial")
        let revBeforeEdit = workspace.textRevision

        workspace.edit("updated")
        XCTAssertEqual(workspace.text, "updated")
        XCTAssertEqual(workspace.textRevision, revBeforeEdit)
        XCTAssertEqual(workspace.selectedTab?.dirty, true)
        XCTAssertTrue(workspace.state.autosavePending)
        // Not written to disk synchronously on keystroke.
        XCTAssertEqual(try String(contentsOf: noteURL, encoding: .utf8), "initial")

        workspace.flushAutosave()
        XCTAssertEqual(workspace.selectedTab?.dirty, false)
        XCTAssertFalse(workspace.state.autosavePending)
        XCTAssertEqual(try String(contentsOf: noteURL, encoding: .utf8), "updated")
    }
}
