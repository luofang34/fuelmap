import FuelMapKit
import SwiftUI

/// Thin SwiftUI fuel filter bar using grouped native Liquid Glass capsules reading canonical
/// labels and RGB colors directly from Rust (`engine.fuelDescriptors()`).
struct FuelFilterBar: View {
    let descriptors: [FfiFuelDescriptor]
    @Binding var selectedFuels: Set<FfiFuelType>
    @Binding var publicOnly: Bool
    @Binding var open24hOnly: Bool
    var colorScheme: ColorScheme = .dark
    var onOpenBlendCalculator: (() -> Void)? = nil

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            FuelGlassContainer(spacing: 8) {
                HStack(spacing: 8) {
                    ForEach(descriptors, id: \.fuel) { desc in
                        let isOn = selectedFuels.contains(desc.fuel)
                        let dotColor = Color(
                            red: Double(desc.colorR) / 255.0,
                            green: Double(desc.colorG) / 255.0,
                            blue: Double(desc.colorB) / 255.0
                        )
                        Button {
                            withAnimation(.spring(response: 0.25, dampingFraction: 0.86)) {
                                if isOn {
                                    selectedFuels.remove(desc.fuel)
                                } else {
                                    selectedFuels.insert(desc.fuel)
                                }
                            }
                        } label: {
                            HStack(spacing: 5) {
                                Circle()
                                    .fill(dotColor.opacity(isOn ? 1.0 : 0.38))
                                    .frame(width: 6.5, height: 6.5)
                                Text(desc.shortLabel)
                                    .font(.system(size: 13, weight: isOn ? .semibold : .medium))
                                    .lineLimit(1)
                            }
                            .padding(.horizontal, 12)
                            .frame(height: 36)
                            .foregroundStyle(isOn ? Color.primary : Color.secondary)
                            .contentShape(Capsule())
                            .fuelGlassCapsule(
                                colorScheme: colorScheme,
                                tint: isOn ? dotColor.opacity(0.22) : nil
                            )
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(desc.displayName)
                    }

                    filterToggleChip(title: "Public", isOn: $publicOnly)
                    filterToggleChip(title: "24h", isOn: $open24hOnly)

                    if let onOpenBlendCalculator {
                        Button {
                            onOpenBlendCalculator()
                        } label: {
                            Label("Mix", systemImage: "slider.horizontal.3")
                                .font(.system(size: 13, weight: .medium))
                                .lineLimit(1)
                                .padding(.horizontal, 12)
                                .frame(height: 36)
                                .foregroundStyle(.primary)
                                .contentShape(Capsule())
                                .fuelGlassCapsule(colorScheme: colorScheme)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Ethanol blend calculator")
                    }
                }
            }
            .padding(.vertical, 4)
        }
        .contentMargins(.leading, 2, for: .scrollContent)
        .contentMargins(.trailing, 18, for: .scrollContent)
        .mask {
            HStack(spacing: 0) {
                Color.black
                LinearGradient(
                    colors: [.black, .clear],
                    startPoint: .leading,
                    endPoint: .trailing
                )
                .frame(width: 20)
            }
        }
        .frame(height: FuelLayoutMetrics.topControlHeight)
    }

    private func filterToggleChip(title: String, isOn: Binding<Bool>) -> some View {
        Button {
            withAnimation(.spring(response: 0.25, dampingFraction: 0.86)) {
                isOn.wrappedValue.toggle()
            }
        } label: {
            Text(title)
                .font(.system(size: 13, weight: isOn.wrappedValue ? .semibold : .medium))
                .lineLimit(1)
                .padding(.horizontal, 12)
                .frame(height: 36)
                .foregroundStyle(isOn.wrappedValue ? Color.primary : Color.secondary)
                .contentShape(Capsule())
                .fuelGlassCapsule(
                    colorScheme: colorScheme,
                    tint: isOn.wrappedValue ? Color.accentColor.opacity(0.22) : nil
                )
        }
        .buttonStyle(.plain)
    }
}
