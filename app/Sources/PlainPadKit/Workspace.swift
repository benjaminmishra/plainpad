import Combine
import Foundation

/// Owns the set of open tabs, which one is selected, the app-wide theme and
/// all note persistence. At most `maxTabs` buffers are open at a time, and
/// there is always at least one tab.
@MainActor
public final class Workspace: ObservableObject {
    public static let maxTabs = 10
    public static let themePreferenceKey = "theme_preference"

    @Published public private(set) var tabs: [NoteTab] = []
    @Published public private(set) var selectedTabID: NoteTab.ID?
    @Published public private(set) var errorMessage: String?
    @Published public var theme: ThemeMode {
        didSet {
            defaults.set(theme.rawValue, forKey: Self.themePreferenceKey)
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
        let tab = NoteTab()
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
            let tab = NoteTab(text: try storage.load(url), url: url)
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
            replaceTabs(with: NoteTab())
        } else if wasSelected {
            selectedTabID = tabs[min(index, tabs.count - 1)].id
        }
    }

    public func select(_ tab: NoteTab) {
        guard tabs.contains(where: { $0.id == tab.id }) else { return }
        selectedTabID = tab.id
    }

    /// Selects the tab shown as `number`, counting from 1 like the menu.
    public func selectTab(number: Int) {
        guard number >= 1, tabs.indices.contains(number - 1) else { return }
        selectedTabID = tabs[number - 1].id
    }

    public func selectNextTab() {
        guard let current = tabs.firstIndex(where: { $0.id == selectedTabID }) else { return }
        selectedTabID = tabs[(current + 1) % tabs.count].id
    }

    public func selectPreviousTab() {
        guard let current = tabs.firstIndex(where: { $0.id == selectedTabID }) else { return }
        selectedTabID = tabs[(current - 1 + tabs.count) % tabs.count].id
    }

    /// Saves a tab to its current file. Untitled tabs are left alone until
    /// they are saved somewhere.
    public func save(_ tab: NoteTab) {
        guard let url = tab.url else { return }
        save(tab, to: url)
    }

    public func save(_ tab: NoteTab, to url: URL) {
        if let other = tabs.first(where: { $0.id != tab.id && $0.url == url }) {
            errorMessage = "\(url.lastPathComponent) is already open in tab “\(other.displayName)”."
            return
        }
        do {
            try storage.save(tab.text, to: url)
            tab.url = url
            tab.markSaved()
            errorMessage = nil
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func autosaveSelectedTab() {
        guard let tab = selectedTab else { return }
        save(tab)
    }

    public func clearError() {
        errorMessage = nil
    }

    private static var limitMessage: String {
        "You can have at most \(maxTabs) tabs open. Close one first."
    }

    private func append(_ tab: NoteTab) {
        tabs.append(tab)
        selectedTabID = tab.id
    }

    private func replaceTabs(with tab: NoteTab) {
        tabs = [tab]
        selectedTabID = tab.id
    }

    private func openDefaultNote() {
        guard let url = storage.defaultNoteURL() else {
            replaceTabs(with: NoteTab())
            return
        }
        do {
            let text = try storage.loadIfExists(url) ?? ""
            replaceTabs(with: NoteTab(text: text, url: url))
        } catch {
            // Never autosave over a file we could not read; detach the URL.
            errorMessage = error.localizedDescription
            replaceTabs(with: NoteTab())
        }
    }
}
