import XCTest
@testable import PlainPadKit

final class ThemeModeTests: XCTestCase {
    func testRawValuesMatchPersistedPreference() {
        // Stored in UserDefaults under "theme_preference"; keep stable.
        XCTAssertEqual(ThemeMode.system.rawValue, 0)
        XCTAssertEqual(ThemeMode.light.rawValue, 1)
        XCTAssertEqual(ThemeMode.dark.rawValue, 2)
    }

    func testUnknownRawValueFallsBackToSystem() {
        XCTAssertEqual(ThemeMode(storedValue: 42), .system)
        XCTAssertEqual(ThemeMode(storedValue: 1), .light)
    }
}
