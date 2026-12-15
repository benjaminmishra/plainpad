import AppKit
import Combine
import Foundation

/// Owns the set of open tabs, which one is selected, and the app-wide theme.
/// At most `maxTabs` buffers are open at a time, and there is always at least
/// one tab.
@MainActor
public final class Workspace: ObservableObject {
    public static let maxTabs = 10
    public static let themePreferenceKey = "theme_preference"

    @Published public private(set) var tabs: [NoteTab] = []
    @Published public private(set) var selectedTabID: NoteTab.ID?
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
        openDefaultNote()
    }

    public var selectedTab: NoteTab? {
        tabs.first { $0.id == selectedTabID }
    }

    public var canAddTab: Bool {
        tabs.count < Self.maxTabs
    }

    @discardableResult
    public func newTab() -> NoteTab? {
        guard canAddTab else {
            errorMessage = Self.limitMessage
            return nil
        }
        let tab = NoteTab(storage: storage)
        append(tab)
        return tab
    }

    /// Opens a file in a new tab, or selects its tab when already open.
    @discardableResult
    public func open(_ url: URL) -> NoteTab? {
        if let existing = tabs.first(where: { $0.url == url }) {
            select(existing)
            return existing
        }
        guard canAddTab else {
            errorMessage = Self.limitMessage
            return nil
        }
        do {
            let text = try storage.load(url)
            let tab = NoteTab(text: text, url: url, storage: storage)
            append(tab)
            return tab
        } catch {
            errorMessage = error.localizedDescription
            return nil
        }
    }

    public func close(_ tab: NoteTab) {
        guard let index = tabs.firstIndex(where: { $0.id == tab.id }) else { return }
        let wasSelected = selectedTabID == tab.id
        tabs.remove(at: index)

        if tabs.isEmpty {
            openFreshBuffer()
        } else if wasSelected {
            selectedTabID = tabs[min(index, tabs.count - 1)].id
        }
    }

    public func select(_ tab: NoteTab) {
        guard tabs.contains(where: { $0.id == tab.id }) else { return }
        selectedTabID = tab.id
    }

    public func selectTab(at index: Int) {
        guard tabs.indices.contains(index) else { return }
        selectedTabID = tabs[index].id
    }

    public func selectNextTab() {
        guard let current = tabs.firstIndex(where: { $0.id == selectedTabID }) else { return }
        selectedTabID = tabs[(current + 1) % tabs.count].id
    }

    public func selectPreviousTab() {
        guard let current = tabs.firstIndex(where: { $0.id == selectedTabID }) else { return }
        selectedTabID = tabs[(current - 1 + tabs.count) % tabs.count].id
    }

    public func autosaveSelectedTab() {
        selectedTab?.autosave()
    }

    public func applyThemeToApplication() {
        guard let app = NSApp else { return }
        app.appearance = theme.appearance
    }

    private static var limitMessage: String {
        "You can have at most \(maxTabs) tabs open. Close one first."
    }

    private func append(_ tab: NoteTab) {
        tabs.append(tab)
        selectedTabID = tab.id
    }

    private func openDefaultNote() {
        guard let url = storage.defaultNoteURL() else {
            openFreshBuffer()
            return
        }
        let text: String
        do {
            text = try storage.load(url)
        } catch {
            try? storage.resetDefaultNote()
            text = ""
        }
        let tab = NoteTab(text: text, url: url, storage: storage)
        tabs = [tab]
        selectedTabID = tab.id
    }

    private func openFreshBuffer() {
        let tab = NoteTab(storage: storage)
        tabs = [tab]
        selectedTabID = tab.id
    }
}
