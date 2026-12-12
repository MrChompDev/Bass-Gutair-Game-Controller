use crate::config::InputSettings;
use crate::mapping::InputSink;
use anyhow::{Context, Result};
use crossbeam_channel::{Receiver, Sender, bounded};
use enigo::{Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use std::collections::HashSet;
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Debug)]
enum Command {
    Down(String),
    Up(String),
    Tap(String),
    Turn { direction: String, active: bool },
    ReleaseAll,
    Shutdown,
}

/// Single-owner input worker. Enigo is created and used only on this thread.
pub struct InputInjector {
    tx: Sender<Command>,
    worker: Option<JoinHandle<()>>,
    backend_status: String,
}

impl InputInjector {
    pub fn start(config: &InputSettings) -> Result<Self> {
        let (tx, rx) = bounded(2048);
        let (ready_tx, ready_rx) = bounded(1);
        let config = config.clone();
        let worker = thread::Builder::new()
            .name("input-injector".into())
            .spawn(move || input_worker(rx, ready_tx, config))
            .context("failed to start input worker")?;
        let backend_status = ready_rx
            .recv_timeout(Duration::from_secs(3))
            .context("input backend did not initialize")?;
        if backend_status.starts_with("unavailable") {
            log::warn!("{backend_status}; note display and dry-run mapping remain available");
        }
        Ok(Self {
            tx,
            worker: Some(worker),
            backend_status,
        })
    }

    pub fn backend_status(&self) -> &str {
        &self.backend_status
    }

    pub fn stop(&mut self) {
        let _ = self.tx.send(Command::ReleaseAll);
        let _ = self.tx.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }

    fn send(&self, command: Command) {
        if self.tx.try_send(command).is_err() {
            log::warn!("input command queue is full or disconnected");
        }
    }
}

impl Drop for InputInjector {
    fn drop(&mut self) {
        self.stop();
    }
}

impl InputSink for InputInjector {
    fn key_down(&self, key: &str) {
        self.send(Command::Down(key.to_owned()));
    }
    fn key_up(&self, key: &str) {
        self.send(Command::Up(key.to_owned()));
    }
    fn key_tap(&self, key: &str) {
        self.send(Command::Tap(key.to_owned()));
    }
    fn set_turn(&self, direction: &str, active: bool) {
        self.send(Command::Turn {
            direction: direction.to_owned(),
            active,
        });
    }
    fn release_all(&self) {
        self.send(Command::ReleaseAll);
    }
}

fn input_worker(rx: Receiver<Command>, ready: Sender<String>, config: InputSettings) {
    let mut enigo = if config.enabled {
        match Enigo::new(&Settings::default()) {
            Ok(enigo) => Some(enigo),
            Err(error) => {
                let msg = format!("unavailable: {error}");
                log::error!("{msg}");
                log::error!("Keyboard/mouse injection is DISABLED. Your Wayland compositor does not support the required virtual input protocols.");
                log::error!("Solutions: (1) Log into an X11 session, or (2) Use a wlroots-based compositor (Sway, Hyprland) with virtual keyboard/pointer support.");
                let _ = ready.send(msg);
                None
            }
        }
    } else {
        let _ = ready.send("disabled (dry run)".to_owned());
        None
    };
    if enigo.is_some() {
        log::info!("Input injection enabled; keys and mouse will reach applications");
        let _ = ready.send("enabled".to_owned());
    }

    let mut pressed = HashSet::new();
    let mut turning = HashSet::new();
    let tick = Duration::from_millis(config.turn_tick_ms.max(1));
    loop {
        match rx.recv_timeout(tick) {
            Ok(Command::Down(key)) => {
                apply_key(enigo.as_mut(), &key, Direction::Press, &mut pressed)
            }
            Ok(Command::Up(key)) => {
                apply_key(enigo.as_mut(), &key, Direction::Release, &mut pressed)
            }
            Ok(Command::Tap(key)) => {
                apply_key(enigo.as_mut(), &key, Direction::Click, &mut pressed)
            }
            Ok(Command::Turn { direction, active }) => {
                if active {
                    turning.insert(direction);
                } else {
                    turning.remove(&direction);
                }
            }
            Ok(Command::ReleaseAll) => {
                turning.clear();
                release_pressed(enigo.as_mut(), &mut pressed);
            }
            Ok(Command::Shutdown) | Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                release_pressed(enigo.as_mut(), &mut pressed);
                break;
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
        }
        if let Some(enigo) = enigo.as_mut() {
            let dx = turning_dx(&turning, config.turn_mouse_dx_per_tick);
            if dx != 0
                && let Err(error) = enigo.move_mouse(dx, 0, Coordinate::Rel)
            {
                log::warn!("mouse movement failed: {error}");
            }
        }
    }
}

fn turning_dx(turning: &HashSet<String>, step: i32) -> i32 {
    let left = i32::from(turning.contains("left"));
    let right = i32::from(turning.contains("right"));
    (right - left) * step
}

fn key_for_name(name: &str) -> Option<Key> {
    Some(match name {
        "Escape" => Key::Escape,
        "Shift_L" => Key::LShift,
        "Shift_R" => Key::RShift,
        "Control_L" => Key::LControl,
        "Control_R" => Key::RControl,
        "Alt_L" | "Alt_R" => Key::Alt,
        "space" => Key::Space,
        "Return" => Key::Return,
        "Tab" => Key::Tab,
        "BackSpace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Up" => Key::UpArrow,
        "Down" => Key::DownArrow,
        "Left" => Key::LeftArrow,
        "Right" => Key::RightArrow,
        "F1" => Key::F1,
        "F2" => Key::F2,
        "F3" => Key::F3,
        "F4" => Key::F4,
        "F5" => Key::F5,
        "F6" => Key::F6,
        "F7" => Key::F7,
        "F8" => Key::F8,
        "F9" => Key::F9,
        "F10" => Key::F10,
        "F11" => Key::F11,
        "F12" => Key::F12,
        value if value.chars().count() == 1 => Key::Unicode(value.chars().next()?),
        _ => return None,
    })
}

fn mouse_button_for_name(name: &str) -> Option<Button> {
    match name {
        "mouse_left" => Some(Button::Left),
        "mouse_right" => Some(Button::Right),
        _ => None,
    }
}

fn apply_key(
    enigo: Option<&mut Enigo>,
    name: &str,
    direction: Direction,
    pressed: &mut HashSet<String>,
) {
    let Some(enigo) = enigo else {
        return;
    };
    if direction == Direction::Press && pressed.contains(name) {
        return;
    }
    if direction == Direction::Release && !pressed.contains(name) {
        return;
    }

    let result = if let Some(button) = mouse_button_for_name(name) {
        enigo
            .button(button, direction)
            .map_err(|error| error.to_string())
    } else if let Some(key) = key_for_name(name) {
        enigo.key(key, direction).map_err(|error| error.to_string())
    } else {
        Err(format!("unknown key '{name}'"))
    };
    match result {
        Ok(()) => match direction {
            Direction::Press => {
                pressed.insert(name.to_owned());
            }
            Direction::Release => {
                pressed.remove(name);
            }
            Direction::Click => {}
        },
        Err(error) => log::warn!("input '{name}' failed: {error}"),
    }
}

fn release_pressed(mut enigo: Option<&mut Enigo>, pressed: &mut HashSet<String>) {
    let keys: Vec<String> = pressed.iter().cloned().collect();
    for key in keys {
        apply_key(enigo.as_deref_mut(), &key, Direction::Release, pressed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minecraft_mouse_buttons_are_supported() {
        assert_eq!(mouse_button_for_name("mouse_left"), Some(Button::Left));
        assert_eq!(mouse_button_for_name("mouse_right"), Some(Button::Right));
        assert_eq!(mouse_button_for_name("w"), None);
    }

    #[test]
    fn releasing_one_pedal_preserves_the_other_turn_direction() {
        let mut turning = HashSet::from(["left".to_owned(), "right".to_owned()]);
        assert_eq!(turning_dx(&turning, 12), 0);

        turning.remove("left");
        assert_eq!(turning_dx(&turning, 12), 12);

        turning.insert("left".to_owned());
        turning.remove("right");
        assert_eq!(turning_dx(&turning, 12), -12);
    }
}
