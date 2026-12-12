//! Aim Assist for Horizon Android 0.7.8.
//!
//! How it works (every call below is in crates/horizon-mod-sdk/wit/horizon.wit at v0.7.8):
//! each game tick the mod asks the game to run, as the player, the vanilla command
//!   execute anchored eyes run rotate @s facing entity <nearest other player> eyes
//! The game picks the target with its own selector and turns the view. The mod never
//! sees the target's position: 0.7.8 has no call that returns other players to a client mod.

use horizon_mod_sdk::{chat, command, input, storage, ui, Mod, Registration};

const KEY_STORE: &str = "settings";

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// Aim only while the attack button is held.
    HoldAttack,
    /// Aim all the time while the assist is on.
    Always,
}

struct AimAssist {
    enabled: bool,
    mode: Mode,
    /// Selector range in blocks.
    range: u32,
    /// The view is corrected every `interval` ticks (1 = every tick, strongest).
    interval: u32,
    /// Aim at the target's eyes (true) or feet (false).
    eyes: bool,
    tick: u64,
}

const RANGES: [u32; 5] = [3, 4, 6, 8, 12];
const INTERVALS: [u32; 4] = [1, 2, 4, 8];

impl AimAssist {
    fn encode(&self) -> Vec<u8> {
        vec![
            self.enabled as u8,
            (self.mode == Mode::Always) as u8,
            self.range as u8,
            self.interval as u8,
            self.eyes as u8,
        ]
    }

    fn load() -> Self {
        let mut s = AimAssist {
            enabled: false,
            mode: Mode::HoldAttack,
            range: 6,
            interval: 1,
            eyes: true,
            tick: 0,
        };
        if let Some(b) = storage::get(KEY_STORE) {
            if b.len() == 5 && RANGES.contains(&(b[2] as u32)) && INTERVALS.contains(&(b[3] as u32)) {
                s.enabled = b[0] != 0;
                s.mode = if b[1] != 0 { Mode::Always } else { Mode::HoldAttack };
                s.range = b[2] as u32;
                s.interval = b[3] as u32;
                s.eyes = b[4] != 0;
            }
        }
        s
    }

    fn save(&self) {
        let _ = storage::set(KEY_STORE, &self.encode());
    }

    fn cycle<T: Copy + PartialEq>(list: &[T], current: T) -> T {
        let i = list.iter().position(|x| *x == current).unwrap_or(0);
        list[(i + 1) % list.len()]
    }

    fn push_settings(&self) {
        let button = |id: u32, label: String| ui::Widget::Button(ui::ButtonWidget { id, label });
        let widgets = vec![
            button(1, format!("Aim Assist: {}", if self.enabled { "ON" } else { "OFF" })),
            button(
                2,
                format!(
                    "Mode: {}",
                    if self.mode == Mode::Always { "Always" } else { "While attacking" }
                ),
            ),
            button(3, format!("Range: {} blocks", self.range)),
            button(
                4,
                format!(
                    "Strength: {}",
                    match self.interval {
                        1 => "Max (every tick)",
                        2 => "High (every 2 ticks)",
                        4 => "Medium (every 4 ticks)",
                        _ => "Low (every 8 ticks)",
                    }
                ),
            ),
            button(5, format!("Aim at: {}", if self.eyes { "Eyes" } else { "Feet" })),
            ui::Widget::Text(ui::TextWidget {
                id: 6,
                text: "Aim is a snap toward the nearest player, not a smooth glide.".into(),
                color: 0,
            }),
        ];
        ui::set_settings(&widgets);
    }

    fn aim(&self) {
        let selector = format!(
            "@a[distance=0.01..{},gamemode=!spectator,sort=nearest,limit=1]",
            self.range
        );
        let part = if self.eyes { "eyes" } else { "feet" };
        let line = format!("execute anchored eyes run rotate @s facing entity {selector} {part}");
        command::run_quiet(&[line]);
    }
}

impl Mod for AimAssist {
    fn init() -> Result<(Self, Registration), String> {
        let s = AimAssist::load();
        // Players can rebind this key on the mod's page in Options > Mods.
        input::register_key("toggle", "Toggle Aim Assist", "key.keyboard.r")?;
        Ok((s, Registration::new().command("aim").on_tick()))
    }

    fn tick(&mut self, tick: u64) {
        self.tick = tick;
        for event in input::poll() {
            if let input::Event::KeyDown(name) = event {
                if name == "toggle" {
                    self.enabled = !self.enabled;
                    self.save();
                    chat::show(if self.enabled { "Aim Assist: ON" } else { "Aim Assist: OFF" });
                }
            }
        }
        if !self.enabled || tick % self.interval as u64 != 0 {
            return;
        }
        if self.mode == Mode::HoldAttack {
            let held = input::mapping("key.attack").is_some_and(|m| m.down);
            if !held {
                return;
            }
        }
        self.aim();
    }

    fn command(&mut self, _name: &str, args: &str) -> Result<Option<String>, String> {
        match args.trim() {
            "on" => self.enabled = true,
            "off" => self.enabled = false,
            "" | "toggle" => self.enabled = !self.enabled,
            _ => return Err("Use /aim, /aim on or /aim off".into()),
        }
        self.save();
        Ok(Some(format!("Aim Assist: {}", if self.enabled { "ON" } else { "OFF" })))
    }

    fn ui_select(&mut self, id: u32, _row: u32) {
        match id {
            1 => self.enabled = !self.enabled,
            2 => {
                self.mode = if self.mode == Mode::Always { Mode::HoldAttack } else { Mode::Always }
            }
            3 => self.range = Self::cycle(&RANGES, self.range),
            4 => self.interval = Self::cycle(&INTERVALS, self.interval),
            5 => self.eyes = !self.eyes,
            _ => return,
        }
        self.save();
        self.push_settings();
    }

    fn ui_settings_opened(&mut self) {
        self.push_settings();
    }
}

horizon_mod_sdk::export_mod!(AimAssist);
