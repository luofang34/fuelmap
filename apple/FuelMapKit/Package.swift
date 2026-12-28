// swift-tools-version: 6.0

import PackageDescription

let package = Package(
    name: "FuelMapKit",
    platforms: [
        .iOS(.v17),
        .macOS(.v14),
    ],
    products: [
        .library(name: "FuelMapAuth", targets: ["FuelMapAuth"]),
        .library(name: "FuelMapKit", targets: ["FuelMapKit"]),
    ],
    dependencies: [
        .package(
            url: "https://github.com/SokolySystems/authgate.git",
            revision: "9d5b264ba4bda0b88aebdb3d11bbfc566e5f4f92"
        ),
    ],
    targets: [
        // Standalone passkey / OIDC module kept free of FuelMap domain types for upstreaming into authgate.
        .target(
            name: "FuelMapAuth",
            dependencies: [
                .product(name: "AuthgateKit", package: "authgate"),
            ]
        ),
        .binaryTarget(
            name: "FuelMapCoreFFI",
            path: "../build/FuelMapCoreFFI.xcframework"
        ),
        .target(
            name: "fuelmap_ffiFFI",
            dependencies: ["FuelMapCoreFFI"]
        ),
        .target(
            name: "FuelMapKit",
            dependencies: [
                "FuelMapAuth",
                "fuelmap_ffiFFI",
            ],
            linkerSettings: [
                .linkedFramework("Security"),
                .linkedFramework("Foundation"),
                .linkedLibrary("c++"),
                .linkedLibrary("z"),
                .linkedLibrary("sqlite3"),
            ]
        ),
        .testTarget(
            name: "FuelMapKitTests",
            dependencies: [
                "FuelMapKit",
                "FuelMapAuth",
            ]
        ),
    ]
)
