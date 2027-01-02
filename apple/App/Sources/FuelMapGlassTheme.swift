import SwiftUI

/// Responsive layout metrics ported from FlightDeck EFB `PadLayoutMetrics` for iPhone & iPadOS.
enum FuelLayoutMetrics {
    static let compactBreakpoint: CGFloat = 580
    static let compactEdgeInset: CGFloat = 10
    static let regularEdgeInset: CGFloat = 14
    static let compactButtonSize: CGFloat = 44
    static let regularButtonSize: CGFloat = 48
    static let topControlHeight: CGFloat = 44
    static let circleSpacing: CGFloat = 8

    static func isCompact(width: CGFloat) -> Bool {
        width < compactBreakpoint
    }

    static func edgeInset(width: CGFloat) -> CGFloat {
        isCompact(width: width) ? compactEdgeInset : regularEdgeInset
    }

    static func mapCircleSize(width: CGFloat) -> CGFloat {
        isCompact(width: width) ? compactButtonSize : regularButtonSize
    }

    /// Concentric top-bar insets aligned to display bezel curvature (`R_inner 22 pt + inset ≈ R_outer`).
    static func topBarInset(isCompact: Bool, hasTrailingStatusPill: Bool) -> EdgeInsets {
        if hasTrailingStatusPill {
            return EdgeInsets(top: 14, leading: 16, bottom: 0, trailing: 12)
        }
        if isCompact {
            return EdgeInsets(top: 8, leading: 12, bottom: 0, trailing: 12)
        }
        return EdgeInsets(top: 12, leading: 16, bottom: 0, trailing: 16)
    }
}

/// Hosts grouped Liquid Glass controls on iOS 26+ while rendering cleanly on iOS 17–25.
struct FuelGlassContainer<Content: View>: View {
    var spacing: CGFloat = 8
    @ViewBuilder let content: () -> Content

    var body: some View {
        if #available(iOS 26.0, *) {
            GlassEffectContainer(spacing: spacing) {
                content()
            }
        } else {
            content()
        }
    }
}

extension View {
    /// Pure Apple Maps-style Liquid Glass circle on iOS 26+ with `.regularMaterial` fallback.
    @ViewBuilder
    func fuelAppleMapGlassCircle(
        id: String,
        in namespace: Namespace.ID,
        colorScheme: ColorScheme,
        interactive: Bool = true
    ) -> some View {
        if #available(iOS 26.0, *) {
            let glass: Glass = interactive ? .regular.interactive() : .regular
            self
                .glassEffect(glass, in: .circle)
                .glassEffectID(id, in: namespace)
                .glassEffectTransition(.matchedGeometry)
                .environment(\.colorScheme, colorScheme)
        } else {
            self
                .background(.regularMaterial, in: Circle())
                .overlay(Circle().strokeBorder(Color.primary.opacity(0.12), lineWidth: 0.6))
                .shadow(color: .black.opacity(0.18), radius: 6, y: 2)
                .environment(\.colorScheme, colorScheme)
        }
    }

    /// Adaptive Liquid Glass capsule aligned with system Light/Dark map appearance and native tint.
    @ViewBuilder
    func fuelGlassCapsule(
        colorScheme: ColorScheme,
        tint: Color? = nil,
        interactive: Bool = true
    ) -> some View {
        if #available(iOS 26.0, *) {
            let base: Glass = tint.map { Glass.regular.tint($0) } ?? .regular
            let glass: Glass = interactive ? base.interactive() : base
            self
                .glassEffect(glass, in: .capsule)
                .environment(\.colorScheme, colorScheme)
        } else {
            self
                .background(.regularMaterial, in: Capsule())
                .background {
                    if let tint {
                        Capsule().fill(tint)
                    }
                }
                .overlay(Capsule().strokeBorder(Color.primary.opacity(0.12), lineWidth: 0.6))
                .shadow(color: .black.opacity(0.18), radius: 6, y: 2)
                .environment(\.colorScheme, colorScheme)
        }
    }

    /// Unified Apple Maps-style Liquid Glass capsule participating in a matched-geometry container.
    @ViewBuilder
    func fuelAppleMapGlassCapsule(
        id: String,
        in namespace: Namespace.ID,
        colorScheme: ColorScheme,
        interactive: Bool = true
    ) -> some View {
        if #available(iOS 26.0, *) {
            let glass: Glass = interactive ? .regular.interactive() : .regular
            self
                .glassEffect(glass, in: .capsule)
                .glassEffectID(id, in: namespace)
                .glassEffectTransition(.matchedGeometry)
                .environment(\.colorScheme, colorScheme)
        } else {
            self
                .background(.regularMaterial, in: Capsule())
                .overlay(Capsule().strokeBorder(Color.primary.opacity(0.12), lineWidth: 0.6))
                .shadow(color: .black.opacity(0.18), radius: 6, y: 2)
                .environment(\.colorScheme, colorScheme)
        }
    }

    /// Adaptive Liquid Glass rounded card surface for anchored popovers and search results.
    @ViewBuilder
    func fuelGlassRounded(
        cornerRadius: CGFloat = 20,
        colorScheme: ColorScheme,
        interactive: Bool = false
    ) -> some View {
        if #available(iOS 26.0, *) {
            let glass: Glass = interactive ? .regular.interactive() : .regular
            self
                .glassEffect(glass, in: .rect(cornerRadius: cornerRadius, style: .continuous))
                .environment(\.colorScheme, colorScheme)
        } else {
            self
                .background(
                    .regularMaterial,
                    in: RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                        .strokeBorder(Color.primary.opacity(0.12), lineWidth: 0.6)
                )
                .shadow(color: .black.opacity(0.24), radius: 12, y: 4)
                .environment(\.colorScheme, colorScheme)
        }
    }
}
