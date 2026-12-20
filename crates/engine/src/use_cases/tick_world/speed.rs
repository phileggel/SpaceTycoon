//! Player-chosen simulation speed. The enum is the player's *intent* about how
//! fast the world should advance; `TickRates` maps a speed to the time between
//! two ticks (ENG-030), which the scheduler keeps and every speed answer
//! reports (ENG-032). `Pause` emits no ticks.

use serde::{Deserialize, Serialize};

/// Bundled balance config, baked at compile time. Only the `simulation` block
/// is read here; serde ignores the rest (fleet owns the other sections).
const BALANCE_JSON: &str = include_str!("../../../../../assets/data/balance.json");

/// The four sim speeds the player can select. Decoupled from the render clock:
/// this controls only how often the scheduler enqueues a `Tick` (ENG-021/030).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum SimSpeed {
    Pause,
    Slow,
    Medium,
    Fast,
}

impl SimSpeed {
    /// The speeds the player can select, in the order the control shows them.
    pub const ALL: [SimSpeed; 4] = [
        SimSpeed::Pause,
        SimSpeed::Slow,
        SimSpeed::Medium,
        SimSpeed::Fast,
    ];
}

/// Tick rate per speed, in whole Hz, from the balance config (ENG-030). `0`
/// means "no ticks". The rates divide 1000, so each period is whole
/// milliseconds.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
pub struct TickRates {
    pause: u32,
    slow: u32,
    medium: u32,
    fast: u32,
}

impl TickRates {
    fn hz(self, speed: SimSpeed) -> u32 {
        match speed {
            SimSpeed::Pause => self.pause,
            SimSpeed::Slow => self.slow,
            SimSpeed::Medium => self.medium,
            SimSpeed::Fast => self.fast,
        }
    }

    /// The time between two ticks at `speed`, in milliseconds, or `None` when
    /// no tick is emitted. Never zero: a rate above 1000 Hz ticks every
    /// millisecond.
    pub fn period_ms(self, speed: SimSpeed) -> Option<u32> {
        // Pause emits no ticks structurally — never dependent on the config
        // value (ENG-030). Any other speed configured to 0 Hz also parks.
        if matches!(speed, SimSpeed::Pause) {
            return None;
        }
        match self.hz(speed) {
            0 => None,
            hz => Some((1000 / hz).max(1)),
        }
    }

    /// `speed` with its tick period, as a speed command answers it (ENG-032).
    pub fn cadence(self, speed: SimSpeed) -> Cadence {
        Cadence {
            speed,
            tick_period_ms: self.period_ms(speed),
            speeds: SimSpeed::ALL.to_vec(),
        }
    }
}

/// The speed the world runs at and the time between two of its ticks, `None`
/// when it emits none (ENG-032). Wire-out only.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct Cadence {
    pub speed: SimSpeed,
    pub tick_period_ms: Option<u32>,
    /// Every speed the player can select, in display order (ENG-034).
    pub speeds: Vec<SimSpeed>,
}

/// The speed the player selected, and whether a ship is being composed. The
/// scheduler runs the world at `effective()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeedControl {
    selected: SimSpeed,
    building: bool,
}

impl Default for SpeedControl {
    /// The game starts paused, outside the build view.
    fn default() -> Self {
        Self {
            selected: SimSpeed::Pause,
            building: false,
        }
    }
}

impl SpeedControl {
    /// The player picks a speed (ENG-030). While a ship is being composed it
    /// takes effect when the build ends.
    pub fn select(&mut self, speed: SimSpeed) {
        self.selected = speed;
    }

    /// The player starts composing a ship: the world stops (SHB-064).
    pub fn begin_build(&mut self) {
        self.building = true;
    }

    /// The player leaves the build: the selected speed is back (SHB-065).
    pub fn end_build(&mut self) {
        self.building = false;
    }

    /// The speed the world runs at: paused while a ship is being composed,
    /// the selected speed otherwise.
    pub fn effective(&self) -> SimSpeed {
        if self.building {
            SimSpeed::Pause
        } else {
            self.selected
        }
    }
}

#[derive(Deserialize)]
struct BalanceFile {
    simulation: SimulationConfig,
}

#[derive(Deserialize)]
struct SimulationConfig {
    tick_rates_hz: TickRates,
}

/// The tick-rate table of the bundled balance config. A malformed table is an
/// error the game's start reports, not a panic (DEBT-015).
pub fn load_tick_rates() -> anyhow::Result<TickRates> {
    parse_tick_rates(BALANCE_JSON)
}

fn parse_tick_rates(json: &str) -> anyhow::Result<TickRates> {
    let parsed: BalanceFile = serde_json::from_str(json)
        .map_err(|error| anyhow::anyhow!("balance.json has no valid simulation block: {error}"))?;
    Ok(parsed.simulation.tick_rates_hz)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rates() -> TickRates {
        TickRates {
            pause: 0,
            slow: 1,
            medium: 2,
            fast: 4,
        }
    }

    // ENG-030: each speed's rate gives the time between two ticks; pause has none.
    #[test]
    fn test_period_ms_follows_the_rate_of_each_speed() {
        assert_eq!(rates().period_ms(SimSpeed::Pause), None);
        assert_eq!(rates().period_ms(SimSpeed::Slow), Some(1000));
        assert_eq!(rates().period_ms(SimSpeed::Medium), Some(500));
        assert_eq!(rates().period_ms(SimSpeed::Fast), Some(250));
    }

    // ENG-030: pause emits no tick whatever the config says, and so does a
    // speed configured at 0 Hz.
    #[test]
    fn test_period_ms_is_none_when_no_tick_is_emitted() {
        let odd = TickRates {
            pause: 4,
            slow: 0,
            ..rates()
        };
        assert_eq!(odd.period_ms(SimSpeed::Pause), None);
        assert_eq!(odd.period_ms(SimSpeed::Slow), None);
    }

    // The scheduler's interval cannot be zero: a rate above 1000 Hz is held
    // at one tick per millisecond.
    #[test]
    fn test_period_ms_is_never_zero() {
        let absurd = TickRates {
            fast: 5000,
            ..rates()
        };
        assert_eq!(absurd.period_ms(SimSpeed::Fast), Some(1));
    }

    // ENG-034: a speed answer lists every selectable speed, pause first.
    #[test]
    fn test_cadence_lists_the_selectable_speeds_in_order() {
        assert_eq!(
            rates().cadence(SimSpeed::Slow).speeds,
            vec![
                SimSpeed::Pause,
                SimSpeed::Slow,
                SimSpeed::Medium,
                SimSpeed::Fast
            ]
        );
    }

    // ENG-032: a speed answer carries the speed and its tick period.
    #[test]
    fn test_cadence_pairs_the_speed_with_its_tick_period() {
        assert_eq!(
            rates().cadence(SimSpeed::Fast),
            Cadence {
                speed: SimSpeed::Fast,
                tick_period_ms: Some(250),
                speeds: SimSpeed::ALL.to_vec(),
            }
        );
        assert_eq!(
            rates().cadence(SimSpeed::Pause),
            Cadence {
                speed: SimSpeed::Pause,
                tick_period_ms: None,
                speeds: SimSpeed::ALL.to_vec(),
            }
        );
    }

    // ENG-030: the world runs at the speed the player selected.
    #[test]
    fn test_effective_speed_is_the_selected_one() {
        let mut control = SpeedControl::default();
        assert_eq!(control.effective(), SimSpeed::Pause);
        control.select(SimSpeed::Fast);
        assert_eq!(control.effective(), SimSpeed::Fast);
    }

    // SHB-064: composing a ship pauses the world, whatever speed was selected.
    #[test]
    fn test_begin_build_pauses_the_world() {
        let mut control = SpeedControl::default();
        control.select(SimSpeed::Medium);
        control.begin_build();
        assert_eq!(control.effective(), SimSpeed::Pause);
    }

    // SHB-065: leaving the build brings back the speed selected before it.
    #[test]
    fn test_end_build_restores_the_speed_selected_before() {
        let mut control = SpeedControl::default();
        control.select(SimSpeed::Medium);
        control.begin_build();
        control.end_build();
        assert_eq!(control.effective(), SimSpeed::Medium);
    }

    // SHB-064: a speed selected while composing applies once the build ends.
    #[test]
    fn test_select_during_build_applies_after_the_build() {
        let mut control = SpeedControl::default();
        control.select(SimSpeed::Slow);
        control.begin_build();
        control.select(SimSpeed::Fast);
        assert_eq!(control.effective(), SimSpeed::Pause);
        control.end_build();
        assert_eq!(control.effective(), SimSpeed::Fast);
    }

    // SHB-067: composing is a single state.
    #[test]
    fn test_begin_and_end_build_are_idempotent() {
        let mut control = SpeedControl::default();
        control.select(SimSpeed::Slow);
        control.end_build();
        assert_eq!(control.effective(), SimSpeed::Slow);
        control.begin_build();
        control.begin_build();
        control.end_build();
        assert_eq!(control.effective(), SimSpeed::Slow);
    }

    // ENG-030: the bundled rates are 1 / 2 / 4 Hz, which divide 1000, so each
    // period is whole milliseconds.
    #[test]
    fn test_bundled_rates_give_whole_millisecond_periods() {
        let rates = load_tick_rates().expect("the bundled balance parses");
        assert_eq!(rates.period_ms(SimSpeed::Pause), None);
        assert_eq!(rates.period_ms(SimSpeed::Slow), Some(1000));
        assert_eq!(rates.period_ms(SimSpeed::Medium), Some(500));
        assert_eq!(rates.period_ms(SimSpeed::Fast), Some(250));
    }

    // DEBT-015: a table that does not parse is an error, not a panic.
    #[test]
    fn test_a_malformed_simulation_block_is_an_error() {
        assert!(parse_tick_rates("{}").is_err());
        assert!(parse_tick_rates(r#"{"simulation": {"tick_rates_hz": "fast"}}"#).is_err());
    }
}
