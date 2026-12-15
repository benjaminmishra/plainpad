import AppKit
import CPlainPadCore
import Combine
import Foundation

public struct TabInfo: Decodable, Identifiable, Equatable {
    public let id: UInt64
    public let title: String
    public let label: String
    public let dirty: Bool
    public let path: String?

    public init(id: UInt64, title: String, label: String, dirty: Bool, path: String?) {
        self.id = id
        self.title = title
        self.label = label
        self.dirty = dirty
        self.path = path
    }

    public var url: URL? {
        path.map { URL(fileURLWithPath: $0) }
    }
}

/// Mirror of the chrome JSON snapshot documented in plainpad_core.h.
public struct WorkspaceState: Decodable, Equatable {
    public let tabs: [TabInfo]
    public let selected: Int
    public let error: String?
    public let canAddTab: Bool
    public let maxTabs: Int
    public let autosaveDelayMs: Int
    public let autosavePending: Bool

    public init(
        tabs: [TabInfo],
        selected: Int,
        error: String?,
        canAddTab: Bool,
        maxTabs: Int,
        autosaveDelayMs: Int = 400,
        autosavePending: Bool = false
    ) {
        self.tabs = tabs
        self.selected = selected
        self.error = error
        self.canAddTab = canAddTab
        self.maxTabs = maxTabs
        self.autosaveDelayMs = autosaveDelayMs
        self.autosavePending = autosavePending
    }

    enum CodingKeys: String, CodingKey {
        case tabs, selected, error
        case canAddTab = "can_add_tab"
        case maxTabs = "max_tabs"
        case autosaveDelayMs = "autosave_delay_ms"
        case autosavePending = "autosave_pending"
    }

    public static let unavailable = WorkspaceState(
        tabs: [],
        selected: 0,
        error: "The document core is unavailable.",
        canAddTab: false,
        maxTabs: 0,
        autosaveDelayMs: 400,
        autosavePending: false
    )
}

/// Thin Swift shell over the Rust document model: actions are forwarded to the
/// core, chrome metadata is published for SwiftUI, and buffer text is synced
/// only on tab switches so typing stays zero-jank.
@MainActor
public final class Workspace: ObservableObject {
    public static let themePreferenceKey = "theme_preference"
    private static let decoder = JSONDecoder()

    @Published public private(set) var state: WorkspaceState
    @Published public private(set) var textRevision: UInt64 = 0
    @Published public var theme: ThemeMode {
        didSet {
            defaults.set(theme.rawValue, forKey: Self.themePreferenceKey)
        }
    }

    /// Current selected tab's text. Intentionally not `@Published` so typing
    /// does not invalidate tab bar, window title, or menu bar views.
    public private(set) var text: String

    private let handle: OpaquePointer
    private let defaults: UserDefaults
    private var autosaveWorkItem: DispatchWorkItem?

    public init(defaults: UserDefaults = .standard) {
        let handle = pp_workspace_create()!
        self.handle = handle
        self.defaults = defaults
        self.theme = ThemeMode(storedValue: defaults.integer(forKey: Self.themePreferenceKey))
        self.state = Self.decode(pp_workspace_state(handle))
        self.text = Self.readSelectedText(handle)
    }

    deinit {
        autosaveWorkItem?.cancel()
        _ = pp_workspace_flush_autosave(handle)
        pp_workspace_free(handle)
    }

    public var selectedTab: TabInfo? {
        state.tabs.indices.contains(state.selected) ? state.tabs[state.selected] : nil
    }

    public func newTab() {
        cancelAutosave()
        let added = pp_workspace_new_tab(handle)
        refresh(syncText: added)
    }

    public func open(_ url: URL) {
        cancelAutosave()
        let opened = Self.withUTF8Bytes(url.path) { pp_workspace_open(handle, $0, $1) }
        refresh(syncText: opened)
    }

    public func close(_ index: Int) {
        let previousId = selectedTab?.id
        cancelAutosave()
        pp_workspace_close(handle, index)
        refreshState()
        if selectedTab?.id != previousId {
            text = Self.readSelectedText(handle)
            textRevision &+= 1
        }
    }

    public func select(_ index: Int) {
        guard index != state.selected else { return }
        cancelAutosave()
        pp_workspace_select(handle, index)
        refresh(syncText: true)
    }

    public func selectTab(number: Int) {
        let target = number - 1
        guard target >= 0, target < state.tabs.count, target != state.selected else { return }
        cancelAutosave()
        pp_workspace_select_number(handle, number)
        refresh(syncText: true)
    }

    public func selectNextTab() {
        guard state.tabs.count > 1 else { return }
        cancelAutosave()
        pp_workspace_select_next(handle)
        refresh(syncText: true)
    }

    public func selectPreviousTab() {
        guard state.tabs.count > 1 else { return }
        cancelAutosave()
        pp_workspace_select_previous(handle)
        refresh(syncText: true)
    }

    public func edit(_ newText: String) {
        guard newText != text else { return }
        text = newText
        let chromeChanged = Self.withUTF8Bytes(newText) {
            pp_workspace_edit_selected(handle, $0, $1)
        }
        if chromeChanged {
            refreshState()
        }
        if state.autosavePending {
            scheduleAutosave()
        } else {
            cancelAutosave()
        }
    }

    public func flushAutosave() {
        cancelAutosave()
        if pp_workspace_flush_autosave(handle) {
            refreshState()
        }
    }

    @discardableResult
    public func saveSelected() -> Bool {
        cancelAutosave()
        let saved = pp_workspace_save_selected(handle)
        refreshState()
        return saved
    }

    @discardableResult
    public func saveSelected(as url: URL) -> Bool {
        cancelAutosave()
        let saved = Self.withUTF8Bytes(url.path) { pp_workspace_save_selected_as(handle, $0, $1) }
        refreshState()
        return saved
    }

    public func clearError() {
        pp_workspace_clear_error(handle)
        refreshState()
    }

    public func applyThemeToApplication() {
        guard let app = NSApp else { return }
        app.appearance = theme.appearance
    }

    private func scheduleAutosave() {
        autosaveWorkItem?.cancel()
        let delayMs = max(0, state.autosaveDelayMs)
        let item = DispatchWorkItem { [weak self] in
            Task { @MainActor in
                self?.flushAutosave()
            }
        }
        autosaveWorkItem = item
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(delayMs), execute: item)
    }

    private func cancelAutosave() {
        autosaveWorkItem?.cancel()
        autosaveWorkItem = nil
    }

    private func refresh(syncText: Bool) {
        refreshState()
        if syncText {
            text = Self.readSelectedText(handle)
            textRevision &+= 1
        }
    }

    private func refreshState() {
        let next = Self.decode(pp_workspace_state(handle))
        if next != state {
            state = next
        }
    }

    private static func readSelectedText(_ handle: OpaquePointer) -> String {
        let slice = pp_workspace_selected_text(handle)
        guard slice.ok, slice.len > 0, let ptr = slice.ptr else { return "" }
        return String(decoding: UnsafeBufferPointer(start: ptr, count: slice.len), as: UTF8.self)
    }

    private static func withUTF8Bytes<R>(
        _ string: String,
        _ body: (UnsafePointer<UInt8>?, Int) -> R
    ) -> R {
        var copy = string
        return copy.withUTF8 { buffer in
            body(buffer.baseAddress, buffer.count)
        }
    }

    private static func decode(_ buffer: PpBuffer) -> WorkspaceState {
        defer {
            if buffer.ok {
                pp_free(buffer.ptr, buffer.len)
            }
        }
        guard buffer.ok, let ptr = buffer.ptr else {
            return .unavailable
        }
        let data = Data(bytesNoCopy: ptr, count: buffer.len, deallocator: .none)
        guard let state = try? decoder.decode(WorkspaceState.self, from: data) else {
            return .unavailable
        }
        return state
    }
}
