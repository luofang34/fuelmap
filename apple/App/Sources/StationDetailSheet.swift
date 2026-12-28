import FuelMapKit
import SwiftUI

struct StationDetailSheet: View {
    let station: FfiStation
    let engine: FuelMapEngine

    @State private var isFavorite = false
    @State private var preferredNav: FfiNavApp = .appleMaps
    @State private var noteText = ""
    @State private var testedEPct = ""

    var body: some View {
        NavigationStack {
            List {
                Section("Location & Navigation") {
                    if !formattedAddress.isEmpty {
                        Text(formattedAddress)
                    }
                    if let hours = station.hours {
                        Label(hours, systemImage: "clock")
                    }
                    if let phone = station.phone {
                        Label(phone, systemImage: "phone")
                    }
                    Button {
                        launchNav(preferredNav)
                    } label: {
                        Label(
                            "Navigate with \(NavigationLauncher.displayName(for: preferredNav))",
                            systemImage: "arrow.triangle.turn.up.right.diamond.fill"
                        )
                        .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.borderedProminent)

                    HStack {
                        Button("Apple Maps") { launchNav(.appleMaps) }
                        Spacer()
                        Button("Google Maps") { launchNav(.googleMaps) }
                        Spacer()
                        Button("Waze") { launchNav(.waze) }
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)

                    Picker("Default Nav App", selection: $preferredNav) {
                        Text("Apple Maps").tag(FfiNavApp.appleMaps)
                        Text("Google Maps").tag(FfiNavApp.googleMaps)
                        Text("Waze").tag(FfiNavApp.waze)
                    }
                    .onChange(of: preferredNav) { _, next in
                        try? engine.setPreferredNavApp(app: next)
                    }
                }

                Section("Available Fuels") {
                    ForEach(Array(station.fuels.enumerated()), id: \.offset) { _, offer in
                        VStack(alignment: .leading, spacing: 2) {
                            Text(String(describing: offer.fuel).uppercased())
                                .font(.headline)
                            if offer.blenderPump {
                                Label("Blender Pump", systemImage: "dial.medium")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            if let summary = offer.blendSummary {
                                Text(summary)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }

                Section("Personal Note (Local / Optional E2EE Sync)") {
                    TextField("Pump #, access notes...", text: $noteText, axis: .vertical)
                    TextField("Tested E% (optional)", text: $testedEPct)
                        .keyboardType(.numberPad)
                    Button("Save Note") {
                        let parsed = UInt8(testedEPct.trimmingCharacters(in: .whitespaces))
                        _ = try? engine.setStationNote(
                            stationId: station.id,
                            note: noteText,
                            testedEPct: parsed
                        )
                    }
                }
            }
            .navigationTitle(station.name)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        isFavorite = (try? engine.toggleFavorite(stationId: station.id)) ?? isFavorite
                    } label: {
                        Image(systemName: isFavorite ? "star.fill" : "star")
                    }
                }
            }
            .task {
                isFavorite = (try? engine.listFavorites().contains { $0.stationId == station.id }) ?? false
                if let pref = try? engine.preferredNavApp() {
                    preferredNav = pref
                }
                if let saved = try? engine.getStationNote(stationId: station.id) {
                    noteText = saved.note
                    testedEPct = saved.testedEPct.map(String.init) ?? ""
                }
            }
        }
    }

    private var formattedAddress: String {
        [station.streetAddress, station.city, station.state, station.zip]
            .compactMap { $0 }
            .joined(separator: ", ")
    }

    private func launchNav(_ app: FfiNavApp) {
        NavigationLauncher.open(
            app: app,
            station: station,
            formattedAddress: formattedAddress.isEmpty ? nil : formattedAddress,
            engine: engine
        )
    }
}
