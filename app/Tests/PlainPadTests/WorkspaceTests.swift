import XCTest
@testable import PlainPadKit

@MainActor
final class WorkspaceTests: XCTestCase {
    private var defaults: UserDefaults!
    private let suiteName = "plainpad-workspace-tests-\(UUID().uuidString)"
    private let defaultURL = URL(fileURLWithPath: "/tmp/plainpad/default-note.txt")
    private let otherURL = URL(fileURLWithPath: "/tmp/plainpad/other.txt")

    override func setUp() async throws {
        defaults = UserDefaults(suiteName: suiteName)
    }

    override func tearDown() async throws {
        defaults.removePersistentDomain(forName: suiteName)
    }

    private func makeWorkspace(storage: FakeNoteStorage) -> Workspace {
        Workspace(storage: storage, defaults: defaults)
    }

    func testStartsWithDefaultNoteTab() {
        let storage = FakeNoteStorage(files: [defaultURL: "saved note"], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        XCTAssertEqual(workspace.tabs.count, 1)
        XCTAssertEqual(workspace.selectedTab?.text, "saved note")
        XCTAssertEqual(workspace.selectedTab?.url, defaultURL)
    }

    func testCreatesEmptyDefaultNoteWhenMissing() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        XCTAssertEqual(workspace.selectedTab?.text, "")
        XCTAssertEqual(storage.files[defaultURL], "")
    }

    func testNewTabCreatesAnEmptyBufferAndSelectsIt() {
        let storage = FakeNoteStorage(files: [defaultURL: "saved"], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        let tab = workspace.newTab()
        XCTAssertNotNil(tab)
        XCTAssertEqual(workspace.tabs.count, 2)
        XCTAssertEqual(workspace.selectedTab?.id, tab?.id)
        XCTAssertEqual(workspace.selectedTab?.text, "")
        XCTAssertNil(workspace.selectedTab?.url)
    }

    func testAtMostTenTabsAreAllowed() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        for _ in 1..<Workspace.maxTabs { XCTAssertNotNil(workspace.newTab()) }
        XCTAssertEqual(workspace.tabs.count, Workspace.maxTabs)
        XCTAssertNil(workspace.newTab())
        XCTAssertEqual(workspace.tabs.count, Workspace.maxTabs)
        XCTAssertNotNil(workspace.errorMessage)
    }

    func testOpenTxtFileAddsATabWithItsContent() {
        let storage = FakeNoteStorage(files: [defaultURL: "", otherURL: "hello txt"], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        let tab = workspace.open(otherURL)
        XCTAssertEqual(tab?.text, "hello txt")
        XCTAssertEqual(tab?.url, otherURL)
        XCTAssertEqual(workspace.tabs.count, 2)
        XCTAssertEqual(workspace.selectedTab?.id, tab?.id)
    }

    func testOpeningTheSameFileSelectsTheExistingTab() {
        let storage = FakeNoteStorage(files: [defaultURL: "", otherURL: "hello"], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        _ = workspace.open(otherURL)
        _ = workspace.open(otherURL)
        XCTAssertEqual(workspace.tabs.count, 2)
    }

    func testOpeningBeyondTheLimitFails() {
        let extra = URL(fileURLWithPath: "/tmp/plainpad/extra.txt")
        let storage = FakeNoteStorage(files: [defaultURL: "", extra: "extra"], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        for _ in 1..<Workspace.maxTabs { _ = workspace.newTab() }
        XCTAssertNil(workspace.open(extra))
        XCTAssertNotNil(workspace.errorMessage)
    }

    func testOpenFailureSurfacesError() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        XCTAssertNil(workspace.open(URL(fileURLWithPath: "/tmp/plainpad/missing.txt")))
        XCTAssertNotNil(workspace.errorMessage)
    }

    func testTabsKeepIndependentBuffers() {
        let storage = FakeNoteStorage(files: [defaultURL: "first"], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        let first = workspace.selectedTab!
        let second = workspace.newTab()!
        second.text = "second buffer"
        workspace.select(first)
        XCTAssertEqual(workspace.selectedTab?.text, "first")
        workspace.select(second)
        XCTAssertEqual(workspace.selectedTab?.text, "second buffer")
    }

    func testClosingATabSelectsANeighbor() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        let first = workspace.selectedTab!
        let second = workspace.newTab()!
        let third = workspace.newTab()!
        XCTAssertEqual(workspace.selectedTab?.id, third.id)
        workspace.close(third)
        XCTAssertEqual(workspace.selectedTab?.id, second.id)
        workspace.close(second)
        XCTAssertEqual(workspace.selectedTab?.id, first.id)
    }

    func testClosingTheLastTabOpensAFreshBuffer() {
        let storage = FakeNoteStorage(files: [defaultURL: "content"], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        workspace.close(workspace.selectedTab!)
        XCTAssertEqual(workspace.tabs.count, 1)
        XCTAssertEqual(workspace.selectedTab?.text, "")
    }

    func testSelectTabByIndex() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        let first = workspace.selectedTab!
        _ = workspace.newTab()
        workspace.selectTab(at: 0)
        XCTAssertEqual(workspace.selectedTab?.id, first.id)
    }

    func testThemePersistsAcrossWorkspaces() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        XCTAssertEqual(workspace.theme, .system)
        workspace.theme = .dark
        let reopened = makeWorkspace(storage: storage)
        XCTAssertEqual(reopened.theme, .dark)
    }
}
