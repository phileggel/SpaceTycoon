use crate::context::cartography::Route;
use crate::shared::domain::Capabilities;

/// A fixed, ordered, cyclic sequence of routes that a ship traverses
/// repeatedly. Reference data in V0 — players assign ships to Lines
/// but do not author Lines. Validated at load (LIN-050/051/053).
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, PartialEq, Eq, specta::Type)]
pub struct Line {
    pub id: String,
    pub name: String,
    /// Ordered legs. The legs chain end-to-start; the last leg returns to
    /// the first leg's origin, forming a closed loop (LIN-050).
    pub route_ids: Vec<String>,
}

impl Line {
    /// Validate a `Line` against the known routes in the world.
    ///
    /// Enforces:
    /// - LIN-051: at least two legs.
    /// - LIN-053: every `route_id` names a route that exists in `all_routes`.
    /// - LIN-050: the sequence is a closed cycle (each leg's destination is
    ///   the next leg's origin; the last leg's destination is the first
    ///   leg's origin).
    ///
    /// Returns `Err(String)` with a diagnostic; callers surface this through
    /// `from_seed_json` which turns it into an `anyhow` boot error.
    pub fn validate(&self, all_routes: &[Route]) -> Result<(), String> {
        // LIN-051: ≥2 legs
        if self.route_ids.len() < 2 {
            return Err(format!(
                "line {} must have at least 2 legs (has {})",
                self.id,
                self.route_ids.len()
            ));
        }

        // LIN-053: all routes exist
        let routes: Vec<&Route> = self
            .route_ids
            .iter()
            .map(|rid| {
                all_routes
                    .iter()
                    .find(|r| &r.id == rid)
                    .ok_or_else(|| format!("line {} references unknown route {rid}", self.id))
            })
            .collect::<Result<Vec<_>, _>>()?;

        // LIN-050: closed cycle — each leg's destination is the next leg's
        // origin, and the last leg's destination is the first leg's origin.
        let n = routes.len();
        for i in 0..n {
            let current = routes[i];
            let next = routes[(i + 1) % n];
            if current.to_body_id != next.from_body_id {
                return Err(format!(
                    "line {} is not a closed cycle: leg {} ends at {} but leg {} starts at {}",
                    self.id, current.id, current.to_body_id, next.id, next.from_body_id
                ));
            }
        }

        Ok(())
    }

    /// The ordered stop bodies for this line (origin of each leg).
    /// Panics if any `route_id` is missing from `all_routes`; call only
    /// after a successful `validate`.
    pub fn stops<'a>(&self, all_routes: &'a [Route]) -> Vec<&'a str> {
        self.route_ids
            .iter()
            .map(|rid| {
                all_routes
                    .iter()
                    .find(|r| &r.id == rid)
                    .expect("route validated at load")
                    .from_body_id
                    .as_str()
            })
            .collect()
    }

    /// The capabilities the line needs: those any of its legs needs
    /// (LIN-055). A route missing from `all_routes` adds none.
    pub fn required_capabilities(&self, all_routes: &[Route]) -> Capabilities {
        self.route_ids
            .iter()
            .filter_map(|rid| all_routes.iter().find(|r| &r.id == rid))
            .flat_map(|r| r.requires.iter().copied())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::domain::Capability;

    /// Two routes that need `atmospheric`, forming a closed Earth ↔ Station
    /// loop. The base of most tests; the variant below adds deep-space legs.
    fn shuttle_routes() -> Vec<Route> {
        vec![
            Route {
                id: "earth-to-station".to_string(),
                name: "Earth -> Station".to_string(),
                from_body_id: "earth".to_string(),
                to_body_id: "earth-station".to_string(),
                duration_ticks: 5,
                requires: [Capability::Atmospheric].into(),
            },
            Route {
                id: "station-to-earth".to_string(),
                name: "Station -> Earth".to_string(),
                from_body_id: "earth-station".to_string(),
                to_body_id: "earth".to_string(),
                duration_ticks: 5,
                requires: [Capability::Atmospheric].into(),
            },
        ]
    }

    fn shuttle_routes_with_moon() -> Vec<Route> {
        let mut routes = shuttle_routes();
        routes.push(Route {
            id: "station-to-moon".to_string(),
            name: "Station -> Moon".to_string(),
            from_body_id: "earth-station".to_string(),
            to_body_id: "moon".to_string(),
            duration_ticks: 15,
            requires: [Capability::DeepSpace].into(),
        });
        routes.push(Route {
            id: "moon-to-earth".to_string(),
            name: "Moon -> Earth".to_string(),
            from_body_id: "moon".to_string(),
            to_body_id: "earth".to_string(),
            duration_ticks: 15,
            requires: [Capability::DeepSpace].into(),
        });
        routes
    }

    fn valid_shuttle_line() -> Line {
        Line {
            id: "shuttle-line".to_string(),
            name: "Shuttle Line".to_string(),
            route_ids: vec![
                "earth-to-station".to_string(),
                "station-to-earth".to_string(),
            ],
        }
    }

    // LIN-051: a line with only one leg is rejected.
    #[test]
    fn test_line_validate_rejects_single_leg() {
        let routes = shuttle_routes();
        let line = Line {
            id: "one-leg".to_string(),
            name: "One Leg".to_string(),
            route_ids: vec!["earth-to-station".to_string()],
        };
        let err = line
            .validate(&routes)
            .expect_err("single-leg line must be invalid");
        assert!(
            err.contains("at least 2 legs"),
            "expected '≥2 legs' diagnostic, got: {err}"
        );
    }

    // LIN-051: an empty route list is also rejected (zero < 2).
    #[test]
    fn test_line_validate_rejects_zero_legs() {
        let routes = shuttle_routes();
        let line = Line {
            id: "empty".to_string(),
            name: "Empty".to_string(),
            route_ids: vec![],
        };
        let err = line
            .validate(&routes)
            .expect_err("zero-leg line must be invalid");
        assert!(
            err.contains("at least 2 legs"),
            "expected '≥2 legs' diagnostic, got: {err}"
        );
    }

    // LIN-053: a line that references a non-existent route is rejected.
    #[test]
    fn test_line_validate_rejects_dangling_route_id() {
        let routes = shuttle_routes();
        let line = Line {
            id: "dangling".to_string(),
            name: "Dangling".to_string(),
            route_ids: vec!["earth-to-station".to_string(), "ghost-route".to_string()],
        };
        let err = line
            .validate(&routes)
            .expect_err("unknown route must be invalid");
        assert!(
            err.contains("ghost-route"),
            "expected route id in diagnostic, got: {err}"
        );
    }

    // LIN-050: two routes that don't chain (end of first ≠ start of second)
    // are rejected even though both routes individually exist.
    #[test]
    fn test_line_validate_rejects_open_cycle() {
        let routes = shuttle_routes();
        // Both routes exist but are ordered so the chain breaks:
        // station-to-earth ends at "earth", earth-to-station starts at "earth"
        // — that half chains. But earth-to-station ends at "earth-station"
        // and station-to-earth starts at "earth-station", so this is actually
        // a valid cycle. Let's build a genuinely broken one: two legs that
        // both start/end at the same body pair but in the wrong order so the
        // cycle never closes.
        //
        // We add a third route that points somewhere unrelated so the cycle
        // cannot close.
        let mut broken_routes = routes.clone();
        broken_routes.push(Route {
            id: "nowhere".to_string(),
            name: "Nowhere".to_string(),
            from_body_id: "earth".to_string(),
            to_body_id: "nowhere-land".to_string(),
            duration_ticks: 1,
            requires: [Capability::Atmospheric].into(),
        });
        let line = Line {
            id: "open".to_string(),
            name: "Open".to_string(),
            // earth-to-station ends at earth-station; nowhere starts at earth — doesn't chain.
            route_ids: vec!["earth-to-station".to_string(), "nowhere".to_string()],
        };
        let err = line
            .validate(&broken_routes)
            .expect_err("open-cycle line must be invalid");
        assert!(
            err.contains("not a closed cycle"),
            "expected 'not a closed cycle' diagnostic, got: {err}"
        );
    }

    // LIN-050 + LIN-051 + LIN-053 happy path: a valid 2-leg closed ferry loop
    // passes validation.
    #[test]
    fn test_line_validate_accepts_valid_closed_cycle() {
        let routes = shuttle_routes();
        let line = valid_shuttle_line();
        line.validate(&routes)
            .expect("valid 2-leg closed cycle must pass validation");
    }

    // LIN-055: a line needs every capability that any of its legs needs.
    #[test]
    fn test_line_needs_what_any_of_its_legs_needs() {
        let shuttle_routes = shuttle_routes();
        assert_eq!(
            valid_shuttle_line().required_capabilities(&shuttle_routes),
            [Capability::Atmospheric].into()
        );

        let mixed_routes = shuttle_routes_with_moon();
        let mixed_line = Line {
            id: "mixed".to_string(),
            name: "Mixed".to_string(),
            route_ids: vec![
                "earth-to-station".to_string(), // atmospheric
                "station-to-moon".to_string(),  // deep space
                "moon-to-earth".to_string(),    // deep space
            ],
        };
        mixed_line
            .validate(&mixed_routes)
            .expect("mixed line must be valid");
        assert_eq!(
            mixed_line.required_capabilities(&mixed_routes),
            [Capability::Atmospheric, Capability::DeepSpace].into()
        );
    }

    // LIN-057 / LIN-055: legs that need nothing make a line that needs nothing.
    #[test]
    fn test_a_line_of_legs_that_need_nothing_needs_nothing() {
        let mut routes = shuttle_routes();
        for route in &mut routes {
            route.requires.clear();
        }
        assert!(valid_shuttle_line()
            .required_capabilities(&routes)
            .is_empty());
    }
}
