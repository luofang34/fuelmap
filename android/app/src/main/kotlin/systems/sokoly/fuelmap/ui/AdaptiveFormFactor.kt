package systems.sokoly.fuelmap.ui

import android.app.Activity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.window.layout.FoldingFeature
import androidx.window.layout.WindowInfoTracker
import androidx.window.layout.WindowMetricsCalculator

enum class FuelMapFormFactor {
    /** Samsung Galaxy Z Fold 6 cover display (`< 380.dp` width). */
    FoldCover,

    /** Sony Xperia 1 IV or tall 21:9 compact phones (`380..599.dp` width, aspect `>= 2.0`). */
    TallCompact,

    /** Standard compact Android phones. */
    CompactPhone,

    /** Samsung Galaxy Z Fold 6 unfolded flat (`600..839.dp`). */
    FoldUnfolded,

    /** Samsung Galaxy Z Fold 6 half-folded in Book mode (vertical hinge). */
    FoldBook,

    /** Samsung Galaxy Z Fold 6 half-folded in Tabletop mode (horizontal hinge). */
    FoldTabletop,

    /** Google Pixel Tablet / large landscape slate (`>= 840.dp`). */
    Tablet,
}

data class FuelMapLayoutSpec(
    val formFactor: FuelMapFormFactor,
    val isCompactSearch: Boolean,
    val searchMaxWidth: Dp,
    val controlSize: Dp,
    val edgeInset: Dp,
    val inspectorWidth: Dp?,
    val hingeSizeDp: Dp,
    val isTabletopSplit: Boolean,
    val isBookSplit: Boolean,
)

@Composable
fun AdaptiveFormFactorProvider(
    activity: Activity,
    content: @Composable (FuelMapLayoutSpec) -> Unit,
) {
    val density = LocalDensity.current
    val tracker = remember(activity) { WindowInfoTracker.getOrCreate(activity) }
    val layoutInfo by remember(tracker, activity) {
        tracker.windowLayoutInfo(activity)
    }.collectAsState(initial = null)

    val bounds = remember(activity, layoutInfo) {
        WindowMetricsCalculator.getOrCreate().computeCurrentWindowMetrics(activity).bounds
    }
    val widthDp = with(density) { bounds.width().toDp().value }
    val heightDp = with(density) { bounds.height().toDp().value }
    val aspect = if (widthDp > 0f) heightDp / widthDp else 1f
    val fold = layoutInfo?.displayFeatures?.filterIsInstance<FoldingFeature>()?.firstOrNull()

    val spec = remember(widthDp, heightDp, fold) {
        when {
            fold != null && fold.state == FoldingFeature.State.HALF_OPENED &&
                fold.orientation == FoldingFeature.Orientation.HORIZONTAL -> FuelMapLayoutSpec(
                formFactor = FuelMapFormFactor.FoldTabletop,
                isCompactSearch = false,
                searchMaxWidth = 340.dp,
                controlSize = 46.dp,
                edgeInset = 12.dp,
                inspectorWidth = null,
                hingeSizeDp = with(density) { fold.bounds.height().toDp() },
                isTabletopSplit = true,
                isBookSplit = false,
            )

            fold != null && fold.state == FoldingFeature.State.HALF_OPENED &&
                fold.orientation == FoldingFeature.Orientation.VERTICAL -> FuelMapLayoutSpec(
                formFactor = FuelMapFormFactor.FoldBook,
                isCompactSearch = false,
                searchMaxWidth = 300.dp,
                controlSize = 46.dp,
                edgeInset = 12.dp,
                inspectorWidth = null,
                hingeSizeDp = with(density) { fold.bounds.width().toDp() },
                isTabletopSplit = false,
                isBookSplit = true,
            )

            widthDp >= 840f -> FuelMapLayoutSpec(
                formFactor = FuelMapFormFactor.Tablet,
                isCompactSearch = false,
                searchMaxWidth = 360.dp,
                controlSize = 48.dp,
                edgeInset = 16.dp,
                inspectorWidth = 380.dp,
                hingeSizeDp = 0.dp,
                isTabletopSplit = false,
                isBookSplit = false,
            )

            widthDp >= 600f -> FuelMapLayoutSpec(
                formFactor = FuelMapFormFactor.FoldUnfolded,
                isCompactSearch = false,
                searchMaxWidth = 320.dp,
                controlSize = 48.dp,
                edgeInset = 14.dp,
                inspectorWidth = 340.dp,
                hingeSizeDp = 0.dp,
                isTabletopSplit = false,
                isBookSplit = false,
            )

            widthDp < 380f -> FuelMapLayoutSpec(
                formFactor = FuelMapFormFactor.FoldCover,
                isCompactSearch = true,
                searchMaxWidth = 320.dp,
                controlSize = 44.dp,
                edgeInset = 8.dp,
                inspectorWidth = null,
                hingeSizeDp = 0.dp,
                isTabletopSplit = false,
                isBookSplit = false,
            )

            aspect >= 2.0f -> FuelMapLayoutSpec(
                formFactor = FuelMapFormFactor.TallCompact,
                isCompactSearch = true,
                searchMaxWidth = 340.dp,
                controlSize = 44.dp,
                edgeInset = 10.dp,
                inspectorWidth = null,
                hingeSizeDp = 0.dp,
                isTabletopSplit = false,
                isBookSplit = false,
            )

            else -> FuelMapLayoutSpec(
                formFactor = FuelMapFormFactor.CompactPhone,
                isCompactSearch = true,
                searchMaxWidth = 340.dp,
                controlSize = 44.dp,
                edgeInset = 10.dp,
                inspectorWidth = null,
                hingeSizeDp = 0.dp,
                isTabletopSplit = false,
                isBookSplit = false,
            )
        }
    }
    content(spec)
}
