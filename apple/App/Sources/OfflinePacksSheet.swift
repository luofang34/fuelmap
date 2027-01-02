import FuelMapKit
import SwiftUI

struct OfflinePacksSheet: View {
    let engine: FuelMapEngine
    @Binding var offlineMode: Bool
    @Binding var enable3DTerrain: Bool
    let onPacksChanged: () -> Void

    @State private var installedPacks: [FfiInstalledOfflinePack] = []
    @State private var availablePacks: [FfiOfflinePackDescriptor] = []
    @State private var busyPackID: String?
    @State private var errorMessage: String?

    private var syncClient: OfflinePackSyncClient? {
        guard let url = URL(string: engine.defaultOfflinePacksBaseUrl()) else { return nil }
        return OfflinePackSyncClient(baseURL: url)
    }

    var body: some View {
        NavigationStack {
            List {
                Section("Rendering Mode") {
                    Toggle("Offline Mode (Local Packs Only)", isOn: $offlineMode)
                        .onChange(of: offlineMode) { _, _ in onPacksChanged() }
                    Toggle("3D Topo Terrain & Relief", isOn: $enable3DTerrain)
                        .onChange(of: enable3DTerrain) { _, _ in onPacksChanged() }
                }

                Section("Installed Packs") {
                    if installedPacks.isEmpty {
                        Text("No offline topo or basemap packs installed yet.")
                            .foregroundStyle(.secondary)
                    } else {
                        ForEach(installedPacks, id: \.id) { pack in
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(pack.name).font(.headline)
                                    Text("z\(pack.minZoom)–z\(pack.maxZoom) · \(formatBytes(pack.byteSize))")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer()
                                Button(role: .destructive) {
                                    removePack(pack.id)
                                } label: {
                                    Image(systemName: "trash")
                                }
                                .buttonStyle(.borderless)
                            }
                        }
                    }
                }

                Section("Available Regional Downloads") {
                    if let errorMessage {
                        Text(errorMessage)
                            .font(.caption)
                            .foregroundStyle(.red)
                    }
                    if availablePacks.isEmpty {
                        Text("No prebuilt offline packs published yet.")
                            .foregroundStyle(.secondary)
                    } else {
                        ForEach(availablePacks, id: \.id) { desc in
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(desc.name).font(.subheadline.bold())
                                    Text("z\(desc.minZoom)–z\(desc.maxZoom) · \(formatBytes(desc.byteSize))")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer()
                                if installedPacks.contains(where: { $0.id == desc.id }) {
                                    Image(systemName: "checkmark.circle.fill")
                                        .foregroundStyle(.green)
                                } else if busyPackID == desc.id {
                                    ProgressView()
                                } else {
                                    Button("Download") {
                                        Task { await downloadPack(desc) }
                                    }
                                    .buttonStyle(.borderedProminent)
                                    .controlSize(.small)
                                }
                            }
                        }
                    }
                }
            }
            .navigationTitle("Offline Topo Maps")
            .task {
                reloadInstalled()
                await loadCatalog()
            }
        }
    }

    private func reloadInstalled() {
        installedPacks = (try? engine.listOfflinePacks()) ?? []
    }

    private func loadCatalog() async {
        guard let syncClient else { return }
        do {
            availablePacks = try await syncClient.fetchCatalog(engine: engine)
            errorMessage = nil
        } catch {
            errorMessage = "Could not refresh offline catalog while offline."
        }
    }

    private func downloadPack(_ descriptor: FfiOfflinePackDescriptor) async {
        guard let syncClient else { return }
        busyPackID = descriptor.id
        defer { busyPackID = nil }
        let packsDir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("offline-packs")
        do {
            _ = try await syncClient.downloadAndInstall(
                descriptor: descriptor,
                engine: engine,
                packsDir: packsDir
            )
            reloadInstalled()
            errorMessage = nil
            onPacksChanged()
        } catch {
            errorMessage = "Failed to install \(descriptor.name)."
        }
    }

    private func removePack(_ id: String) {
        _ = try? engine.removeOfflinePack(packId: id)
        reloadInstalled()
        onPacksChanged()
    }

    private func formatBytes(_ bytes: UInt64) -> String {
        ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
    }
}
