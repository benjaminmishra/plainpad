import XCTest
@testable import PlainPadKit

final class ThemeModeTests: XCTestCase {
    func testRawValuesMatchPersistedPreference() {
        // Stored in UserDefaults under "theme_preference"; keep stable.
        XCTAssertEqual(ThemeMode.system.rawValue, 0)
        XCTAssertEqual(ThemeMode.light.rawValue, 1)
        XCTAssertEqual(ThemeMode.dark.rawValue, 2)
    }

    func testTitles() {
        XCTAssertEqual(ThemeMode.system.title, "System")
        XCTAssertEqual(ThemeMode.light.title, "Light")
        XCTAssertEqual(ThemeMode.dark.title, "Dark")
    }

    func testShortcutKeysMatchMenuOrder() {
        XCTAssertEqual(ThemeMode.system.shortcutKey, "0")
        XCTAssertEqual(ThemeMode.light.shortcutKey, "1")
        XCTAssertEqual(ThemeMode.dark.shortcutKey, "2")
    }

    func testUnknownRawValueFallsBackToSystem() {
        XCTAssertEqual(ThemeMode(storedValue: 42), .system)
        XCTAssertEqual(ThemeMode(storedValue: 1), .light)
    }
}
