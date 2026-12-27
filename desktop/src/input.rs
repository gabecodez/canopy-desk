use anyhow::{bail, Result};
use device_query::{DeviceQuery, DeviceState, Keycode};
use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse};
use serde_json::Value;
use std::time::Instant;

pub const DEFAULT_TALK: &str = if cfg!(target_os = "macos") {
    "Right Option"
} else {
    "Right Ctrl"
};
pub const BUTTONS: &[&str] = &[
    "Right Ctrl",
    #[cfg(target_os = "macos")]
    "Right Option",
    "F8",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F11",
    "F12",
    "F13",
    "F14",
    "F15",
    "F16",
    "F17",
    "F18",
    "F19",
    "F20",
    "Right Shift",
    "Middle mouse",
    #[cfg(any(windows, target_os = "linux"))]
    "Mouse side 1",
    #[cfg(any(windows, target_os = "linux"))]
    "Mouse side 2",
];
#[derive(Default, Clone, Copy)]
pub struct Keys {
    pub talk: bool,
    pub approve: bool,
    pub stop: bool,
}
// Don't interpret the modifier in a shortcut as a request to listen.
#[derive(Default)]
pub struct Modifier {
    since: Option<Instant>,
    chord: bool,
}
impl Modifier {
    fn update(&mut self, down: bool, alone: bool, now: Instant) -> bool {
        if !down {
            *self = Self::default();
            return false;
        }
        self.chord |= !alone;
        !self.chord
            && now
                .duration_since(*self.since.get_or_insert(now))
                .as_millis()
                >= 160
    }
}
pub fn poll(
    device: &DeviceState,
    name: &str,
    function_keys: bool,
    modifier: &mut Modifier,
) -> Keys {
    let keys = device.get_keys();
    let talk = match name {
        "Middle mouse" => device
            .get_mouse()
            .button_pressed
            .get(if cfg!(target_os = "linux") { 2 } else { 3 })
            .copied()
            .unwrap_or(false),
        #[cfg(windows)]
        "Mouse side 1" | "Mouse side 2" => {
            device.get_mouse().button_pressed[if name.ends_with('1') { 4 } else { 5 }]
        }
        #[cfg(target_os = "linux")]
        "Mouse side 1" | "Mouse side 2" => side_button(if name.ends_with('1') { 8 } else { 9 }),
        "Right Ctrl" => modifier.update(
            keys.contains(&Keycode::RControl),
            keys.len() == 1,
            Instant::now(),
        ),
        "Right Option" => modifier.update(
            keys.contains(&Keycode::ROption),
            keys.len() == 1,
            Instant::now(),
        ),
        "Right Shift" => modifier.update(
            keys.contains(&Keycode::RShift),
            keys.len() == 1,
            Instant::now(),
        ),
        _ => name.parse::<Keycode>().is_ok_and(|key| keys.contains(&key)),
    };
    Keys {
        talk,
        approve: if function_keys {
            keys.len() == 1 && keys.contains(&Keycode::F9)
        } else {
            keys.len() == 2 && keys.contains(&Keycode::LControl) && keys.contains(&Keycode::Space)
        },
        stop: keys.contains(&Keycode::Escape) || (function_keys && keys.contains(&Keycode::F10)),
    }
}
#[cfg(target_os = "linux")]
fn side_button(button: usize) -> bool {
    use x11rb::{connection::Connection, protocol::xinput::ConnectionExt};
    thread_local! {static CONN:Option<(x11rb::rust_connection::RustConnection,usize)>=x11rb::connect(None).ok();}
    CONN.with(|conn| {
        let Some((c, idx)) = conn else {
            return false;
        };
        let root = c.setup().roots[*idx].root;
        // XIAllMasterDevices is not valid for QueryPointer. Ask for the client pointer.
        let Some(device) = c
            .xinput_xi_get_client_pointer(root)
            .ok()
            .and_then(|r| r.reply().ok())
        else {
            return false;
        };
        c.xinput_xi_query_pointer(root, device.deviceid)
            .ok()
            .and_then(|r| r.reply().ok())
            .is_some_and(|r| {
                r.buttons
                    .first()
                    .is_some_and(|bits| bits & (1 << button) != 0)
            })
    })
}

pub struct Glide {
    pub from: (i32, i32),
    pub to: (i32, i32),
    start: Option<Instant>,
    pub click: Option<String>,
    pub animate: bool,
    pub background: Option<crate::ripple::Ripple>,
    returning: bool,
}
impl Glide {
    pub fn new(from: (i32, i32), to: (i32, i32), click: Option<String>, animate: bool) -> Self {
        Self {
            from,
            to,
            start: None,
            click,
            animate,
            returning: false,
            background: None,
        }
    }
    pub fn return_sprite(&self) -> Self {
        Self {
            returning: true,
            ..Self::new(self.to, self.from, None, true)
        }
    }
    pub fn moves_mouse(&self) -> bool {
        !self.returning
    }
    pub fn in_flight(&self) -> bool {
        self.animate && self.start.is_some()
    }
    pub fn point(&mut self) -> ((i32, i32), bool, f32) {
        // The return clock only starts after the landing bounce.
        let elapsed = self.start.get_or_insert_with(Instant::now).elapsed();
        self.sample(elapsed.as_secs_f32())
    }
    fn sample(&self, elapsed: f32) -> ((i32, i32), bool, f32) {
        let dx = (self.to.0 - self.from.0) as f32;
        let dy = (self.to.1 - self.from.1) as f32;
        let duration = (0.24 + dx.hypot(dy) / 3400.).min(0.68);
        if !self.animate || elapsed >= duration || self.from == self.to {
            return (self.to, true, if self.returning { 0. } else { 1. });
        }
        let t = elapsed / duration;
        let away = if self.returning { 1. - t } else { t };
        let u = (away / 0.42).min(1.);
        let shrink = u * u * (3. - 2. * u);
        // Zero velocity and acceleration at both ends, independent of frame rate.
        let ease = t * t * t * (10. + t * (-15. + 6. * t));
        (
            (
                self.from.0 + (dx * ease).round() as i32,
                self.from.1 + (dy * ease).round() as i32,
            ),
            false,
            shrink,
        )
    }
}

pub fn move_to(input: &mut Enigo, p: (i32, i32)) -> Result<()> {
    input.move_mouse(p.0, p.1, Coordinate::Abs)?;
    Ok(())
}
pub fn click(input: &mut Enigo, a: &str) -> Result<()> {
    let button = if a == "right click" {
        Button::Right
    } else {
        Button::Left
    };
    input.button(button, Direction::Click)?;
    if a == "double click" {
        input.button(button, Direction::Click)?;
    }
    Ok(())
}
pub fn execute(input: &mut Enigo, step: &Value) -> Result<()> {
    use Direction::*;
    let action = step["action"].as_str().unwrap_or("");
    let value = step["value"].as_str().unwrap_or("");
    match action {
        "wait" | "move" => (),
        "click" | "right click" | "double click" => click(input, action)?,
        "scroll up" | "scroll down" => input.scroll(
            (if action == "scroll up" { -4 } else { 4 })
                * step["count"].as_i64().unwrap_or(1) as i32,
            Axis::Vertical,
        )?,
        "type" => input.text(value)?,
        "key" => {
            let modifier = if cfg!(target_os = "macos") {
                Key::Meta
            } else {
                Key::Control
            };
            let shortcut = match value {
                "copy" => 'c',
                "cut" => 'x',
                "close tab" => 'w',
                "bookmark page" => 'd',
                "hard refresh" => 'r',
                "next match" | "previous match" => 'g',
                "new document" => 'n',
                "save as" => 's',
                "paste plain text" | "paste" => 'v',
                "undo" => 'z',
                "save" => 's',
                "find" => 'f',
                "refresh" => 'r',
                "select all" => 'a',
                "new tab" => 't',
                "address bar" => 'l',
                "bold" => 'b',
                "italic" => 'i',
                "underline" => 'u',
                "new window" => 'n',
                "print" => 'p',
                "redo" if cfg!(windows) => 'y',
                "redo" => 'z',
                "reopen tab" => 't',
                "downloads" => {
                    if cfg!(target_os = "macos") {
                        'l'
                    } else {
                        'j'
                    }
                }
                "history" => {
                    if cfg!(target_os = "macos") {
                        'y'
                    } else {
                        'h'
                    }
                }
                "zoom in" => '=',
                "zoom out" => '-',
                "reset zoom" => '0',
                _ => '\0',
            };
            let (modkey, key) = match value {
                "back" if cfg!(target_os = "macos") => (Some(modifier), Key::Unicode('[')),
                "forward" if cfg!(target_os = "macos") => (Some(modifier), Key::Unicode(']')),
                "back" => (Some(Key::Alt), Key::LeftArrow),
                "forward" => (Some(Key::Alt), Key::RightArrow),
                "next tab" | "previous tab" => (Some(Key::Control), Key::Tab),
                "close app" if cfg!(target_os = "macos") => (Some(Key::Meta), Key::Unicode('q')),
                "close app" => (Some(Key::Alt), Key::F4),
                "previous field" => (None, Key::Tab),
                "previous word" | "select previous word" | "next word" | "select next word" => (
                    Some(if cfg!(target_os = "macos") {
                        Key::Alt
                    } else {
                        Key::Control
                    }),
                    if value.ends_with("previous word") {
                        Key::LeftArrow
                    } else {
                        Key::RightArrow
                    },
                ),
                "start of line"
                | "select to start of line"
                | "end of line"
                | "select to end of line" => {
                    let start = value.ends_with("start of line");
                    if cfg!(target_os = "macos") {
                        (
                            Some(modifier),
                            if start {
                                Key::LeftArrow
                            } else {
                                Key::RightArrow
                            },
                        )
                    } else {
                        (None, if start { Key::Home } else { Key::End })
                    }
                }
                "start of document" | "end of document" => {
                    let start = value == "start of document";
                    let key = match (cfg!(target_os = "macos"), start) {
                        (true, true) => Key::UpArrow,
                        (true, false) => Key::DownArrow,
                        (false, true) => Key::Home,
                        (false, false) => Key::End,
                    };
                    (Some(modifier), key)
                }
                _ if matches!(value.as_bytes(), [b't', b'a', b'b', b' ', b'1'..=b'9']) => {
                    (Some(modifier), Key::Unicode(value.as_bytes()[4] as char))
                }
                "switch window" if cfg!(target_os = "macos") => (Some(modifier), Key::Tab),
                "switch window" => (Some(Key::Alt), Key::Tab),
                _ if shortcut != '\0' => (Some(modifier), Key::Unicode(shortcut)),
                _ => (
                    None,
                    match value {
                        "enter" => Key::Return,
                        "tab" => Key::Tab,
                        "space" => Key::Space,
                        "escape" => Key::Escape,
                        "backspace" => Key::Backspace,
                        "up" => Key::UpArrow,
                        "down" => Key::DownArrow,
                        "left" => Key::LeftArrow,
                        "right" => Key::RightArrow,
                        "home" => Key::Home,
                        "end" => Key::End,
                        _ => bail!("Unsupported shortcut"),
                    },
                ),
            };
            if let Some(k) = modkey {
                input.key(k, Press)?;
            }
            let shift = matches!(
                value,
                "previous tab"
                    | "reopen tab"
                    | "previous field"
                    | "previous match"
                    | "save as"
                    | "paste plain text"
                    | "hard refresh"
                    | "select next word"
                    | "select previous word"
                    | "select to start of line"
                    | "select to end of line"
            ) || (value == "redo" && !cfg!(windows))
                || (value == "downloads" && cfg!(target_os = "macos"));
            let result = if shift {
                input.key(Key::Shift, Press).and_then(|_| {
                    let result = input.key(key, Click);
                    result.and(input.key(Key::Shift, Release))
                })
            } else {
                input.key(key, Click)
            };
            if let Some(k) = modkey {
                input.key(k, Release)?;
            }
            result?;
        }
        _ => bail!("Unsupported action"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_outbound_leg_controls_the_mouse() {
        let flight = Glide::new((80, 70), (960, 550), Some("click".into()), true);
        let back = flight.return_sprite();
        assert!(flight.moves_mouse() && !back.moves_mouse());
        assert!(back.click.is_none());
        assert_eq!(back.sample(0.), ((960, 550), false, 1.));
        assert_eq!(back.sample(1.), ((80, 70), true, 0.));
        assert!(flight.sample(0.1).2 > 0. && flight.sample(0.1).2 < 1.);
    }
    #[test]
    fn glide_eases_in_and_out_without_overshooting() {
        for (start, end) in [((20, 30), (1380, 30)), ((1380, 30), (20, 30))] {
            let g = Glide::new(start, end, None, true);
            assert_eq!(g.sample(0.), (start, false, 0.));
            let samples: Vec<_> = (0..=64).map(|i| g.sample(i as f32 / 100.).0 .0).collect();
            assert_eq!(samples[32], 700);
            assert!(samples
                .windows(2)
                .all(|w| (w[1] - w[0]) * (end.0 - start.0) >= 0));
            assert!((samples[4] - start.0).abs() < 5 && (samples[60] - end.0).abs() < 5);
            assert_eq!(g.sample(1.), (end, true, 1.));
            assert_eq!(
                Glide::new(start, end, None, false).sample(0.),
                (end, true, 1.)
            );
        }
    }
    #[test]
    fn typing_shortcut_cannot_rearm_modifier_until_release() {
        let mut key = Modifier::default();
        let now = Instant::now();
        let later = now + std::time::Duration::from_millis(200);
        assert!(!key.update(true, true, now));
        assert!(!key.update(true, false, now));
        assert!(!key.update(true, true, later));
        assert!(!key.update(false, true, later));
        assert!(!key.update(true, true, later));
        assert!(key.update(true, true, later + std::time::Duration::from_millis(200)));
    }
}
