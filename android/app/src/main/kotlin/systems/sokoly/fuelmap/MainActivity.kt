package systems.sokoly.fuelmap

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.lifecycle.viewmodel.compose.viewModel
import systems.sokoly.fuelmap.ui.AdaptiveFormFactorProvider
import systems.sokoly.fuelmap.ui.FuelMapScreen
import systems.sokoly.fuelmap.ui.FuelMapTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent {
            FuelMapTheme {
                AdaptiveFormFactorProvider(activity = this) { layoutSpec ->
                    val vm: FuelMapViewModel = viewModel()
                    FuelMapScreen(viewModel = vm, layout = layoutSpec)
                }
            }
        }
    }
}
