//! Ethanol blend / mix calculator for E30, E50, and custom flex-fuel targets.

use serde::{Deserialize, Serialize};

use crate::error::FuelMapError;

/// Inputs describing the tank state and pump ethanol concentrations.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlendInput {
    /// Total tank capacity in U.S. gallons.
    pub tank_gallons: f64,
    /// Current fuel volume in the tank in U.S. gallons.
    pub current_gallons: f64,
    /// Ethanol percentage currently in the tank (`0.0..=100.0`).
    pub current_e_pct: f64,
    /// Desired resulting ethanol percentage (`0.0..=100.0`).
    pub target_e_pct: f64,
    /// Pump ethanol percentage of the E85 dispenser (e.g., `70.0` winter, `83.0` summer).
    pub e85_pump_e_pct: f64,
    /// Pump ethanol percentage of the base gasoline dispenser (e.g., `10.0` for E10, `0.0` E0).
    pub base_gas_e_pct: f64,
}

/// Exact volumes to dispense to achieve (or come closest to) the target ethanol blend.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlendPlan {
    /// Gallons of high-blend E85 to add.
    pub add_e85_gallons: f64,
    /// Gallons of base pump gasoline to add.
    pub add_base_gas_gallons: f64,
    /// Resulting total fuel volume in the tank.
    pub final_gallons: f64,
    /// Resulting ethanol percentage achieved (`0.0..=100.0`).
    pub achieved_e_pct: f64,
    /// `true` when the tank cannot reach the exact target without draining fuel first.
    pub clamped: bool,
}

fn validate_pct(value: f64, label: &str) -> Result<(), FuelMapError> {
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return Err(FuelMapError::InvalidInput(format!(
            "{label} must be within 0..=100"
        )));
    }
    Ok(())
}

/// Computes exact E85 and base-gasoline fill volumes to hit `input.target_e_pct` when filling
/// the remaining tank headroom.
///
/// # Errors
///
/// Returns [`FuelMapError::InvalidInput`] if volumes are negative, exceed tank capacity,
/// percentages fall outside `0..=100`, or `e85_pump_e_pct <= base_gas_e_pct`.
pub fn calculate_blend(input: BlendInput) -> Result<BlendPlan, FuelMapError> {
    if !input.tank_gallons.is_finite() || input.tank_gallons <= 0.0 {
        return Err(FuelMapError::InvalidInput(
            "tank_gallons must be > 0".to_owned(),
        ));
    }
    if !input.current_gallons.is_finite()
        || input.current_gallons < 0.0
        || input.current_gallons > input.tank_gallons
    {
        return Err(FuelMapError::InvalidInput(
            "current_gallons must be within 0..=tank_gallons".to_owned(),
        ));
    }
    validate_pct(input.current_e_pct, "current_e_pct")?;
    validate_pct(input.target_e_pct, "target_e_pct")?;
    validate_pct(input.e85_pump_e_pct, "e85_pump_e_pct")?;
    validate_pct(input.base_gas_e_pct, "base_gas_e_pct")?;
    let spread = input.e85_pump_e_pct - input.base_gas_e_pct;
    if spread <= 0.0 {
        return Err(FuelMapError::InvalidInput(
            "e85_pump_e_pct must be greater than base_gas_e_pct".to_owned(),
        ));
    }

    let add_total = input.tank_gallons - input.current_gallons;
    let current_ethanol = input.current_gallons * input.current_e_pct;
    let target_ethanol = input.tank_gallons * input.target_e_pct;
    let raw_e85 = (target_ethanol - current_ethanol - add_total * input.base_gas_e_pct) / spread;
    let add_e85 = raw_e85.clamp(0.0, add_total);
    let clamped = (add_e85 - raw_e85).abs() > 1e-9;
    let add_base = (add_total - add_e85).max(0.0);
    let final_ethanol =
        current_ethanol + add_e85 * input.e85_pump_e_pct + add_base * input.base_gas_e_pct;

    Ok(BlendPlan {
        add_e85_gallons: add_e85,
        add_base_gas_gallons: add_base,
        final_gallons: input.tank_gallons,
        achieved_e_pct: final_ethanol / input.tank_gallons,
        clamped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_e50_mix_from_quarter_tank_e10() {
        let plan = calculate_blend(BlendInput {
            tank_gallons: 16.0,
            current_gallons: 4.0,
            current_e_pct: 10.0,
            target_e_pct: 50.0,
            e85_pump_e_pct: 85.0,
            base_gas_e_pct: 10.0,
        });
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert!(!p.clamped);
            assert!((p.achieved_e_pct - 50.0).abs() < 1e-6);
            assert!((p.add_e85_gallons + p.add_base_gas_gallons - 12.0).abs() < 1e-6);
            assert!((p.add_e85_gallons - 8.533_333_333).abs() < 1e-4);
        }
    }

    #[test]
    fn clamps_when_tank_already_too_high() {
        let plan = calculate_blend(BlendInput {
            tank_gallons: 15.0,
            current_gallons: 12.0,
            current_e_pct: 70.0,
            target_e_pct: 30.0,
            e85_pump_e_pct: 85.0,
            base_gas_e_pct: 10.0,
        });
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert!(p.clamped);
            assert!((p.add_e85_gallons).abs() < 1e-9);
            assert!((p.add_base_gas_gallons - 3.0).abs() < 1e-6);
            assert!((p.achieved_e_pct - 58.0).abs() < 1e-6);
        }
    }
}
