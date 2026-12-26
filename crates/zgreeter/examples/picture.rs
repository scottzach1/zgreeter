//! Draws every state of the login screen as a PNG, without a compositor.
//!
//! Usage: `cargo run --release --example picture -- CONFIG FOLDER [WIDTH HEIGHT]`

use std::{fs::File, io::BufWriter, path::Path};

use zgreeter::{draw::Canvas, scene::Scene};
use zgreeter_core::{
    config::Config,
    view::{BoxState, Content, Power, View},
};

const LOCKED: &str = "The account is locked due to 3 failed logins.\n(9 minutes left to unlock)";

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (config, folder, size) = match arguments.as_slice() {
        [config, folder] => (config, folder, (5120, 1440)),
        [config, folder, width, height] => {
            let number = |text: &String| text.parse().map_err(|error| format!("{text}: {error}"));
            (config, folder, (number(width)?, number(height)?))
        }
        _ => return Err("usage: picture CONFIG FOLDER [WIDTH HEIGHT]".into()),
    };
    let config = std::fs::read_to_string(config).map_err(|error| format!("{config}: {error}"))?;
    let config = Config::parse(&config)?;

    let user = config.user.clone();
    let empty = View {
        user: &user,
        has_picture: true,
        state: BoxState::Ready,
        content: Content::Prompt("Password..."),
        message: "",
        power: None,
    };
    let typed = Content::Dots(9);
    let failed = View {
        state: BoxState::Failed,
        content: Content::Prompt("Wrong password"),
        ..empty
    };
    let other = View {
        user: "alice",
        has_picture: false,
        ..empty
    };
    let views = [
        ("other", other),
        (
            "other-name",
            View {
                user: "Other user",
                content: Content::Prompt("User name"),
                message: "Escape leads back to zaci",
                ..other
            },
        ),
        ("empty", empty),
        (
            "typed",
            View {
                content: typed,
                ..empty
            },
        ),
        (
            "checking",
            View {
                state: BoxState::Checking,
                content: typed,
                ..empty
            },
        ),
        ("failed", failed),
        (
            "locked",
            View {
                message: LOCKED,
                ..failed
            },
        ),
        (
            "restart",
            View {
                power: Some(Power::Restart),
                ..empty
            },
        ),
        (
            "text-login",
            View {
                power: Some(Power::TextLogin),
                ..empty
            },
        ),
        (
            "shut-down",
            View {
                power: Some(Power::ShutDown),
                ..empty
            },
        ),
    ];
    let start = std::time::Instant::now();
    let scene = Scene::new(config, size, |error| eprintln!("{error}"));
    println!("background: {:?}", start.elapsed());
    let mut canvas = scene.canvas();
    for (name, view) in &views {
        let start = std::time::Instant::now();
        scene.draw(&mut canvas, view, "11:18", None);
        println!("{name}: {:?}", start.elapsed());
        save(&canvas, &Path::new(folder).join(format!("{name}.png")))?;
    }
    Ok(())
}

fn save(canvas: &Canvas, path: &Path) -> Result<(), String> {
    let file = File::create(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut encoder = png::Encoder::new(
        BufWriter::new(file),
        canvas.width as u32,
        canvas.height as u32,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let data: Vec<u8> = canvas
        .pixels
        .iter()
        .flat_map(|&[blue, green, red, _]| [red, green, blue])
        .collect();
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer
        .write_image_data(&data)
        .map_err(|error| error.to_string())
}
