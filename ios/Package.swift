// swift-tools-version: 6.0
import Foundation
import PackageDescription

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
let libraries = root.appendingPathComponent("generated").path

let package = Package(
    name: "SweetHomeMenu",
    platforms: [.iOS(.v17)],
    products: [.library(name: "SweetHomeMenu", targets: ["SweetHomeMenu"])],
    targets: [
        .target(name: "MenuCore"),
        .target(
            name: "SweetHomeMenu", dependencies: ["MenuCore"],
            linkerSettings: [
                .unsafeFlags(["-L", libraries]),
                .linkedLibrary("sweethome_ios"),
                .linkedFramework("Security"),
                .linkedFramework("WebKit")
            ]
        )
    ],
    swiftLanguageModes: [.v5]
)
