// swift-tools-version:5.9
// The Rust core (src/app) as a Swift package: the static library in an xcframework plus the
// uniffi-generated Swift. Both are build products of scripts/build-core.sh.
import PackageDescription

let package = Package(
    name: "SonoCoreKit",
    platforms: [.iOS(.v17)],
    products: [
        .library(name: "SonoCore", targets: ["SonoCore"])
    ],
    targets: [
        .binaryTarget(name: "SonoFFI", path: "Artifacts/SonoFFI.xcframework"),
        .target(name: "SonoCore", dependencies: ["SonoFFI"], path: "Sources/SonoCore"),
    ]
)
