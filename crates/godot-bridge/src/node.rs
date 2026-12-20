//! The `Game` node: a [`Session`] for GDScript. No rule and no figure here, only the
//! change of types.

use std::path::PathBuf;

use godot::classes::Os;
use godot::prelude::*;
use serde_json::Value;

use crate::session::Session;

/// The library's entry point, which Godot calls: the one unsafe thing here.
mod entry {
    #![allow(unsafe_code)]

    use godot::prelude::*;

    struct Bridge;

    #[gdextension]
    unsafe impl ExtensionLibrary for Bridge {}
}

/// The running game. It starts, paused, when it enters the scene, saves in the user's
/// data folder and ends when it is freed.
#[derive(GodotClass)]
#[class(init, base=Node)]
struct Game {
    session: Option<Session>,
    base: Base<Node>,
}

#[godot_api]
impl INode for Game {
    fn ready(&mut self) {
        let _ = tracing_subscriber::fmt::try_init();
        let save_dir = Os::singleton().get_user_data_dir().to_string();
        match Session::start(PathBuf::from(save_dir)) {
            Ok(session) => self.session = Some(session),
            Err(error) => {
                godot_error!("the game could not start: {error:#}");
                self.base().get_tree().quit_ex().exit_code(1).done();
            }
        }
    }

    fn process(&mut self, _delta: f64) {
        if let Some(world) = self.session.as_mut().and_then(Session::news) {
            let world = dictionary(&world);
            self.signals().world_updated().emit(&world);
        }
    }
}

#[godot_api]
impl Game {
    /// The world after a tick or an accepted intent, at most once a frame.
    #[signal]
    fn world_updated(world: VarDictionary);

    #[func]
    fn get_world_snapshot(&self) -> VarDictionary {
        self.ask(Session::world)
    }

    #[func]
    fn assign_ship_to_line(&self, ship_id: String, line_id: String) -> VarDictionary {
        self.ask(|game| game.assign_ship_to_line(ship_id, line_id))
    }

    #[func]
    fn unassign_ship(&self, ship_id: String) -> VarDictionary {
        self.ask(|game| game.unassign_ship(ship_id))
    }

    #[func]
    fn build_ship(&self, engine_id: String, payload_id: String) -> VarDictionary {
        self.ask(|game| game.build_ship(engine_id, payload_id))
    }

    #[func]
    fn preview_build(&self, engine_id: String, payload_id: String) -> VarDictionary {
        self.ask(|game| game.preview_build(engine_id, payload_id))
    }

    #[func]
    fn scrap_ship(&self, ship_id: String) -> VarDictionary {
        self.ask(|game| game.scrap_ship(ship_id))
    }

    #[func]
    fn set_sim_speed(&self, speed: String) -> VarDictionary {
        self.ask(|game| game.set_speed(&speed))
    }

    #[func]
    fn begin_build(&self) -> VarDictionary {
        self.ask(Session::begin_build)
    }

    #[func]
    fn end_build(&self) -> VarDictionary {
        self.ask(Session::end_build)
    }

    #[func]
    fn save_game(&self) -> VarDictionary {
        self.ask(Session::save)
    }

    #[func]
    fn get_save_slot(&self) -> VarDictionary {
        self.ask(Session::save_slot)
    }

    #[func]
    fn load_game(&self) -> VarDictionary {
        self.ask(Session::load)
    }

    /// An empty answer, and an error in the log, before the node is in the scene.
    fn ask(&self, request: impl FnOnce(&Session) -> Value) -> VarDictionary {
        match &self.session {
            Some(session) => dictionary(&request(session)),
            None => {
                godot_error!("the game was asked before it started");
                VarDictionary::new()
            }
        }
    }
}

fn dictionary(value: &Value) -> VarDictionary {
    let mut dictionary = VarDictionary::new();
    for (key, value) in value.as_object().into_iter().flatten() {
        dictionary.set(key.as_str(), &variant(value));
    }
    dictionary
}

/// A JSON value as Godot's own: whole numbers stay whole. None the game sends is past
/// `i64`: money and ticks are `i64` and `u64` far from their ends.
fn variant(value: &Value) -> Variant {
    match value {
        Value::Null => Variant::nil(),
        Value::Bool(flag) => flag.to_variant(),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => whole.to_variant(),
            None => number.as_f64().unwrap_or_default().to_variant(),
        },
        Value::String(text) => text.to_variant(),
        Value::Array(items) => items.iter().map(variant).collect::<VarArray>().to_variant(),
        Value::Object(_) => dictionary(value).to_variant(),
    }
}
