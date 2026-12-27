//! Keeps the window up to date: draws the scene again when something in it has changed.

use std::time::Duration;

use jiff::ZonedDateTime;
use wayland_client::QueueHandle;
use zgreeter_core::{config::Config, login::Key, view::View};

use crate::{draw::Canvas, mouse::Mouse, scene::Scene, window::App};

pub struct Display {
    /// Whether anything has been shown yet.
    pub visible: bool,
    config: Config,
    /// Once the size is known.
    scene: Option<(Scene, Canvas)>,
    /// The time on the screen.
    clock: String,
    /// What the mouse is over.
    hover: Option<Key>,
    /// Whether something has changed since it was last shown.
    stale: bool,
}

impl Display {
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self {
            visible: false,
            config,
            scene: None,
            clock: String::new(),
            hover: None,
            stale: true,
        }
    }

    /// The key that the last click stands for.
    pub fn clicked(&self, mouse: &mut Mouse, view: &View) -> Option<Key> {
        let (scene, _) = self.scene.as_ref()?;
        scene.key_at(mouse.click.take()?, view)
    }

    /// Draws and shows the scene if it is not on the screen like that already.
    pub fn show(
        &mut self,
        app: &mut App,
        view: &View,
        changed: bool,
        queue: &QueueHandle<App>,
    ) -> Result<(), String> {
        self.stale |= changed;
        let Some(size) = app.size else {
            return Ok(());
        };
        let fits = |(_, canvas): &(Scene, Canvas)| (canvas.width, canvas.height) == size;
        let is_new = !self.scene.as_ref().is_some_and(fits);
        if is_new {
            let complain = |error| eprintln!("zgreeter: {error}");
            let scene = Scene::new(self.config.clone(), size, complain);
            let canvas = scene.canvas();
            self.scene = Some((scene, canvas));
        }
        let Some((scene, canvas)) = &mut self.scene else {
            return Ok(());
        };
        let hover = app.mouse.place.and_then(|place| scene.key_at(place, view));
        let clock = ZonedDateTime::now().strftime("%H:%M").to_string();
        self.stale |= is_new || hover != self.hover || clock != self.clock;
        self.hover = hover;
        self.clock = clock;
        if self.stale {
            scene.draw(canvas, view, &self.clock, hover);
            // Otherwise it tries again once a buffer is free, which is an event.
            if app.show(canvas, &scene.areas(), queue)? {
                self.stale = false;
                self.visible = true;
            }
        }
        Ok(())
    }
}

#[must_use]
pub fn until_next_minute() -> Duration {
    let second = u64::try_from(ZonedDateTime::now().second()).unwrap_or_default();
    Duration::from_secs(60_u64.saturating_sub(second).max(1))
}
