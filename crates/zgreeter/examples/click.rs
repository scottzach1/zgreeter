//! Moves a virtual mouse to a place and clicks, for dev/headless.sh.
//!
//! Usage: `click WIDTH HEIGHT X Y [TIMES]`, with the size of the screen.

use std::time::Duration;

use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_pointer::ButtonState, wl_registry, wl_registry::WlRegistry},
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

const LEFT_BUTTON: u32 = 0x110;

struct App;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let numbers: Vec<u32> = std::env::args()
        .skip(1)
        .map(|text| text.parse())
        .collect::<Result<_, _>>()?;
    let (&[width, height, x, y], times) = numbers.split_first_chunk().ok_or("four numbers")?;
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<App>(&connection)?;
    let handle = queue.handle();
    let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&handle, 1..=1, ())?;
    let mouse = manager.create_virtual_pointer(None, &handle, ());
    for x in [x.saturating_sub(1), x] {
        mouse.motion_absolute(0, x, y, width, height);
        mouse.frame();
        queue.roundtrip(&mut App)?;
        // zgreeter first has to notice that there is a mouse.
        pause();
    }
    for _ in 0..times.first().copied().unwrap_or(1) {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            mouse.button(0, LEFT_BUTTON, state);
            mouse.frame();
        }
        queue.roundtrip(&mut App)?;
    }
    // The mouse is gone once this ends.
    pause();
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "this is a test program without a main loop"
)]
fn pause() {
    std::thread::sleep(Duration::from_millis(200));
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

delegate_noop!(App: ZwlrVirtualPointerManagerV1);
delegate_noop!(App: ZwlrVirtualPointerV1);
