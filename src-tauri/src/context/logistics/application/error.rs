use crate::shared::domain::Tier;

/// Typed error enum for the `logistics` bounded context (error-model.md).
/// Every variant the BC can raise — aggregate-invariant violations and
/// service-layer lookup/state errors — live flat in this single enum.
/// Wire shape: `{ "code": "VariantName", ...fields }`.
#[derive(Debug, thiserror::Error, serde::Serialize, specta::Type, Clone)]
#[serde(tag = "code")]
pub enum LogisticsError {
    #[error("ship not found: {ship_id}")]
    ShipNotFound { ship_id: String },

    #[error("line not found: {line_id}")]
    LineNotFound { line_id: String },

    /// Ship is currently loading or in transit and cannot be assigned
    /// to a new line (LIN-013).
    #[error("ship is already in motion")]
    ShipBusy,

    /// Ship's current body is not one of the line's stops (LIN-014).
    #[error("ship is not at a stop on the requested line: ship is at {ship_body_id}")]
    ShipNotAtLineStop {
        ship_body_id: String,
        /// The body's display name, so the refusal can be shown as sent.
        ship_body_name: String,
    },

    /// Ship's class tier is below the line's required tier (LIN-012).
    #[error("ship class {ship_class} is below the required tier {required_tier}")]
    TierTooLow {
        ship_class: Tier,
        required_tier: Tier,
    },

    /// Attempt to unassign a ship that is not assigned to any line (LIN-043).
    #[error("ship {ship_id} is not assigned to a line")]
    ShipNotAssigned { ship_id: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verify every LogisticsError variant serializes with a `code` field so
    // the FE can narrow on `error.code` (error-model.md wire-shape contract).
    #[test]
    fn test_logistics_error_variants_serialize_with_code() {
        use serde_json::{json, to_value};

        assert_eq!(
            to_value(LogisticsError::ShipNotFound {
                ship_id: "s1".into()
            })
            .unwrap(),
            json!({ "code": "ShipNotFound", "ship_id": "s1" })
        );

        assert_eq!(
            to_value(LogisticsError::LineNotFound {
                line_id: "l1".into()
            })
            .unwrap(),
            json!({ "code": "LineNotFound", "line_id": "l1" })
        );

        assert_eq!(
            to_value(LogisticsError::ShipBusy).unwrap(),
            json!({ "code": "ShipBusy" })
        );

        assert_eq!(
            to_value(LogisticsError::ShipNotAtLineStop {
                ship_body_id: "earth".into(),
                ship_body_name: "Earth".into()
            })
            .unwrap(),
            json!({ "code": "ShipNotAtLineStop", "ship_body_id": "earth", "ship_body_name": "Earth" })
        );

        assert_eq!(
            to_value(LogisticsError::TierTooLow {
                ship_class: Tier::Ferry,
                required_tier: Tier::Lunar
            })
            .unwrap(),
            json!({ "code": "TierTooLow", "ship_class": "ferry", "required_tier": "lunar" })
        );

        assert_eq!(
            to_value(LogisticsError::ShipNotAssigned {
                ship_id: "s1".into()
            })
            .unwrap(),
            json!({ "code": "ShipNotAssigned", "ship_id": "s1" })
        );
    }
}
