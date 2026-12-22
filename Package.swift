// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "NearKey",
    platforms: [
        .macOS(.v14),
    ],
    products: [
        .library(name: "NearKeyCore", targets: ["NearKeyCore"]),
        .executable(name: "NearKey", targets: ["NearKeyApp"]),
    ],
    targets: [
        .target(
            name: "NearKeyCore"
        ),
        .executableTarget(
            name: "NearKeyApp",
            dependencies: ["NearKeyCore"],
            linkerSettings: [
                .linkedFramework("AppKit"),
                .linkedFramework("ApplicationServices"),
                .linkedFramework("CoreBluetooth"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("IOKit"),
                .linkedFramework("Security"),
                .linkedFramework("SwiftUI"),
            ]
        ),
        .testTarget(
            name: "NearKeyCoreTests",
            dependencies: ["NearKeyCore"]
        ),
    ]
)
