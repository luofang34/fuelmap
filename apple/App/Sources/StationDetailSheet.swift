import FuelMapKit
import MapKit
import SwiftUI

struct StationDetailSheet: View {
    let station: FfiStation
    let engine: FuelMapEngine

    @State private var isFavorite = false
    @State private var noteText = ""
    @State private var testedEPct = ""

    var body: some View {
        NavigationStack {
            List {
                Section("Location") {
                    Text(formattedAddress)
                    if let hours = station.hours {
                        Label(hours, systemImage: "clock")
                    }
                    if let phone = station.phone {
                        Label(phone, systemImage: "phone")
                    }
                    HStack {
                        Button("Apple Maps") { openAppleMaps() }
                        Spacer()
                        Button("Google Maps") { openGoogleMaps() }
                        Spacer()
                        Button("Waze") { openWaze() }
                    }
                    .buttonStyle(.bordered)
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
                        _ = try? engine.setStationNote(stationId: station.id, note: noteText, testedEPct: parsed)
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

    private func openAppleMaps() {
        let item = MKMapItem(placemark: MKPlacemark(coordinate: CLLocationCoordinate2D(latitude: station.latitude, longitude: station.longitude)))
        item.name = station.name
        item.openInMaps()
    }

    private func openGoogleMaps() {
        if let url = URL(string: "comgooglemaps://?daddr=\(station.latitude),\(station.longitude)&directionsmode=driving") {
            UIApplication.shared.open(url)
        }
    }

    private func openWaze() {
        if let url = URL(string: "waze://?ll=\(station.latitude),\(station.longitude)&navigate=yes") {
            UIApplication.shared.open(url)
        }
    }
}
