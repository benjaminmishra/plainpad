import AppKit
import SwiftUI

/// The three appearance choices exposed in View > Theme.
public enum ThemeMode: Int, CaseIterable, Identifiable {
    case system = 0
    case light = 1
    case dark = 2

    public init(storedValue: Int) {
        self = ThemeMode(rawValue: storedValue) ?? .system
    }

    public var id: Int { rawValue }

    public var title: String {
        switch self {
        case .system: return "System"
        case .light: return "Light"
        case .dark: return "Dark"
        }
    }

    /// Menu shortcut digit: Cmd+0, Cmd+1, Cmd+2.
    public var shortcutKey: String { String(rawValue) }

    public var appearance: NSAppearance? {
        switch self {
        case .system: return nil
        case .light: return NSAppearance(named: .aqua)
        case .dark: return NSAppearance(named: .darkAqua)
        }
    }

    public var colorScheme: ColorScheme? {
        switch self {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }
}
