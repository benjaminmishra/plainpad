import XCTest
@testable import PlainPadKit

final class FakeNoteStorage: NoteStorage {
    var files: [URL: String]
    var defaultURL: URL?
    var failOnSave = false
    private(set) var savedTo: [URL] = []

    init(files: [URL: String] = [:], defaultURL: URL? = URL(fileURLWithPath: "/tmp/plainpad/default-note.txt")) {
        self.files = files
        self.defaultURL = defaultURL
    }

    func defaultNoteURL() -> URL? { defaultURL }

    func load(_ url: URL) throws -> String {
        guard let text = files[url] else { throw NoteStorageError.loadFailed(url) }
        return text
    }

    func save(_ text: String, to url: URL) throws {
        if failOnSave { throw NoteStorageError.saveFailed(url) }
        files[url] = text
        savedTo.append(url)
    }

    func resetDefaultNote() throws {
        guard let url = defaultURL else { throw NoteStorageError.missingDefaultPath }
        files[url] = ""
    }
}

@MainActor
final class NoteDocumentTests: XCTestCase {
    private var defaults: UserDefaults!
    private let suiteName = "plainpad-tests-\(UUID().uuidString)"
    private let defaultURL = URL(fileURLWithPath: "/tmp/plainpad/default-note.txt")

    override func setUp() async throws {
        defaults = UserDefaults(suiteName: suiteName)
    }

    override func tearDown() async throws {
        defaults.removePersistentDomain(forName: suiteName)
    }

    private func makeDocument(storage: FakeNoteStorage) -> NoteDocument {
        NoteDocument(storage: storage, defaults: defaults)
    }

    func testLoadsExistingDefaultNoteOnInit() {
        let storage = FakeNoteStorage(files: [defaultURL: "saved note"], defaultURL: defaultURL)
        let doc = makeDocument(storage: storage)
        XCTAssertEqual(doc.text, "saved note")
        XCTAssertEqual(doc.currentURL, defaultURL)
        XCTAssertEqual(doc.displayName, "default-note.txt")
    }

    func testCreatesEmptyDefaultNoteWhenMissing() {
        let storage = FakeNoteStorage(files: [:], defaultURL: defaultURL)
        let doc = makeDocument(storage: storage)
        XCTAssertEqual(doc.text, "")
        XCTAssertEqual(storage.files[defaultURL], "")
    }

    func testAutosaveWritesToCurrentURL() {
        let storage = FakeNoteStorage(files: [defaultURL: "old"], defaultURL: defaultURL)
        let doc = makeDocument(storage: storage)
        doc.text = "typed"
        doc.autosave()
        XCTAssertEqual(storage.files[defaultURL], "typed")
    }

    func testOpenLoadsFileAndUpdatesCurrentURL() {
        let other = URL(fileURLWithPath: "/tmp/plainpad/other.txt")
        let storage = FakeNoteStorage(files: [defaultURL: "a", other: "other content"], defaultURL: defaultURL)
        let doc = makeDocument(storage: storage)
        doc.open(other)
        XCTAssertEqual(doc.text, "other content")
        XCTAssertEqual(doc.currentURL, other)
        XCTAssertEqual(doc.displayName, "other.txt")
    }

    func testOpenFailureSurfacesErrorAndKeepsCurrentNote() {
        let storage = FakeNoteStorage(files: [defaultURL: "kept"], defaultURL: defaultURL)
        let doc = makeDocument(storage: storage)
        doc.open(URL(fileURLWithPath: "/tmp/plainpad/missing.txt"))
        XCTAssertEqual(doc.text, "kept")
        XCTAssertNotNil(doc.errorMessage)
    }

    func testSaveAsUpdatesCurrentURL() {
        let storage = FakeNoteStorage(files: [defaultURL: ""], defaultURL: defaultURL)
        let doc = makeDocument(storage: storage)
        doc.text = "content"
        let target = URL(fileURLWithPath: "/tmp/plainpad/saved-as.txt")
        doc.save(to: target)
        XCTAssertEqual(storage.files[target], "content")
        XCTAssertEqual(doc.currentURL, target)
    }

    func testNewDocumentResetsToDefaultNoteAndSavesEmptyText() {
        let other = URL(fileURLWithPath: "/tmp/plainpad/other.txt")
        let storage = FakeNoteStorage(files: [defaultURL: "default", other: "other"], defaultURL: defaultURL)
        let doc = makeDocument(storage: storage)
        doc.open(other)
        doc.newDocument()
        XCTAssertEqual(doc.text, "")
        XCTAssertEqual(doc.currentURL, defaultURL)
        XCTAssertEqual(storage.files[defaultURL], "")
        XCTAssertEqual(storage.files[other], "other")
    }

    func testSaveFailureSurfacesError() {
        let storage = FakeNoteStorage(files: [defaultURL: ""], defaultURL: defaultURL)
        let doc = makeDocument(storage: storage)
        storage.failOnSave = true
        doc.text = "unsaved"
        doc.autosave()
        XCTAssertNotNil(doc.errorMessage)
    }

    func testDisplayNameWithoutPathIsUntitled() {
        let storage = FakeNoteStorage(files: [:], defaultURL: nil)
        let doc = makeDocument(storage: storage)
        XCTAssertNil(doc.currentURL)
        XCTAssertEqual(doc.displayName, "Untitled")
    }

    func testThemePersistsAcrossDocuments() {
        let storage = FakeNoteStorage(defaultURL: defaultURL)
        let doc = makeDocument(storage: storage)
        XCTAssertEqual(doc.theme, .system)
        doc.theme = .dark
        let reopened = makeDocument(storage: storage)
        XCTAssertEqual(reopened.theme, .dark)
    }
}
