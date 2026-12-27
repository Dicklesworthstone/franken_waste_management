//! Physical checks shared by direct W0 reads and the recovery calculation.

use super::{
    PackClaim, Ratio, W0_GAS_STP, WastedbRefusal, WastedbResult, codes, parse_exact_decimal_ratio,
};

impl PackClaim {
    /// A sum of one is meaningful only for shares of the same population.
    /// Check the identity independently of whether there is enough evidence
    /// to use the estimate as a point (for example, an unstated upper bound).
    pub(super) fn check_w0_fraction(&self) -> WastedbResult<()> {
        let invalid = |code, why: &str| {
            WastedbRefusal::new(
                code,
                format!("W0 composition member {:?}: {why}", self.claim_id),
            )
        };
        if self.is_authority_parameter() {
            return Err(invalid(
                codes::REF_AUTHORITY_AS_MEASUREMENT,
                "an authority parameter cannot supply a mass fraction",
            ));
        }
        if self.property != "component_mass_fraction_as_generated" {
            return Err(invalid(
                codes::REF_COMPOSITION_UNCLOSED,
                "expected a component mass fraction as generated",
            ));
        }
        if self.basis != "as_generated_wet" {
            return Err(invalid(codes::REF_BASIS_SWAP, "expected as_generated_wet"));
        }
        let axes = self.axis_map();
        let (Some(year), Some(region)) = (axes.get("year"), axes.get("region")) else {
            return Err(invalid(
                codes::REF_MISSING_BASIS_OR_AXIS,
                "a fraction needs both year and region",
            ));
        };
        // A state or season on just one member narrows its population.
        // Ordering and whitespace do not change the declared coordinates.
        if axes.len() != 2
            || self.family != "msw_composition_2018"
            || self.unit != "kg/kg"
            || year != "2018"
            || region != "US"
        {
            return Err(invalid(
                codes::REF_OUTSIDE_VALIDITY,
                "expected msw_composition_2018 in kg/kg with only year=2018 and region=US",
            ));
        }
        Ok(())
    }

    /// Validate a selected W0 estimate before point use. Callers must first
    /// select it through `WasteMaterialBundle::query` to bind its conditions,
    /// evidence class and indispensable attachments.
    pub fn w0_point_value(&self) -> WastedbResult<Ratio> {
        let outside = |reason: &str| {
            WastedbRefusal::new(
                codes::REF_OUTSIDE_VALIDITY,
                format!(
                    "W0 claim {:?} for {}: {reason}",
                    self.claim_id, self.property
                ),
            )
        };
        let axes = self.axis_map();
        let axis = |key: &str| axes.get(key).map(String::as_str);
        let expected = match (self.property.as_str(), self.basis.as_str()) {
            ("component_mass_fraction_as_generated", "as_generated_wet")
                if axis("year") == Some("2018") && axis("region") == Some("US") =>
            {
                "kg/kg"
            }
            ("moisture_content_wet_basis", "wet_mass")
                if axis("moisture_basis_known") == Some("true") =>
            {
                "kg/kg"
            }
            ("doc_per_wet_mass", "wet_mass") | ("volatile_solids_per_dry_mass", "dry_mass")
                if axis("mass_basis_known") == Some("true") =>
            {
                "kg/kg"
            }
            ("prohibitives_max_mass_fraction", "as_received_wet")
            | ("residual_copper_max_mass_fraction", "dry_mass")
                if axis("limit") == Some("max") && axis("grade").is_some() =>
            {
                "kg/kg"
            }
            ("bmp_per_dry_mass", "dry_mass")
                if axis("mass_basis_known") == Some("true") && axis("stp") == Some(W0_GAS_STP) =>
            {
                "m3_CH4/Mg"
            }
            ("solid_density_intrinsic", "solid_crystal")
                if axis("density_class") == Some("solid_intrinsic") =>
            {
                "kg/m3"
            }
            (property, "as_received_wet" | "as_received_dry")
                if matches!(
                    axis("volume_state"),
                    Some("loose" | "cart" | "in_truck_compacted" | "baled")
                ) && property.strip_prefix("bulk_density_") == axis("volume_state")
                    && !self.is_solid_false_friend() =>
            {
                "kg/m3"
            }
            _ => {
                return Err(outside(
                    "unsupported property, basis or conditions for point use",
                ));
            }
        };
        if self.unit != expected {
            return Err(outside(&format!(
                "expected {expected}, found {:?}",
                self.unit
            )));
        }
        // A binary float can round 1.000000000000000001 to one or a tiny
        // negative decimal to zero. Check both bounds as exact rationals.
        let exact = |s: &str| parse_exact_decimal_ratio(s).map_err(|e| outside(&e.cause));
        let value = exact(&self.value)?;
        let low = exact(&self.uncertainty_low)?;
        let high = exact(&self.uncertainty_high)?;
        if low.is_negative()
            || low > value
            || value > high
            || (expected == "kg/kg" && high > Ratio::ONE)
            || (expected == "kg/m3" && (low == Ratio::ZERO || low == high))
        {
            return Err(outside(&format!(
                "invalid estimate {value} or interval [{low}, {high}]"
            )));
        }
        Ok(value)
    }
}
