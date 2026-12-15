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

/// Mirror of the JSON snapshot documented in plainpad_core.h.
public struct WorkspaceState: Decodable, Equatable {
    public let tabs: [TabInfo]
    public let selected: Int
    public let text: String
    public let error: String?
    public let canAddTab: Bool
    public let maxTabs: Int

    public init(tabs: [TabInfo], selected: Int, text: String, error: String?, canAddTab: Bool, maxTabs: Int) {
        self.tabs = tabs
        self.selected = selected
        self.text = text
        self.error = error
        self.canAddTab = canAddTab
        self.maxTabs = maxTabs
    }

    enum CodingKeys: String, CodingKey {
        case tabs, selected, text, error
        case canAddTab = "can_add_tab"
        case maxTabs = "max_tabs"
    }

    public static let unavailable = WorkspaceState(
        tabs: [],
        selected: 0,
        text: "",
        error: "The document core is unavailable.",
        canAddTab: false,
        maxTabs: 0
    )
}

/// Thin Swift shell over the Rust document model: every action is forwarded to
/// the core and the returned state is published for SwiftUI.
@MainActor
public final class Workspace: ObservableObject {
    public static let themePreferenceKey = "theme_preference"

    @Published public private(set) var state: WorkspaceState
    @Published public var theme: ThemeMode {
        didSet {
            defaults.set(theme.rawValue, forKey: Self.themePreferenceKey)
        }
    }

    private let handle: OpaquePointer
    private let defaults: UserDefaults

    public init(defaults: UserDefaults = .standard) {
        self.handle = pp_workspace_create()
        self.defaults = defaults
        self.theme = ThemeMode(storedValue: defaults.integer(forKey: Self.themePreferenceKey))
        self.state = Self.decode(pp_workspace_state(handle))
    }

    deinit {
        pp_workspace_free(handle)
    }

    public var selectedTab: TabInfo? {
        state.tabs.indices.contains(state.selected) ? state.tabs[state.selected] : nil
    }

    public func newTab() {
        _ = pp_workspace_new_tab(handle)
        refresh()
    }

    public func open(_ url: URL) {
        let path = Array(url.path.utf8)
        path.withUnsafeBufferPointer { _ = pp_workspace_open(handle, $0.baseAddress, $0.count) }
        refresh()
    }

    public func close(_ index: Int) {
        pp_workspace_close(handle, index)
        refresh()
    }

    public func select(_ index: Int) {
        pp_workspace_select(handle, index)
        refresh()
    }

    public func selectTab(number: Int) {
        pp_workspace_select_number(handle, number)
        refresh()
    }

    public func selectNextTab() {
        pp_workspace_select_next(handle)
        refresh()
    }

    public func selectPreviousTab() {
        pp_workspace_select_previous(handle)
        refresh()
    }

    public func edit(_ text: String) {
        let bytes = Array(text.utf8)
        bytes.withUnsafeBufferPointer { _ = pp_workspace_edit_selected(handle, $0.baseAddress, $0.count) }
        refresh()
    }

    public func saveSelected() {
        _ = pp_workspace_save_selected(handle)
        refresh()
    }

    public func saveSelected(as url: URL) {
        let path = Array(url.path.utf8)
        path.withUnsafeBufferPointer { _ = pp_workspace_save_selected_as(handle, $0.baseAddress, $0.count) }
        refresh()
    }

    public func clearError() {
        pp_workspace_clear_error(handle)
        refresh()
    }

    public func applyThemeToApplication() {
        guard let app = NSApp else { return }
        app.appearance = theme.appearance
    }

    private func refresh() {
        state = Self.decode(pp_workspace_state(handle))
    }

    private static func decode(_ buffer: PpBuffer) -> WorkspaceState {
        defer {
            if buffer.ok {
                pp_free(buffer.ptr, buffer.len)
            }
        }
        guard buffer.ok, let ptr = buffer.ptr,
              let state = try? JSONDecoder().decode(WorkspaceState.self, from: Data(bytes: ptr, count: buffer.len))
        else {
            return .unavailable
        }
        return state
    }
}
