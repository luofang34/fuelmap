import FuelMapKit
import SwiftUI

/// Expandable Liquid Glass station search bar ported from FlightDeck EFB `PadMapSearchBar`.
struct FuelMapSearchBar: View {
    let engine: FuelMapEngine?
    let selectedFuels: Set<FfiFuelType>
    let publicOnly: Bool
    let isCompact: Bool
    let colorScheme: ColorScheme
    @Binding var isExpanded: Bool
    let onSelectStation: (FfiStation) -> Void

    @State private var queryText = ""
    @State private var results: [FfiStation] = []
    @FocusState private var isFocused: Bool
    @Namespace private var searchNamespace

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if isCompact && !isExpanded {
                Button {
                    withAnimation(.spring(response: 0.28, dampingFraction: 0.86)) {
                        isExpanded = true
                    }
                } label: {
                    Image(systemName: "magnifyingglass")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(.primary)
                        .frame(width: FuelLayoutMetrics.compactButtonSize, height: FuelLayoutMetrics.compactButtonSize)
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .fuelAppleMapGlassCircle(id: "fuelmap.search.icon", in: searchNamespace, colorScheme: colorScheme)
                .accessibilityLabel("Search fuel stations")
            } else {
                searchCapsule
                    .frame(maxWidth: isCompact ? .infinity : (isExpanded ? 360 : 280))
            }

            if isExpanded && !queryText.trimmingCharacters(in: .whitespaces).isEmpty {
                resultsCard
                    .frame(maxWidth: isCompact ? .infinity : 360, alignment: .leading)
                    .transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .onChange(of: isExpanded) { _, expanded in
            if expanded {
                isFocused = true
                runSearch()
            } else {
                isFocused = false
                queryText = ""
                results = []
            }
        }
        .onChange(of: queryText) { _, _ in
            runSearch()
        }
        .onChange(of: selectedFuels) { _, _ in
            if isExpanded { runSearch() }
        }
        .onChange(of: publicOnly) { _, _ in
            if isExpanded { runSearch() }
        }
    }

    private var searchCapsule: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.secondary)

            TextField("Search stations, cities, or ZIP", text: $queryText)
                .textFieldStyle(.plain)
                .font(.subheadline)
                .focused($isFocused)
                .submitLabel(.search)
                .onTapGesture {
                    if !isExpanded {
                        withAnimation(.spring(response: 0.28, dampingFraction: 0.86)) {
                            isExpanded = true
                        }
                    }
                }
                .onSubmit { runSearch() }

            if isExpanded || !queryText.isEmpty {
                Button {
                    withAnimation(.spring(response: 0.28, dampingFraction: 0.86)) {
                        if !queryText.isEmpty {
                            queryText = ""
                            results = []
                        } else {
                            isExpanded = false
                        }
                    }
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Clear or close search")
            }
        }
        .padding(.horizontal, 14)
        .frame(height: isCompact ? FuelLayoutMetrics.compactButtonSize : 46)
        .fuelGlassCapsule(colorScheme: colorScheme)
    }

    private var resultsCard: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if results.isEmpty {
                    Text("No matching stations found")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .padding(14)
                } else {
                    ForEach(results) { station in
                        Button {
                            withAnimation(.spring(response: 0.28, dampingFraction: 0.86)) {
                                isExpanded = false
                            }
                            onSelectStation(station)
                        } label: {
                            HStack(spacing: 10) {
                                Image(systemName: "fuelpump.fill")
                                    .foregroundStyle(.orange)
                                    .frame(width: 22)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(station.name)
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundStyle(.primary)
                                        .lineLimit(1)
                                    Text(subtitle(for: station))
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                        .lineLimit(1)
                                }
                                Spacer()
                                Text(fuelBadge(for: station))
                                    .font(.caption2.weight(.bold))
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 3)
                                    .background(Color.accentColor.opacity(0.18), in: Capsule())
                                    .foregroundStyle(Color.accentColor)
                            }
                            .padding(.horizontal, 14)
                            .padding(.vertical, 10)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)

                        if station.id != results.last?.id {
                            Divider().padding(.leading, 46)
                        }
                    }
                }
            }
        }
        .frame(maxHeight: 280)
        .fuelGlassRounded(cornerRadius: 18, colorScheme: colorScheme)
    }

    private func runSearch() {
        let trimmed = queryText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let engine, !trimmed.isEmpty else {
            results = []
            return
        }
        let filter = FfiStationFilter(
            fuelTypes: Array(selectedFuels),
            publicOnly: publicOnly,
            availableOnly: false,
            open24hOnly: false,
            blenderPumpOnly: false,
            searchQuery: trimmed
        )
        results = (try? engine.searchStations(filter: filter, limit: 20)) ?? []
    }

    private func subtitle(for station: FfiStation) -> String {
        [station.city, station.state, station.zip]
            .compactMap { $0 }
            .joined(separator: ", ")
    }

    private func fuelBadge(for station: FfiStation) -> String {
        guard let first = station.fuels.first else { return "ALT" }
        return switch first.fuel {
        case .e85: "E85"
        case .e15: "E15"
        case .e50: "E50"
        case .biodiesel: "BD"
        case .renewableDiesel: "RD"
        default: "ALT"
        }
    }
}
