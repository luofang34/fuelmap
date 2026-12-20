import FuelMapKit
import SwiftUI

struct FuelFilterBar: View {
    @Binding var selectedFuels: Set<FfiFuelType>
    @Binding var publicOnly: Bool
    @Binding var open24hOnly: Bool

    private let fuels: [(FfiFuelType, String)] = [
        (.e85, "E85"),
        (.e15, "E15"),
        (.e50, "E50+"),
        (.biodiesel, "BD"),
        (.renewableDiesel, "RD"),
    ]

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(fuels, id: \.0) { fuel, label in
                    let isOn = selectedFuels.contains(fuel)
                    Button(label) {
                        if isOn {
                            selectedFuels.remove(fuel)
                        } else {
                            selectedFuels.insert(fuel)
                        }
                    }
                    .font(.subheadline.weight(.semibold))
                    .padding(.horizontal, 12)
                    .padding(.vertical, 7)
                    .background(isOn ? Color.accentColor : Color(.secondarySystemBackground), in: Capsule())
                    .foregroundStyle(isOn ? Color.white : Color.primary)
                }

                Toggle("Public", isOn: $publicOnly)
                    .toggleStyle(.button)
                    .font(.subheadline)
                Toggle("24h", isOn: $open24hOnly)
                    .toggleStyle(.button)
                    .font(.subheadline)
            }
        }
    }
}
