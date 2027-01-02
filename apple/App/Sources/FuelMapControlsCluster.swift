import FuelMapKit
import MapLibreKit
import Observation
import SwiftUI
import UIKit

/// Live 60/120 Hz map orientation pushed from `MapLibreView` without triggering heavy root diffs.
@Observable
@MainActor
final class LiveMapOrientation {
    var bearingDeg: Double = 0.0
    var pitchDeg: Double = 0.0
    var zoom: Double = 2.5

    var is3DPerspective: Bool { pitchDeg >= 12.0 }

    var isRotated: Bool {
        abs(CompassHeading.shortestSignedAngleToNorth(bearingDeg)) > 0.5
    }

    func update(from pose: CameraPose) {
        let normBearing = CompassHeading.normalize(pose.bearingDeg)
        if abs(bearingDeg - normBearing) > 1e-3 {
            bearingDeg = normBearing
        }
        if abs(pitchDeg - pose.pitchDeg) > 1e-3 {
            pitchDeg = pose.pitchDeg
        }
        if abs(zoom - pose.zoom) > 1e-3 {
            zoom = pose.zoom
        }
    }
}

/// Cardinal direction helpers matching FlightDeck EFB's `CompassRose`.
enum CompassHeading {
    private static let cardinals = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
    private static let spoken = ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"]

    static func normalize(_ raw: Double) -> Double {
        var v = raw.truncatingRemainder(dividingBy: 360.0)
        if v < 0.0 { v += 360.0 }
        return v
    }

    static func shortestSignedAngleToNorth(_ bearingDeg: Double) -> Double {
        let diff = (-bearingDeg).truncatingRemainder(dividingBy: 360.0)
        return (diff + 540.0).truncatingRemainder(dividingBy: 360.0) - 180.0
    }

    static func cardinal(_ bearingDeg: Double) -> String {
        let idx = Int(((normalize(bearingDeg) + 22.5) / 45.0).rounded(.down)) % 8
        return cardinals[idx]
    }

    static func spokenHeading(_ bearingDeg: Double) -> String {
        let deg = Int(normalize(bearingDeg).rounded()) % 360
        let idx = Int(((normalize(bearingDeg) + 22.5) / 45.0).rounded(.down)) % 8
        return "\(deg) degrees \(spoken[idx])"
    }
}

/// Apple Maps-style Liquid Glass floating control cluster matching the unified vertical capsule:
/// a single tall pill housing Map/Layers (`map.fill`) on top and Location/Follow below, with the
/// dynamic `2D` level circle and separate rotating `CompassRose` circle floating cleanly beneath it.
struct FuelMapControlsCluster: View {
    let liveOrientation: LiveMapOrientation
    let gestureBridge: MapLibreGestureBridge
    let circleSize: CGFloat
    let colorScheme: ColorScheme
    let isNorthLocked: Bool
    @Binding var followMode: FfiCameraFollowMode
    @Binding var projection: FfiMapProjection
    @Binding var enable3DTerrain: Bool
    @Binding var offlineMode: Bool
    @Binding var isLayersOpen: Bool
    let onCycleFollowMode: () -> Void
    let onResetCourseUpToNorth: () -> Void
    let onProjectionChanged: (FfiMapProjection) -> Void
    let onStyleSettingsChanged: () -> Void
    let onOpenOfflinePacks: () -> Void
    let onOpenBlendCalculator: () -> Void

    @Namespace private var controlsNamespace
    @State private var levelTransitionState: LevelPillState = .idle
    @State private var levelResetTask: Task<Void, Never>?

    private enum LevelPillState {
        case idle
        case flippingTo3D
        case hidingWhileFlattening
    }

    var body: some View {
        let is3DPitched = liveOrientation.is3DPerspective
        let showLevelCircle = (is3DPitched && levelTransitionState != .hidingWhileFlattening)
            || levelTransitionState == .flippingTo3D
        let showCompass = liveOrientation.isRotated || !isNorthLocked || followMode != .free

        HStack(alignment: .top, spacing: 10) {
            if isLayersOpen {
                layersPopover
                    .transition(.scale(scale: 0.92, anchor: .topTrailing).combined(with: .opacity))
            }

            FuelGlassContainer(spacing: 4) {
                VStack(spacing: FuelLayoutMetrics.circleSpacing) {
                    unifiedPrimaryCapsule

                    if showLevelCircle {
                        Button {
                            triggerFlattenTo2D()
                        } label: {
                            Text(levelTransitionState == .flippingTo3D ? "3D" : "2D")
                                .font(.system(size: 15, weight: .semibold, design: .rounded))
                                .foregroundStyle(.primary)
                                .lineLimit(1)
                                .fixedSize()
                                .contentTransition(.numericText())
                                .rotation3DEffect(
                                    .degrees(levelTransitionState == .flippingTo3D ? 360 : 0),
                                    axis: (x: 0, y: 1, z: 0),
                                    perspective: 0.45
                                )
                                .frame(width: circleSize, height: circleSize)
                                .contentShape(Circle())
                        }
                        .buttonStyle(.plain)
                        .fuelAppleMapGlassCircle(id: "fuelmap.level", in: controlsNamespace, colorScheme: colorScheme)
                        .transition(.offset(y: -48).combined(with: .scale(scale: 0.72)).combined(with: .opacity))
                        .accessibilityLabel("Look straight down, return to 2D")
                    }

                    if showCompass {
                        Button {
                            triggerResetToNorth()
                        } label: {
                            CompassRose(
                                headingDegrees: liveOrientation.bearingDeg,
                                diameter: circleSize
                            )
                            .frame(width: circleSize, height: circleSize)
                            .contentShape(Circle())
                        }
                        .buttonStyle(.plain)
                        .fuelAppleMapGlassCircle(id: "fuelmap.compass", in: controlsNamespace, colorScheme: colorScheme)
                        .transition(.offset(y: -48).combined(with: .scale(scale: 0.72)).combined(with: .opacity))
                        .accessibilityLabel("Facing \(CompassHeading.spokenHeading(liveOrientation.bearingDeg)), turn back to north")
                    }
                }
            }
            .animation(.spring(response: 0.34, dampingFraction: 0.82), value: showLevelCircle)
            .animation(.spring(response: 0.34, dampingFraction: 0.82), value: showCompass)
            .animation(.spring(response: 0.32, dampingFraction: 0.84), value: followMode)
        }
        .onChange(of: liveOrientation.is3DPerspective) { _, is3D in
            if !is3D {
                levelResetTask?.cancel()
                levelResetTask = nil
                levelTransitionState = .idle
            }
        }
        .onChange(of: liveOrientation.pitchDeg) { oldPitch, newPitch in
            if levelTransitionState == .hidingWhileFlattening, newPitch > oldPitch + 0.8 {
                levelResetTask?.cancel()
                levelResetTask = nil
                withAnimation(.spring(response: 0.34, dampingFraction: 0.82)) {
                    levelTransitionState = .idle
                }
            }
        }
    }

    /// Single seamless tall Liquid Glass capsule housing Map Layers (top) and Location/Follow (bottom).
    private var unifiedPrimaryCapsule: some View {
        let iconSize: CGFloat = circleSize < 46 ? 18.5 : 20
        return VStack(spacing: 14) {
            Button {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                withAnimation(.spring(response: 0.30, dampingFraction: 0.84)) {
                    isLayersOpen.toggle()
                }
            } label: {
                Image(systemName: isLayersOpen ? "xmark" : "map.fill")
                    .font(.system(size: iconSize, weight: .medium))
                    .foregroundStyle(isLayersOpen ? AnyShapeStyle(Color.accentColor) : AnyShapeStyle(.primary))
                    .contentTransition(.symbolEffect(.replace))
                    .frame(width: circleSize, height: circleSize)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Map layers and options")

            Button {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                onCycleFollowMode()
            } label: {
                Image(systemName: followSymbol)
                    .font(.system(size: iconSize, weight: .medium))
                    .foregroundStyle(followMode == .free ? AnyShapeStyle(.primary) : AnyShapeStyle(Color.blue))
                    .contentTransition(.symbolEffect(.replace.downUp))
                    .frame(width: circleSize, height: circleSize)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(followAccessibilityLabel)
        }
        .padding(.vertical, 6)
        .frame(width: circleSize)
        .fuelAppleMapGlassCapsule(id: "fuelmap.primary.capsule", in: controlsNamespace, colorScheme: colorScheme)
    }

    private var layersPopover: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Map Options")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.primary)

            Picker("Projection", selection: Binding(
                get: { projection },
                set: { next in
                    projection = next
                    onProjectionChanged(next)
                }
            )) {
                Text("Globe").tag(FfiMapProjection.verticalPerspective)
                Text("Flat 2D").tag(FfiMapProjection.mercator)
            }
            .pickerStyle(.segmented)

            Toggle("3D Topo Terrain", isOn: $enable3DTerrain)
                .font(.subheadline)
                .onChange(of: enable3DTerrain) { _, _ in onStyleSettingsChanged() }

            Toggle("Offline Mode", isOn: $offlineMode)
                .font(.subheadline)
                .onChange(of: offlineMode) { _, _ in onStyleSettingsChanged() }

            HStack(spacing: 8) {
                Button {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    let target = liveOrientation.is3DPerspective ? 0.0 : 52.0
                    gestureBridge.animatePitch(to: target, duration: 0.32)
                } label: {
                    Label(
                        liveOrientation.is3DPerspective ? "Flatten 2D" : "Tilt 3D",
                        systemImage: liveOrientation.is3DPerspective ? "square" : "cube"
                    )
                    .font(.caption.weight(.semibold))
                    .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)

                Button {
                    isLayersOpen = false
                    onOpenOfflinePacks()
                } label: {
                    Label("Packs", systemImage: "arrow.down.circle")
                        .font(.caption.weight(.semibold))
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }

            Button {
                isLayersOpen = false
                onOpenBlendCalculator()
            } label: {
                Label("Ethanol Blend Calculator", systemImage: "slider.horizontal.3")
                    .font(.caption.weight(.semibold))
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.small)
        }
        .padding(14)
        .frame(width: 248)
        .fuelGlassRounded(cornerRadius: 20, colorScheme: colorScheme)
    }

    private var followSymbol: String {
        switch followMode {
        case .free: "location"
        case .followNorthUp: "location.fill"
        case .drivingCourseUp: "location.north.line.fill"
        }
    }

    private var followAccessibilityLabel: String {
        switch followMode {
        case .free: "Center map on location"
        case .followNorthUp: "Switch to driving course-up mode"
        case .drivingCourseUp: "Exit driving follow mode"
        }
    }

    private func triggerFlattenTo2D() {
        levelResetTask?.cancel()
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        withAnimation(.spring(response: 0.22, dampingFraction: 0.80)) {
            levelTransitionState = .flippingTo3D
        }
        gestureBridge.animatePitch(to: 0.0, duration: 0.28)
        levelResetTask = Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(170))
            guard !Task.isCancelled else { return }
            withAnimation(.spring(response: 0.34, dampingFraction: 0.82)) {
                levelTransitionState = .hidingWhileFlattening
            }
        }
    }

    private func triggerResetToNorth() {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        withAnimation(.spring(response: 0.34, dampingFraction: 0.82)) {
            if followMode == .drivingCourseUp {
                onResetCourseUpToNorth()
            } else {
                gestureBridge.animateBearing(to: 0.0, duration: 0.34, lockNorthOnFinish: true)
            }
        }
    }
}

/// Apple Maps-inspired subtle rotating compass rose with red north needle and upright cardinal label.
private struct CompassRose: View {
    let headingDegrees: Double
    var diameter: CGFloat = 48

    var body: some View {
        let label = CompassHeading.cardinal(headingDegrees)
        let isSingleChar = label.count <= 1
        return ZStack {
            ZStack {
                ForEach(1..<16, id: \.self) { tick in
                    let isCardinal = tick.isMultiple(of: 4)
                    Capsule()
                        .fill(Color.primary.opacity(isCardinal ? 0.95 : 0.32))
                        .frame(
                            width: isCardinal ? 2.0 : 1.4,
                            height: isCardinal ? 5.5 : 4.0
                        )
                        .offset(y: -diameter * 0.39)
                        .rotationEffect(.degrees(Double(tick) * 22.5))
                }
                TrianglePointer()
                    .fill(Color(red: 1.0, green: 0.231, blue: 0.188))
                    .frame(width: 5.5, height: 5.0)
                    .offset(y: -diameter * 0.39)
            }
            .rotationEffect(.degrees(-headingDegrees))

            Text(label)
                .font(.system(size: isSingleChar ? 19.0 : 13.5, weight: isSingleChar ? .regular : .medium))
                .foregroundStyle(.primary)
                .lineLimit(1)
                .fixedSize()
        }
        .frame(width: diameter, height: diameter)
        .transaction { $0.animation = nil }
    }
}

private struct TrianglePointer: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.midX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
        path.closeSubpath()
        return path
    }
}
