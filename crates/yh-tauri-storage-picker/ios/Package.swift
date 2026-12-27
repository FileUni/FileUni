// swift-tools-version:5.3

import PackageDescription

let package = Package(
  name: "yh-tauri-storage-picker",
  platforms: [
    .macOS(.v10_13),
    .iOS(.v13),
  ],
  products: [
    .library(
      name: "yh-tauri-storage-picker",
      type: .static,
      targets: ["yh-tauri-storage-picker"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "yh-tauri-storage-picker",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
