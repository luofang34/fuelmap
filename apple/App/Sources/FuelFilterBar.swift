import FuelMapKit
import SwiftUI

struct FuelFilterBar: View {
    @Binding var selectedFuels: Set<FfiFuelType>
    @Binding var publicOnly: Bool
    @Binding var open24hOnly: Bool
    var colorScheme: ColorScheme = .dark
    var onOpenBlendCalculator: (() -> Void)? = nil

    private let fuels: [(FfiFuelType, String, Color)] = [
        (.e85, "E85", Color(red: 0.961, green: 0.620, blue: 0.043)),
        (.e15, "E15", Color(red: 0.231, green: 0.510, blue: 0.965)),
        (.e50, "E50+", Color(red: 0.918, green: 0.345, blue: 0.047)),
        (.biodiesel, "BD", Color(red: 0.086, green: 0.639, blue: 0.290)),
        (.renewableDiesel, "RD", Color(red: 0.051, green: 0.580, blue: 0.533)),
    ]

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(fuels, id: \.0) { fuel, label, dotColor in
                    let isOn = selectedFuels.contains(fuel)
                    Button {
                        withAnimation(.spring(response: 0.25, dampingFraction: 0.86)) {
                            if isOn {
                                selectedFuels.remove(fuel)
                            } else {
                                selectedFuels.insert(fuel)
                            }
                        }
                    } label: {
                        HStack(spacing: 5) {
                            Circle()
                                .fill(dotColor.opacity(isOn ? 1.0 : 0.35))
                                .frame(width: 6.5, height: 6.5)
                            Text(label)
                                .font(.caption.weight(isOn ? .semibold : .medium))
                        }
                        .padding(.horizontal, 10)
                        .padding(.vertical, 7)
                        .background(
                            isOn ? dotColor.opacity(0.16) : Color.clear,
                            in: Capsule()
                        )
                        .foregroundStyle(isOn ? Color.primary : Color.secondary)
                        .fuelGlassCapsule(colorScheme: colorScheme)
                    }
                    .buttonStyle(.plain)
                }

                filterToggleChip(title: "Public", isOn: $publicOnly)
                filterToggleChip(title: "24h", isOn: $open24hOnly)

                if let onOpenBlendCalculator {
                    Button {
                        onOpenBlendCalculator()
                    } label: {
                        Label("Mix", systemImage: "slider.horizontal.3")
                            .font(.caption.weight(.medium))
                            .padding(.horizontal, 10)
                            .padding(.vertical, 7)
                            .foregroundStyle(.primary)
                            .fuelGlassCapsule(colorScheme: colorScheme)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Ethanol blend calculator")
                }
            }
            .padding(.vertical, 2)
        }
    }

    private func filterToggleChip(title: String, isOn: Binding<Bool>) -> some View {
        Button {
            withAnimation(.spring(response: 0.25, dampingFraction: 0.86)) {
                isOn.wrappedValue.toggle()
            }
        } label: {
            Text(title)
                .font(.caption.weight(isOn.wrappedValue ? .semibold : .medium))
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .background(
                    isOn.wrappedValue ? Color.accentColor.opacity(0.16) : Color.clear,
                    in: Capsule()
                )
                .foregroundStyle(isOn.wrappedValue ? Color.primary : Color.secondary)
                .fuelGlassCapsule(colorScheme: colorScheme)
        }
        .buttonStyle(.plain)
    }
}
