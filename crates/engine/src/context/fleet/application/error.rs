use crate::context::fleet::domain::BuildBlocker;

/// Typed error enum for the `fleet` bounded context (error-model.md).
/// Every build/scrap failure the BC can raise lives flat here.
/// Wire shape: `{ "code": "VariantName", ...fields }`.
#[derive(Debug, thiserror::Error, serde::Serialize, specta::Type, Clone)]
#[serde(tag = "code")]
pub enum FleetError {
    /// Build/preview referenced an engine not in the catalog (SHB-014).
    #[error("engine not found: {engine_id}")]
    EngineNotFound { engine_id: String },

    /// Build/preview referenced a payload not in the catalog (SHB-014).
    #[error("payload not found: {payload_id}")]
    PayloadNotFound { payload_id: String },

    /// Credits are below the combined build cost (SHB-012).
    #[error("insufficient credits: build costs {required}, have {available}")]
    InsufficientCredits { required: i64, available: i64 },

    /// Scrap referenced an unknown ship id.
    #[error("ship not found: {ship_id}")]
    ShipNotFound { ship_id: String },

    /// Scrap targeted a ship that is loading or in transit (SHB-041) — it must
    /// be unassigned (idle) first. Distinct code from `LogisticsError::ShipBusy`
    /// so the composite `TickWorldError` keeps unique discriminants
    /// (error-model.md).
    #[error("ship is in motion and cannot be scrapped")]
    ShipNotIdle,
}

/// A blocked build is refused with the matching error (SHB-012). Exhaustive on
/// purpose: a new blocker must say which error refuses the build.
impl From<BuildBlocker> for FleetError {
    fn from(blocker: BuildBlocker) -> Self {
        match blocker {
            BuildBlocker::InsufficientCredits {
                required,
                available,
            } => Self::InsufficientCredits {
                required,
                available,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, to_value};

    // Every variant must serialize with a `code` discriminator (error-model.md).
    #[test]
    fn test_fleet_error_variants_serialize_with_code() {
        assert_eq!(
            to_value(FleetError::EngineNotFound {
                engine_id: "x".into()
            })
            .unwrap(),
            json!({ "code": "EngineNotFound", "engine_id": "x" })
        );
        assert_eq!(
            to_value(FleetError::PayloadNotFound {
                payload_id: "y".into()
            })
            .unwrap(),
            json!({ "code": "PayloadNotFound", "payload_id": "y" })
        );
        assert_eq!(
            to_value(FleetError::InsufficientCredits {
                required: 570000,
                available: 0
            })
            .unwrap(),
            json!({ "code": "InsufficientCredits", "required": 570000, "available": 0 })
        );
        assert_eq!(
            to_value(FleetError::ShipNotFound {
                ship_id: "s".into()
            })
            .unwrap(),
            json!({ "code": "ShipNotFound", "ship_id": "s" })
        );
        assert_eq!(
            to_value(FleetError::ShipNotIdle).unwrap(),
            json!({ "code": "ShipNotIdle" })
        );
    }
}
