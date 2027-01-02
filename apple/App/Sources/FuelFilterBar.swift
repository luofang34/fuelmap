import FuelMapKit
import SwiftUI

struct FuelFilterBar: View {
    @Binding var selectedFuels: Set<FfiFuelType>
    @Binding var publicOnly: Bool
    @Binding var open24hOnly: Bool
    var colorScheme: ColorScheme = .dark
    var onOpenBlendCalculator: (() -> Void)? = nil

    private let fuels: [(FfiFuelType, String)] = [
        (.e85, "E85"),
        (.e15, "E15"),
        (.e50, "E50+"),
        (.biodiesel, "BD"),
        (.renewableDiesel, "RD"),
    ]

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(fuels, id: \.0) { fuel, label in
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
                        Text(label)
                            .font(.caption.weight(.bold))
                            .padding(.horizontal, 11)
                            .padding(.vertical, 7)
                            .background(
                                isOn ? Color.accentColor.opacity(0.92) : Color.clear,
                                in: Capsule()
                            )
                            .foregroundStyle(isOn ? Color.white : Color.primary)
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
                            .font(.caption.weight(.semibold))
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
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .background(
                    isOn.wrappedValue ? Color.accentColor.opacity(0.24) : Color.clear,
                    in: Capsule()
                )
                .foregroundStyle(isOn.wrappedValue ? Color.accentColor : Color.primary)
                .fuelGlassCapsule(colorScheme: colorScheme)
        }
        .buttonStyle(.plain)
    }
}
