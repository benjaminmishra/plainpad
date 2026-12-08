import AppKit
import Combine
import Foundation

/// The single open note: its text, where it lives, and the appearance choice.
/// All file access goes through NoteStorage, so this class is testable
/// without the Rust core or a UI.
@MainActor
public final class NoteDocument: ObservableObject {
    public static let themePreferenceKey = "theme_preference"

    @Published public var text: String = ""
    @Published public private(set) var currentURL: URL?
    @Published public var errorMessage: String?
    @Published public var theme: ThemeMode {
        didSet {
            defaults.set(theme.rawValue, forKey: Self.themePreferenceKey)
            applyThemeToApplication()
        }
    }

    private let storage: NoteStorage
    private let defaults: UserDefaults

    public init(storage: NoteStorage = RustNoteStorage(), defaults: UserDefaults = .standard) {
        self.storage = storage
        self.defaults = defaults
        self.theme = ThemeMode(storedValue: defaults.integer(forKey: Self.themePreferenceKey))
        self.currentURL = storage.defaultNoteURL()
        loadInitialNote()
    }

    public var displayName: String {
        currentURL?.lastPathComponent ?? "Untitled"
    }

    public func open(_ url: URL) {
        do {
            text = try storage.load(url)
            currentURL = url
            errorMessage = nil
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func autosave() {
        guard let url = currentURL else { return }
        save(to: url)
    }

    public func save(to url: URL) {
        do {
            try storage.save(text, to: url)
            currentURL = url
            errorMessage = nil
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func newDocument() {
        guard let url = storage.defaultNoteURL() else {
            errorMessage = NoteStorageError.missingDefaultPath.localizedDescription
            return
        }
        currentURL = url
        text = ""
        save(to: url)
    }

    public func applyThemeToApplication() {
        guard let app = NSApp else { return }
        app.appearance = theme.appearance
    }

    private func loadInitialNote() {
        guard let url = currentURL else {
            text = ""
            return
        }
        do {
            text = try storage.load(url)
        } catch {
            // First launch: the default note does not exist yet.
            try? storage.resetDefaultNote()
            text = ""
        }
    }
}
