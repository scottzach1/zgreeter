//! The fullscreen window: its buffers, and events from the compositor.

use std::{
    fs::File,
    os::{fd::AsFd as _, unix::fs::FileExt as _},
};

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalList, GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_compositor::WlCompositor,
        wl_keyboard::WlKeyboard,
        wl_pointer::WlPointer,
        wl_registry::{self, WlRegistry},
        wl_seat::{self, Capability, WlSeat},
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::xdg::shell::client::{
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::{self, XdgToplevel},
    xdg_wm_base::{self, XdgWmBase},
};
use wayland_protocols_wlr::output_management::v1::client::zwlr_output_manager_v1::ZwlrOutputManagerV1;
use zgreeter_core::login::Event;

use crate::{
    draw::{Area, Canvas},
    keyboard::Keyboard,
    mode::Screens,
    mouse::Mouse,
};

/// Larger than any screen. Keeps the sizes below in range.
const MAX_SIDE: i32 = 16384;
/// Everything that events of the compositor change.
pub struct App {
    pub screens: Screens,
    pub keyboard: Keyboard,
    pub mouse: Mouse,
    /// For the login, in the order in which they happened.
    pub events: Vec<Event>,
    /// The size to draw in, once the compositor has said it.
    pub size: Option<(usize, usize)>,
    pub closed: bool,
    pub error: Option<String>,
    shm: WlShm,
    wl_keyboard: Option<WlKeyboard>,
    wl_pointer: Option<WlPointer>,
    surface: Option<Surface>,
    asked_size: (i32, i32),
    buffers: Vec<Buffer>,
    memory: Option<File>,
}

struct Surface {
    surface: WlSurface,
    _window: XdgSurface,
    _toplevel: XdgToplevel,
}

struct Buffer {
    buffer: WlBuffer,
    busy: bool,
    /// Whether it has the parts that never change.
    filled: bool,
}

impl App {
    pub fn connect(
        screens: Screens,
    ) -> Result<(Connection, EventQueue<Self>, GlobalList, Self), String> {
        let connection = Connection::connect_to_env()
            .map_err(|error| format!("cannot reach the compositor: {error}"))?;
        let (globals, queue) = registry_queue_init::<Self>(&connection)
            .map_err(|error| format!("cannot talk to the compositor: {error}"))?;
        let handle = queue.handle();
        let missing = |error| format!("the compositor lacks something: {error}");
        let shm = globals.bind(&handle, 1..=1, ()).map_err(missing)?;
        let _: WlSeat = globals.bind(&handle, 1..=5, ()).map_err(missing)?;
        let mut app = Self {
            screens,
            keyboard: Keyboard::default(),
            mouse: Mouse::default(),
            events: Vec::new(),
            size: None,
            closed: false,
            error: None,
            shm,
            wl_keyboard: None,
            wl_pointer: None,
            surface: None,
            asked_size: (0, 0),
            buffers: Vec::new(),
            memory: None,
        };
        if !app.screens.settled()
            && globals
                .bind::<ZwlrOutputManagerV1, _, _>(&handle, 1..=1, ())
                .is_err()
        {
            app.screens.give_up("the compositor cannot change it");
        }
        Ok((connection, queue, globals, app))
    }

    #[must_use]
    pub fn is_open(&self) -> bool {
        self.surface.is_some()
    }

    /// Opens the window. The first size follows as an event.
    pub fn open(&mut self, globals: &GlobalList, queue: &QueueHandle<Self>) -> Result<(), String> {
        let missing = |error| format!("the compositor lacks something: {error}");
        let compositor: WlCompositor = globals.bind(queue, 4..=4, ()).map_err(missing)?;
        let shell: XdgWmBase = globals.bind(queue, 1..=1, ()).map_err(missing)?;
        let surface = compositor.create_surface(queue, ());
        let window = shell.get_xdg_surface(&surface, queue, ());
        let toplevel = window.get_toplevel(queue, ());
        toplevel.set_title("Login".into());
        toplevel.set_app_id("zgreeter".into());
        toplevel.set_fullscreen(None);
        surface.commit();
        self.mouse.make_arrow(&compositor, &self.shm, queue)?;
        self.surface = Some(Surface {
            surface,
            _window: window,
            _toplevel: toplevel,
        });
        Ok(())
    }

    /// Shows the canvas. Only `areas` can differ from the last one of this size. Returns false
    /// if the compositor still reads both buffers, and then it has to be tried again.
    pub fn show(
        &mut self,
        canvas: &Canvas,
        areas: &[Area],
        queue: &QueueHandle<Self>,
    ) -> Result<bool, String> {
        let bytes = canvas.pixels.len() * 4;
        if self.buffers.is_empty() {
            self.make_buffers(canvas, queue)?;
        }
        let (Some(surface), Some(memory)) = (&self.surface, &self.memory) else {
            return Ok(false);
        };
        let free = self.buffers.iter().position(|buffer| !buffer.busy);
        let Some(index) = free else {
            return Ok(false);
        };
        let buffer = &mut self.buffers[index];
        let start = index * bytes;
        // Written through the file and not mapped, which would need `unsafe`.
        let write = |pixels: &[[u8; 4]], at: usize| {
            memory
                .write_all_at(pixels.as_flattened(), (start + at * 4) as u64)
                .map_err(|error| format!("cannot write the picture: {error}"))
        };
        if buffer.filled {
            for area in areas {
                for y in area.top..area.bottom {
                    let row = y * canvas.width;
                    write(
                        &canvas.pixels[row + area.left..row + area.right],
                        row + area.left,
                    )?;
                }
            }
        } else {
            write(&canvas.pixels, 0)?;
            buffer.filled = true;
        }
        buffer.busy = true;
        surface.surface.attach(Some(&buffer.buffer), 0, 0);
        // All of it, as the two buffers take turns and one of them can be new.
        surface
            .surface
            .damage_buffer(0, 0, canvas.width as i32, canvas.height as i32);
        surface.surface.commit();
        Ok(true)
    }

    fn make_buffers(&mut self, canvas: &Canvas, queue: &QueueHandle<Self>) -> Result<(), String> {
        const COUNT: usize = 2;
        let bytes = canvas.pixels.len() * 4;
        let memory = shared_memory(bytes * COUNT)?;
        let size = i32::try_from(bytes * COUNT).map_err(|error| error.to_string())?;
        let pool = self.shm.create_pool(memory.as_fd(), size, queue, ());
        for index in 0..COUNT {
            let buffer = pool.create_buffer(
                (index * bytes) as i32,
                canvas.width as i32,
                canvas.height as i32,
                (canvas.width * 4) as i32,
                Format::Xrgb8888,
                queue,
                (),
            );
            self.buffers.push(Buffer {
                buffer,
                busy: false,
                filled: false,
            });
        }
        pool.destroy();
        self.memory = Some(memory);
        Ok(())
    }
}

/// Memory to share with the compositor.
pub fn shared_memory(size: usize) -> Result<File, String> {
    let memory = memfd_create("zgreeter", MemfdFlags::CLOEXEC).map(File::from);
    memory
        .map_err(std::io::Error::from)
        .and_then(|memory| memory.set_len(size as u64).map(|()| memory))
        .map_err(|error| format!("cannot get memory for a picture: {error}"))
}

impl Dispatch<WlRegistry, GlobalListContents> for App {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgWmBase, ()> for App {
    fn event(
        _: &mut Self,
        shell: &XdgWmBase,
        event: xdg_wm_base::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<XdgToplevel, ()> for App {
    fn event(
        app: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                app.asked_size = (width, height);
            }
            xdg_toplevel::Event::Close => app.closed = true,
            _ => {}
        }
    }
}

impl Dispatch<XdgSurface, ()> for App {
    fn event(
        app: &mut Self,
        surface: &XdgSurface,
        event: xdg_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let xdg_surface::Event::Configure { serial } = event else {
            return;
        };
        surface.ack_configure(serial);
        let size = match app.asked_size {
            // The compositor leaves it to us.
            (0, _) | (_, 0) => app.size.unwrap_or((1280, 720)),
            (width, height) => (
                width.clamp(1, MAX_SIDE) as usize,
                height.clamp(1, MAX_SIDE) as usize,
            ),
        };
        if app.size != Some(size) {
            app.size = Some(size);
            for old in app.buffers.drain(..) {
                old.buffer.destroy();
            }
            app.memory = None;
        }
    }
}

impl Dispatch<WlBuffer, ()> for App {
    fn event(
        app: &mut Self,
        buffer: &WlBuffer,
        event: wl_buffer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event
            && let Some(known) = app.buffers.iter_mut().find(|known| known.buffer == *buffer)
        {
            known.busy = false;
        }
    }
}

impl Dispatch<WlSeat, ()> for App {
    fn event(
        app: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        else {
            return;
        };
        if !capabilities.contains(Capability::Keyboard) {
            app.keyboard.release_all();
            if let Some(keyboard) = app.wl_keyboard.take() {
                keyboard.release();
            }
        } else if app.wl_keyboard.is_none() {
            app.wl_keyboard = Some(seat.get_keyboard(queue, ()));
        }
        if !capabilities.contains(Capability::Pointer) {
            app.mouse.place = None;
            if let Some(pointer) = app.wl_pointer.take() {
                pointer.release();
            }
        } else if app.wl_pointer.is_none() {
            app.wl_pointer = Some(seat.get_pointer(queue, ()));
        }
    }
}

delegate_noop!(App: ignore WlCompositor);
delegate_noop!(App: ignore WlShm);
delegate_noop!(App: ignore WlShmPool);
delegate_noop!(App: ignore WlSurface);
