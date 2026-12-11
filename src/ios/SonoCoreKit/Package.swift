// swift-tools-version:5.9
// The Rust core (src/app) as a Swift package: the static library in an xcframework plus the
// uniffi-generated Swift. Both are build products of scripts/build-core.sh. The static library
// contains C++ (ggwave, compiled by src/rust/build.rs), so whatever links it needs libc++.
import PackageDescription

let package = Package(
    name: "SonoCoreKit",
    platforms: [.iOS(.v17)],
    products: [
        .library(name: "SonoCore", targets: ["SonoCore"])
    ],
    targets: [
        .binaryTarget(name: "SonoFFI", path: "Artifacts/SonoFFI.xcframework"),
        .target(name: "SonoCore", dependencies: ["SonoFFI"], path: "Sources/SonoCore",
                linkerSettings: [.linkedLibrary("c++")]),
    ]
)
