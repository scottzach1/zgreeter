//! From the keyboard's events to what they mean for a login.

use std::{
    fs::File,
    os::{fd::OwnedFd, unix::fs::FileExt as _},
    time::{Duration, Instant},
};

use wayland_client::{
    Connection, Dispatch, Proxy as _, QueueHandle, WEnum,
    protocol::wl_keyboard::{self, KeyState, WlKeyboard},
};
use xkbcommon::xkb;
use zgreeter_core::{
    login::{Event, Key},
    view::Power,
};

use crate::window::App;

/// Wayland's keys start at 0, and those of xkbcommon at 8.
const OFFSET: u32 = 8;
/// The usual ones have about 60 kB.
const LARGEST_KEYMAP: u32 = 1024 * 1024;

pub struct Keyboard {
    context: xkb::Context,
    state: Option<xkb::State>,
    /// Between two repeats, or none.
    interval: Option<Duration>,
    delay: Duration,
    held: Option<Held>,
}

struct Held {
    code: u32,
    key: Key,
    next: Instant,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            context: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            state: None,
            interval: None,
            delay: Duration::ZERO,
            held: None,
        }
    }
}

impl Keyboard {
    fn keymap(&mut self, file: OwnedFd, size: u32) -> Result<(), String> {
        if size > LARGEST_KEYMAP {
            return Err(format!("the keymap has {size} bytes"));
        }
        // Read and not mapped, which would need `unsafe`.
        let mut bytes = vec![0; size as usize];
        File::from(file)
            .read_exact_at(&mut bytes, 0)
            .map_err(|error| format!("cannot read the keymap: {error}"))?;
        let end = bytes.iter().position(|&byte| byte == 0);
        bytes.truncate(end.unwrap_or(bytes.len()));
        let text = String::from_utf8(bytes).map_err(|error| error.to_string())?;
        let keymap = xkb::Keymap::new_from_string(
            &self.context,
            text,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .ok_or("cannot understand the keymap")?;
        self.held = None;
        self.state = Some(xkb::State::new(&keymap));
        Ok(())
    }

    fn modifiers(&mut self, pressed: u32, latched: u32, locked: u32, group: u32) {
        if let Some(state) = &mut self.state {
            state.update_mask(pressed, latched, locked, 0, 0, group);
        }
    }

    fn caps_lock(&self) -> bool {
        self.is_active(xkb::MOD_NAME_CAPS)
    }

    fn is_active(&self, modifier: &str) -> bool {
        self.state
            .as_ref()
            .is_some_and(|state| state.mod_name_is_active(modifier, xkb::STATE_MODS_EFFECTIVE))
    }

    /// `rate` is per second, and `delay` in milliseconds.
    fn repeat(&mut self, rate: i32, delay: i32) {
        self.held = None;
        self.interval = u32::try_from(rate)
            .ok()
            .filter(|&rate| rate > 0)
            .map(|rate| Duration::from_secs(1) / rate);
        self.delay = Duration::from_millis(u64::try_from(delay).unwrap_or_default());
    }

    fn press(&mut self, code: u32, now: Instant) -> Option<Key> {
        self.held = None;
        let key = self.meaning(code)?;
        // Not the others: holding F2 must not shut down, and holding Enter must not try twice.
        if matches!(key, Key::Letter(_) | Key::Backspace) && self.interval.is_some() {
            let next = now + self.delay;
            self.held = Some(Held { code, key, next });
        }
        Some(key)
    }

    fn release(&mut self, code: u32) {
        self.held.take_if(|held| held.code == code);
    }

    pub fn release_all(&mut self) {
        self.held = None;
    }

    /// When `repeated` has something.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        self.held.as_ref().map(|held| held.next)
    }

    /// At most one, so that keys do not pile up after a pause.
    pub fn repeated(&mut self, now: Instant) -> Option<Key> {
        let interval = self.interval?;
        let held = self.held.as_mut().filter(|held| held.next <= now)?;
        held.next = now + interval;
        Some(held.key)
    }

    fn meaning(&self, code: u32) -> Option<Key> {
        use xkb::keysyms as sym;
        let state = self.state.as_ref()?;
        let symbol = state.key_get_one_sym(xkb::Keycode::new(code.checked_add(OFFSET)?));
        let control = self.is_active(xkb::MOD_NAME_CTRL);
        // Shortcuts of other programs, such as Alt+F4.
        if self.is_active(xkb::MOD_NAME_ALT) || self.is_active(xkb::MOD_NAME_LOGO) {
            return None;
        }
        match symbol.raw() {
            sym::KEY_Return | sym::KEY_KP_Enter => Some(Key::Enter),
            sym::KEY_Escape => Some(Key::Clear),
            sym::KEY_BackSpace if control => Some(Key::Clear),
            sym::KEY_BackSpace => Some(Key::Backspace),
            sym::KEY_F1 => Some(Key::Power(Power::Restart)),
            sym::KEY_F2 => Some(Key::Power(Power::ShutDown)),
            sym::KEY_F3 => Some(Key::Power(Power::TextLogin)),
            sym::KEY_F4 => Some(Key::OtherUser),
            // Large with Caps Lock.
            sym::KEY_u | sym::KEY_U if control => Some(Key::Clear),
            _ if control => None,
            _ => symbol
                .key_char()
                .filter(|letter| !letter.is_control())
                .map(Key::Letter),
        }
    }
}

impl Dispatch<WlKeyboard, ()> for App {
    fn event(
        app: &mut Self,
        keyboard: &WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if !keyboard.is_alive() {
            return;
        }
        match event {
            wl_keyboard::Event::Keymap { fd, size, .. } => {
                if let Err(error) = app.keyboard.keymap(fd, size) {
                    app.error = Some(error);
                }
            }
            wl_keyboard::Event::Leave { .. } => app.keyboard.release_all(),
            wl_keyboard::Event::Key { key, state, .. } => match state {
                WEnum::Value(KeyState::Pressed) => {
                    let key = app.keyboard.press(key, Instant::now());
                    app.events.extend(key.map(Event::Key));
                }
                _ => app.keyboard.release(key),
            },
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                app.keyboard
                    .modifiers(mods_depressed, mods_latched, mods_locked, group);
                app.events.push(Event::CapsLock(app.keyboard.caps_lock()));
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => app.keyboard.repeat(rate, delay),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u32 = 30;
    const U: u32 = 22;
    const BACKSPACE: u32 = 14;
    const ENTER: u32 = 28;
    const F2: u32 = 60;
    const SHIFT: u32 = 1;
    const CAPS: u32 = 2;
    const CONTROL: u32 = 4;
    const ALT: u32 = 8;
    const LOGO: u32 = 64;

    fn keyboard() -> Keyboard {
        let mut keyboard = Keyboard::default();
        let keymap = xkb::Keymap::new_from_names(
            &keyboard.context,
            "",
            "",
            "us",
            "",
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        );
        keyboard.state = Some(xkb::State::new(&keymap.unwrap()));
        keyboard.repeat(10, 500);
        keyboard
    }

    #[test]
    fn understands_keys() {
        let mut keyboard = keyboard();
        let now = Instant::now();
        assert_eq!(keyboard.press(A, now), Some(Key::Letter('a')));
        assert_eq!(keyboard.press(ENTER, now), Some(Key::Enter));
        assert_eq!(keyboard.press(F2, now), Some(Key::Power(Power::ShutDown)));
        assert_eq!(keyboard.press(42, now), None, "shift alone");
        assert_eq!(keyboard.press(u32::MAX, now), None);
        keyboard.modifiers(SHIFT, 0, 0, 0);
        assert_eq!(keyboard.press(A, now), Some(Key::Letter('A')));
        keyboard.modifiers(0, 0, CAPS, 0);
        assert!(keyboard.caps_lock());
        assert_eq!(keyboard.press(A, now), Some(Key::Letter('A')));
        keyboard.modifiers(CONTROL, 0, 0, 0);
        assert_eq!(keyboard.press(A, now), None);
        assert_eq!(keyboard.press(BACKSPACE, now), Some(Key::Clear));
        assert_eq!(keyboard.press(U, now), Some(Key::Clear));
        keyboard.modifiers(CONTROL, 0, CAPS, 0);
        assert_eq!(keyboard.press(U, now), Some(Key::Clear));
        for shortcut in [ALT, LOGO] {
            keyboard.modifiers(shortcut, 0, 0, 0);
            assert_eq!(keyboard.press(F2, now), None);
            assert_eq!(keyboard.press(A, now), None);
        }
    }

    #[test]
    fn repeats_only_what_is_harmless() {
        let mut keyboard = keyboard();
        let now = Instant::now();
        let later = |millis| now + Duration::from_millis(millis);
        keyboard.press(BACKSPACE, now);
        assert_eq!(keyboard.repeated(later(499)), None);
        assert_eq!(keyboard.repeated(later(500)), Some(Key::Backspace));
        assert_eq!(keyboard.repeated(later(599)), None);
        assert_eq!(keyboard.repeated(later(600)), Some(Key::Backspace));
        keyboard.release(A);
        assert!(keyboard.deadline().is_some());
        keyboard.release(BACKSPACE);
        assert!(keyboard.deadline().is_none());
        for code in [ENTER, F2] {
            keyboard.press(code, now);
            assert!(keyboard.deadline().is_none());
        }
    }
}
