import FuelMapKit
import SwiftUI

struct BlendCalculatorSheet: View {
    let engine: FuelMapEngine

    @State private var tankGallons = 16.0
    @State private var currentGallons = 4.0
    @State private var currentEPct = 10.0
    @State private var targetEPct = 50.0
    @State private var e85PumpPct = 80.0
    @State private var baseGasPct = 10.0

    var body: some View {
        NavigationStack {
            Form {
                Section("Tank & Target") {
                    SliderRow(label: "Tank Size (gal)", value: $tankGallons, range: 5...40, step: 0.5)
                    SliderRow(label: "Current Fill (gal)", value: $currentGallons, range: 0...tankGallons, step: 0.5)
                    SliderRow(label: "Current E%", value: $currentEPct, range: 0...85, step: 1)
                    SliderRow(label: "Target E%", value: $targetEPct, range: 10...85, step: 1)
                }
                Section("Pump Ratings") {
                    SliderRow(label: "E85 Pump E%", value: $e85PumpPct, range: 51...90, step: 1)
                    SliderRow(label: "Base Gas E%", value: $baseGasPct, range: 0...15, step: 1)
                }
                if let plan = computedPlan {
                    Section("Fill Instructions") {
                        LabeledContent("Add E85", value: String(format: "%.2f gal", plan.addE85Gallons))
                        LabeledContent("Add Base Gas", value: String(format: "%.2f gal", plan.addBaseGasGallons))
                        LabeledContent("Resulting Blend", value: String(format: "E%.1f", plan.achievedEPct))
                        if plan.clamped {
                            Text("Target cannot be reached exactly without draining fuel first.")
                                .font(.caption)
                                .foregroundStyle(.orange)
                        }
                    }
                }
            }
            .navigationTitle("Ethanol Blend")
        }
    }

    private var computedPlan: FfiBlendPlan? {
        try? engine.calculateEthanolBlend(
            input: FfiBlendInput(
                tankGallons: tankGallons,
                currentGallons: min(currentGallons, tankGallons),
                currentEPct: currentEPct,
                targetEPct: targetEPct,
                e85PumpEPct: e85PumpPct,
                baseGasEPct: baseGasPct
            )
        )
    }
}

private struct SliderRow: View {
    let label: String
    @Binding var value: Double
    let range: ClosedRange<Double>
    let step: Double

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(label)
                Spacer()
                Text(String(format: "%.1f", value))
                    .foregroundStyle(.secondary)
                    .monospacedDigit()
            }
            Slider(value: $value, in: range, step: step)
        }
    }
}
