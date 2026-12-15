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

    func testStartsWithEmptyBufferWhenDefaultNoteIsMissing() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        XCTAssertEqual(workspace.selectedTab?.text, "")
        XCTAssertEqual(workspace.selectedTab?.url, defaultURL)
        XCTAssertNil(storage.files[defaultURL])
    }

    func testUnreadableDefaultNoteIsNotOverwritten() {
        let storage = FakeNoteStorage(files: [defaultURL: "protected"], defaultURL: defaultURL)
        storage.failOnLoad = true
        let workspace = makeWorkspace(storage: storage)
        XCTAssertEqual(workspace.selectedTab?.text, "")
        XCTAssertNil(workspace.selectedTab?.url)
        XCTAssertEqual(storage.files[defaultURL], "protected")
        XCTAssertNotNil(workspace.errorMessage)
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
        let first = workspace.open(otherURL)
        _ = workspace.newTab()
        let again = workspace.open(otherURL)
        XCTAssertEqual(workspace.tabs.count, 3)
        XCTAssertEqual(again?.id, first?.id)
        XCTAssertEqual(workspace.selectedTab?.id, first?.id)
    }

    func testAutosaveWritesSelectedTabText() {
        let storage = FakeNoteStorage(files: [defaultURL: "old"], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        workspace.selectedTab?.text = "typed"
        workspace.autosaveSelectedTab()
        XCTAssertEqual(storage.files[defaultURL], "typed")
        XCTAssertEqual(workspace.selectedTab?.hasUnsavedChanges, false)
    }

    func testAutosaveOfUntitledTabDoesNothing() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        let tab = workspace.newTab()!
        tab.text = "draft"
        workspace.autosaveSelectedTab()
        XCTAssertTrue(storage.savedTo.isEmpty)
    }

    func testSaveAsUpdatesTheTabFile() {
        let storage = FakeNoteStorage(files: [defaultURL: ""], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        let tab = workspace.selectedTab!
        tab.text = "content"
        let target = URL(fileURLWithPath: "/tmp/plainpad/saved-as.txt")
        workspace.save(tab, to: target)
        XCTAssertEqual(storage.files[target], "content")
        XCTAssertEqual(tab.url, target)
    }

    func testSaveFailureSurfacesError() {
        let storage = FakeNoteStorage(files: [defaultURL: ""], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        storage.failOnSave = true
        workspace.selectedTab?.text = "unsaved"
        workspace.autosaveSelectedTab()
        XCTAssertNotNil(workspace.errorMessage)
        XCTAssertEqual(workspace.selectedTab?.hasUnsavedChanges, true)
    }

    func testSaveAsRefusesAFileOpenInAnotherTab() {
        let storage = FakeNoteStorage(files: [defaultURL: "default"], defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        let second = workspace.newTab()!
        second.text = "second"
        workspace.save(second, to: defaultURL)
        XCTAssertNil(second.url)
        XCTAssertEqual(storage.files[defaultURL], "default")
        XCTAssertNotNil(workspace.errorMessage)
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

    func testSelectTabByNumber() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let workspace = makeWorkspace(storage: storage)
        let first = workspace.selectedTab!
        _ = workspace.newTab()
        workspace.selectTab(number: 1)
        XCTAssertEqual(workspace.selectedTab?.id, first.id)
        workspace.selectTab(number: 99)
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
