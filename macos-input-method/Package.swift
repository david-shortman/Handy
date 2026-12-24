// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "HandyInput",
    platforms: [.macOS(.v11)],
    targets: [
        .target(name: "HandyInputCore"),
        .executableTarget(name: "HandyInput", dependencies: ["HandyInputCore"]),
        .testTarget(name: "HandyInputCoreTests", dependencies: ["HandyInputCore"]),
    ]
)
