//! Asks the compositor for the configured screen mode, with `wlr-output-management`.

use wayland_client::{Connection, Dispatch, Proxy as _, QueueHandle, event_created_child};
use wayland_protocols_wlr::output_management::v1::client::{
    zwlr_output_configuration_head_v1::ZwlrOutputConfigurationHeadV1,
    zwlr_output_configuration_v1::{self, ZwlrOutputConfigurationV1},
    zwlr_output_head_v1::{self, ZwlrOutputHeadV1},
    zwlr_output_manager_v1::{self, ZwlrOutputManagerV1},
    zwlr_output_mode_v1::{self, ZwlrOutputModeV1},
};
use zgreeter_core::config::Mode;

use crate::window::App;

/// What the compositor has said about its screens. Each gets its mode when it appears, as one
/// that was switched off comes back with the mode that it prefers.
#[derive(Default)]
pub struct Screens {
    wanted: Option<Mode>,
    heads: Vec<Head>,
    /// Of the newest list.
    serial: u32,
    /// Of the list that the last request was about.
    asked: Option<u32>,
    settled: bool,
}

struct Head {
    head: ZwlrOutputHeadV1,
    enabled: bool,
    /// Asked for its mode already. If that fails, asking again would not help.
    tried: bool,
    is_virtual: bool,
    current: Option<ZwlrOutputModeV1>,
    modes: Vec<ScreenMode>,
}

struct ScreenMode {
    mode: ZwlrOutputModeV1,
    size: (u32, u32),
    rate: u32,
}

impl Screens {
    #[must_use]
    pub fn new(wanted: Option<Mode>) -> Self {
        Self {
            wanted,
            settled: wanted.is_none(),
            ..Self::default()
        }
    }

    /// Whether the mode is set, or cannot be.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.settled
    }

    pub fn give_up(&mut self, why: &str) {
        if !self.settled {
            eprintln!("zgreeter: keeping the mode of the screen: {why}");
            self.settled = true;
        }
    }

    fn apply(&mut self, manager: &ZwlrOutputManagerV1, queue: &QueueHandle<App>) {
        let serial = self.serial;
        let Some(wanted) = self.wanted else {
            return;
        };
        let mut changes = Vec::new();
        let new = |head: &Head| head.enabled && !head.tried;
        for (index, head) in self.heads.iter().enumerate().filter(|(_, head)| new(head)) {
            let modes: Vec<_> = head
                .modes
                .iter()
                .map(|mode| (mode.size.0, mode.size.1, mode.rate))
                .collect();
            let chosen = wanted
                .choose(&modes)
                .map(|chosen| head.modes[chosen].mode.clone());
            if chosen.is_some() && chosen != head.current {
                changes.push((index, chosen));
            } else if chosen.is_none() && head.is_virtual {
                // It lists only the size that it has, but takes any. For the tests.
                // A real one could stay black.
                changes.push((index, None));
            } else if chosen.is_none() {
                eprintln!("zgreeter: the screen does not have the configured mode");
            }
        }
        for head in self.heads.iter_mut().filter(|head| head.enabled) {
            head.tried = true;
        }
        if changes.is_empty() {
            self.settled = true;
            return;
        }
        // It has to name every screen, also those that stay as they are.
        let configuration = manager.create_configuration(serial, queue, manager.clone());
        for (index, head) in self.heads.iter().enumerate() {
            if !head.enabled {
                configuration.disable_head(&head.head);
                continue;
            }
            let change = configuration.enable_head(&head.head, queue, ());
            match changes.iter().find(|(changed, _)| *changed == index) {
                Some((_, Some(mode))) => change.set_mode(mode),
                Some((_, None)) => {
                    let rate = wanted.hertz.unwrap_or_default() * 1000;
                    change.set_custom_mode(wanted.width as i32, wanted.height as i32, rate as i32);
                }
                None => {}
            }
        }
        configuration.apply();
        self.asked = Some(serial);
    }
}

impl Dispatch<ZwlrOutputManagerV1, ()> for App {
    fn event(
        app: &mut Self,
        manager: &ZwlrOutputManagerV1,
        event: zwlr_output_manager_v1::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_output_manager_v1::Event::Head { head } => app.screens.heads.push(Head {
                head,
                enabled: false,
                tried: false,
                is_virtual: false,
                current: None,
                modes: Vec::new(),
            }),
            zwlr_output_manager_v1::Event::Done { serial } => {
                app.screens.serial = serial;
                app.screens.apply(manager, queue);
            }
            _ => {}
        }
    }

    event_created_child!(App, ZwlrOutputManagerV1, [
        zwlr_output_manager_v1::EVT_HEAD_OPCODE => (ZwlrOutputHeadV1, ()),
    ]);
}

impl Dispatch<ZwlrOutputHeadV1, ()> for App {
    fn event(
        app: &mut Self,
        head: &ZwlrOutputHeadV1,
        event: zwlr_output_head_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(known) = app
            .screens
            .heads
            .iter_mut()
            .find(|known| known.head == *head)
        else {
            return;
        };
        match event {
            zwlr_output_head_v1::Event::Mode { mode } => known.modes.push(ScreenMode {
                mode,
                size: (0, 0),
                rate: 0,
            }),
            zwlr_output_head_v1::Event::Name { name } => {
                known.is_virtual = name.starts_with("HEADLESS-");
            }
            zwlr_output_head_v1::Event::Enabled { enabled } => known.enabled = enabled != 0,
            zwlr_output_head_v1::Event::CurrentMode { mode } => known.current = Some(mode),
            zwlr_output_head_v1::Event::Finished => {
                app.screens.heads.retain(|known| known.head != *head);
            }
            _ => {}
        }
    }

    event_created_child!(App, ZwlrOutputHeadV1, [
        zwlr_output_head_v1::EVT_MODE_OPCODE => (ZwlrOutputModeV1, ()),
    ]);
}

impl Dispatch<ZwlrOutputModeV1, ()> for App {
    fn event(
        app: &mut Self,
        mode: &ZwlrOutputModeV1,
        event: zwlr_output_mode_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let modes = app
            .screens
            .heads
            .iter_mut()
            .flat_map(|head| &mut head.modes);
        let Some(known) = modes.into_iter().find(|known| known.mode == *mode) else {
            return;
        };
        let number = |value: i32| u32::try_from(value).unwrap_or_default();
        match event {
            zwlr_output_mode_v1::Event::Size { width, height } => {
                known.size = (number(width), number(height));
            }
            zwlr_output_mode_v1::Event::Refresh { refresh } => known.rate = number(refresh),
            zwlr_output_mode_v1::Event::Finished => {
                for head in &mut app.screens.heads {
                    head.modes.retain(|known| known.mode != *mode);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrOutputConfigurationV1, ZwlrOutputManagerV1> for App {
    fn event(
        app: &mut Self,
        configuration: &ZwlrOutputConfigurationV1,
        event: zwlr_output_configuration_v1::Event,
        manager: &ZwlrOutputManagerV1,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_output_configuration_v1::Event::Succeeded => app.screens.settled = true,
            // Something else changed first, and a new list follows, unless it is here already.
            zwlr_output_configuration_v1::Event::Cancelled => {
                for head in &mut app.screens.heads {
                    head.tried = false;
                }
                if app.screens.asked != Some(app.screens.serial) {
                    app.screens.apply(manager, queue);
                }
            }
            _ => app
                .screens
                .give_up("the compositor refused the configured one"),
        }
        if configuration.is_alive() {
            configuration.destroy();
        }
    }
}

wayland_client::delegate_noop!(App: ignore ZwlrOutputConfigurationHeadV1);
