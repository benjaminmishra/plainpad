// swift-tools-version: 5.7
import PackageDescription

let coreReleaseDir = "\(Context.packageDirectory)/../../core/target/release"

let package = Package(
    name: "PlainPad",
    platforms: [
        .macOS(.v12)
    ],
    products: [
        .executable(name: "PlainPad", targets: ["PlainPadApp"])
    ],
    targets: [
        .target(
            name: "CPlainPadCore",
            path: "Sources/CPlainPadCore"
        ),
        .target(
            name: "PlainPadKit",
            dependencies: ["CPlainPadCore"],
            path: "Sources/PlainPadKit",
            linkerSettings: [
                .unsafeFlags(["-L", coreReleaseDir, "-lplainpad_core"])
            ]
        ),
        .executableTarget(
            name: "PlainPadApp",
            dependencies: ["PlainPadKit"],
            path: "Sources/PlainPadApp"
        ),
        .testTarget(
            name: "PlainPadTests",
            dependencies: ["PlainPadKit"],
            path: "Tests/PlainPadTests"
        )
    ]
)
