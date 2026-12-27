//! The mouse: where it is, its clicks, and its arrow.

use std::os::{fd::AsFd as _, unix::fs::FileExt as _};

use wayland_client::{
    Connection, Dispatch, Proxy as _, QueueHandle, WEnum,
    protocol::{
        wl_compositor::WlCompositor,
        wl_pointer::{self, ButtonState, WlPointer},
        wl_shm::{Format, WlShm},
        wl_surface::WlSurface,
    },
};

use crate::window::{App, shared_memory};

/// From linux/input-event-codes.h.
const LEFT_BUTTON: u32 = 0x110;
/// The mouse arrow, with its tip at the top left.
const ARROW: [&str; 19] = [
    "#            ",
    "##           ",
    "#.#          ",
    "#..#         ",
    "#...#        ",
    "#....#       ",
    "#.....#      ",
    "#......#     ",
    "#.......#    ",
    "#........#   ",
    "#.........#  ",
    "#..........# ",
    "#......######",
    "#...#..#     ",
    "#..# #..#    ",
    "#.#  #..#    ",
    "##    #..#   ",
    "      #..#   ",
    "       ##    ",
];

#[derive(Default)]
pub struct Mouse {
    /// None until it moves, so that the arrow does not cover the box at the start.
    pub place: Option<(f64, f64)>,
    /// Where the left button was pressed.
    pub click: Option<(f64, f64)>,
    /// Of the last time that it came into the window.
    serial: u32,
    arrow: Option<WlSurface>,
}

impl Mouse {
    /// Our own, as cage has none to offer once it has been hidden.
    pub fn make_arrow(
        &mut self,
        compositor: &WlCompositor,
        shm: &WlShm,
        queue: &QueueHandle<App>,
    ) -> Result<(), String> {
        let pixels: Vec<u8> = ARROW
            .iter()
            .flat_map(|row| row.bytes())
            .flat_map(|pixel| match pixel {
                b'#' => [0x1e, 0x1e, 0x1e, 0xff],
                b'.' => [0xff; 4],
                _ => [0; 4],
            })
            .collect();
        let memory = shared_memory(pixels.len())?;
        memory
            .write_all_at(&pixels, 0)
            .map_err(|error| format!("cannot write the mouse arrow: {error}"))?;
        let (width, height) = (ARROW[0].len() as i32, ARROW.len() as i32);
        let pool = shm.create_pool(memory.as_fd(), pixels.len() as i32, queue, ());
        let format = Format::Argb8888;
        let buffer = pool.create_buffer(0, width, height, width * 4, format, queue, ());
        pool.destroy();
        let arrow = compositor.create_surface(queue, ());
        arrow.attach(Some(&buffer), 0, 0);
        arrow.damage_buffer(0, 0, width, height);
        arrow.commit();
        self.arrow = Some(arrow);
        Ok(())
    }
}

impl Dispatch<WlPointer, ()> for App {
    fn event(
        app: &mut Self,
        pointer: &WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if !pointer.is_alive() {
            return;
        }
        let mouse = &mut app.mouse;
        match event {
            wl_pointer::Event::Enter { serial, .. } => {
                mouse.serial = serial;
                mouse.place = None;
                pointer.set_cursor(serial, None, 0, 0);
            }
            wl_pointer::Event::Leave { .. } => mouse.place = None,
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if mouse.place.is_none() {
                    pointer.set_cursor(mouse.serial, mouse.arrow.as_ref(), 0, 0);
                }
                mouse.place = Some((surface_x, surface_y));
            }
            wl_pointer::Event::Button {
                button: LEFT_BUTTON,
                state: WEnum::Value(ButtonState::Pressed),
                ..
            } => mouse.click = mouse.place,
            _ => {}
        }
    }
}
