use serde::{Deserialize, Serialize};

use super::Credits;

/// How a body's price for the resource answers its stock (MKT-020): the base
/// price at the target stock, twice it at half the target, half at double —
/// kept between a floor and a ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceRule {
    pub base_price: i64,
    pub target_stock: u32,
    pub floor: i64,
    pub ceiling: i64,
}

impl PriceRule {
    /// The price of one unit at a body holding `stock` (MKT-020, MKT-021);
    /// the highest price when it holds none (MKT-022).
    pub fn price(&self, stock: u32) -> Credits {
        if stock == 0 {
            return Credits::new(self.ceiling);
        }
        let raw = self.base_price.saturating_mul(i64::from(self.target_stock)) / i64::from(stock);
        Credits::new(raw.clamp(self.floor, self.ceiling))
    }
}

/// The resource at one body (MKT-010): how much is there, and how much the
/// body makes (positive) or uses (negative) each tick.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct Market {
    pub body_id: String,
    pub stock: u32,
    pub flow_per_tick: i32,
    /// The stock one tick ago, for the direction the price moved (MKT-023).
    /// Absent from the seed: a new game starts with no movement.
    #[serde(default)]
    pub previous_stock: Option<u32>,
}

impl Market {
    /// One tick passes (MKT-011): the body makes or uses its flow. The stock
    /// never goes below zero nor above `max_stock`.
    pub fn advance(&mut self, max_stock: u32) {
        self.previous_stock = Some(self.stock);
        let flowed = i64::from(self.stock) + i64::from(self.flow_per_tick);
        self.stock = u32::try_from(flowed.clamp(0, i64::from(max_stock))).unwrap_or(max_stock);
    }

    /// Take up to `wanted` units out (MKT-030); answers how many were there.
    pub fn take(&mut self, wanted: u32) -> u32 {
        let taken = wanted.min(self.stock);
        self.stock -= taken;
        taken
    }

    /// Put `units` in (MKT-033), up to `max_stock`.
    pub fn put(&mut self, units: u32, max_stock: u32) {
        self.stock = self.stock.saturating_add(units).min(max_stock);
    }

    /// Which way the price moved since the last tick (MKT-023). Scarcer is
    /// dearer, so the price moves against the stock.
    pub fn trend(&self, rule: &PriceRule) -> Trend {
        let now = rule.price(self.stock).value();
        let before = rule
            .price(self.previous_stock.unwrap_or(self.stock))
            .value();
        match now.cmp(&before) {
            std::cmp::Ordering::Greater => Trend::Up,
            std::cmp::Ordering::Less => Trend::Down,
            std::cmp::Ordering::Equal => Trend::Steady,
        }
    }
}

/// The direction a price moved over the last tick. Wire: lowercase.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Trend {
    Up,
    Down,
    Steady,
}

/// What a freighter holds on a leg (MKT-030): how many units, and the unit
/// price at the body it loaded at.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct Cargo {
    pub units: u32,
    pub unit_cost: Credits,
}

impl Cargo {
    /// What delivering this cargo at `unit_price` earns (MKT-034): the price
    /// difference on every unit, never less than nothing.
    pub fn earning_at(&self, unit_price: Credits) -> Credits {
        let margin = (unit_price.value() - self.unit_cost.value()).max(0);
        Credits::new(margin.saturating_mul(i64::from(self.units)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule() -> PriceRule {
        PriceRule {
            base_price: 100,
            target_stock: 300,
            floor: 20,
            ceiling: 400,
        }
    }

    fn market(stock: u32, flow_per_tick: i32) -> Market {
        Market {
            body_id: "earth".into(),
            stock,
            flow_per_tick,
            previous_stock: None,
        }
    }

    // MKT-020: the base price at the target stock, inverse to the stock around it.
    #[test]
    fn test_price_is_inverse_to_stock() {
        assert_eq!(rule().price(300).value(), 100);
        assert_eq!(rule().price(150).value(), 200);
        assert_eq!(rule().price(600).value(), 50);
        assert_eq!(rule().price(1200).value(), 25);
    }

    // MKT-021: the price stays between its floor and its ceiling, empty stock included.
    #[test]
    fn test_price_is_kept_between_floor_and_ceiling() {
        assert_eq!(rule().price(0).value(), 400);
        // MKT-022: even when the formula at one unit would stay under the ceiling.
        let cheap = PriceRule {
            base_price: 1,
            target_stock: 10,
            floor: 1,
            ceiling: 400,
        };
        assert_eq!(cheap.price(1).value(), 10);
        assert_eq!(cheap.price(0).value(), 400);
        assert_eq!(rule().price(10).value(), 400);
        assert_eq!(rule().price(1_000_000).value(), 20);
        assert_eq!(rule().price(u32::MAX).value(), 20);
    }

    // MKT-011: each tick a body makes or uses its flow, within zero and the cap.
    #[test]
    fn test_advance_applies_the_flow_within_bounds() {
        let mut source = market(100, 4);
        source.advance(102);
        assert_eq!(source.stock, 102, "capped");
        source.advance(102);
        assert_eq!(source.stock, 102);

        let mut sink = market(4, -3);
        sink.advance(1000);
        assert_eq!(sink.stock, 1);
        sink.advance(1000);
        assert_eq!(sink.stock, 0, "never below zero");
    }

    // MKT-030 / MKT-033: loading takes what is there; unloading stops at the cap.
    #[test]
    fn test_take_and_put_move_stock() {
        let mut body = market(7, 0);
        assert_eq!(body.take(10), 7);
        assert_eq!(body.stock, 0);
        body.put(50, 30);
        assert_eq!(body.stock, 30);
    }

    // MKT-023: the price moves against the stock over a tick.
    #[test]
    fn test_trend_follows_the_price_over_the_last_tick() {
        let mut body = market(300, 0);
        assert_eq!(body.trend(&rule()), Trend::Steady, "no tick yet");
        body.advance(1000);
        assert_eq!(body.trend(&rule()), Trend::Steady);
        body.take(150);
        assert_eq!(body.trend(&rule()), Trend::Up, "scarcer is dearer");
        body.advance(1000);
        body.put(300, 1000);
        assert_eq!(body.trend(&rule()), Trend::Down);
    }

    // MKT-034: a delivery earns the price difference on every unit, never a loss.
    #[test]
    fn test_cargo_earns_the_price_difference() {
        let cargo = Cargo {
            units: 50,
            unit_cost: Credits::new(40),
        };
        assert_eq!(cargo.earning_at(Credits::new(310)).value(), 13_500);
        assert_eq!(cargo.earning_at(Credits::new(40)).value(), 0);
        assert_eq!(cargo.earning_at(Credits::new(25)).value(), 0);
    }
}
