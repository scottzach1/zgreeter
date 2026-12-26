//! The login screen.

use zgreeter_core::{
    config::{Colour, Config},
    layout::{self, Place},
    view::{BoxState, Content, Power, View},
};

use crate::draw::{Canvas, Font, Picture, Rect};

pub struct Scene {
    config: Config,
    place: Place,
    background: Canvas,
    picture: Option<Picture>,
    clock_font: Option<Font>,
    font: Option<Font>,
    italic_font: Option<Font>,
}

impl Scene {
    /// What cannot be read is left out, because looks must not stop a login. `complain` gets
    /// the reasons.
    pub fn new(
        config: Config,
        place: Place,
        (width, height): (usize, usize),
        mut complain: impl FnMut(String),
    ) -> Self {
        let mut background = Canvas::new(width, height, config.colors.base);
        match Picture::load(&config.wallpaper) {
            Ok(wallpaper) => background.blurred(
                &wallpaper,
                layout::BLUR,
                layout::CONTRAST,
                layout::BRIGHTNESS,
            ),
            Err(error) => complain(error),
        }
        let picture = config.picture.as_deref().map(Picture::load);
        let picture = picture.and_then(|picture| picture.map_err(&mut complain).ok());
        let mut font = |path: &str| Font::load(path).map_err(&mut complain).ok();
        Self {
            clock_font: font(&config.clock_font),
            font: font(&config.font),
            italic_font: font(&config.italic_font),
            picture,
            background,
            place,
            config,
        }
    }

    /// `clock` is the time as it should be shown.
    #[must_use]
    pub fn draw(&self, view: &View, clock: &str) -> Canvas {
        let colours = &self.config.colors;
        let mut canvas = self.background.clone();
        let middle = canvas.height as f32 / 2.0;

        if let Some(picture) = &self.picture {
            let size = (layout::PICTURE, layout::PICTURE);
            canvas.picture(centred(&canvas, size, self.place.picture_up()), picture);
        }
        let clock_y = middle - self.place.clock_up();
        self.clock_font().label(
            &mut canvas,
            layout::CLOCK_POINTS,
            clock_y,
            clock,
            colours.clock,
        );
        let name_y = middle - layout::NAME_UP;
        self.font().label(
            &mut canvas,
            layout::NAME_POINTS,
            name_y,
            &self.config.user,
            colours.user,
        );

        self.draw_box(&mut canvas, view);
        self.draw_message(&mut canvas, view);

        let (text, colour) = match view.power {
            None => ("F1  Restart     F2  Shut down", colours.user),
            Some(Power::Restart) => ("Press F1 again to restart", colours.text),
            Some(Power::ShutDown) => ("Press F2 again to shut down", colours.text),
        };
        let bottom = canvas.height as f32 - layout::POWER_BOTTOM;
        self.font()
            .label(&mut canvas, layout::POWER_POINTS, bottom, text, colour);
        canvas
    }

    fn draw_box(&self, canvas: &mut Canvas, view: &View) {
        let colours = &self.config.colors;
        let rect = centred(canvas, layout::BOX, layout::BOX_UP);
        let outline = match view.state {
            BoxState::Ready => colours.accent,
            BoxState::Checking => colours.green,
            BoxState::Failed => colours.red,
        };
        canvas.pill(rect.grown(layout::OUTLINE), outline);
        canvas.pill(rect, colours.base);

        let y = rect.y + rect.height / 2.0;
        match view.content {
            Content::Prompt(text) => {
                self.italic_font()
                    .label(canvas, layout::BOX_POINTS, y, text, colours.text);
            }
            Content::Text(text) => {
                self.font()
                    .label(canvas, layout::BOX_POINTS, y, text, colours.text);
            }
            Content::Dots(count) => {
                for x in layout::dots(count) {
                    let dot = Rect {
                        x: rect.x + x,
                        y: y - layout::DOT / 2.0,
                        width: layout::DOT,
                        height: layout::DOT,
                    };
                    canvas.pill(dot, colours.text);
                }
            }
        }
    }

    fn draw_message(&self, canvas: &mut Canvas, view: &View) {
        let Some(font) = self.font().0 else {
            return;
        };
        let points = layout::MESSAGE_POINTS;
        let lines = layout::wrap(view.message, layout::MESSAGE_WIDTH, |text| {
            font.width(points, text)
        });
        let (height, _) = font.line(points);
        let rect = centred(canvas, layout::BOX, layout::BOX_UP);
        let mut y = rect.y + rect.height + layout::MESSAGE_GAP + height / 2.0;
        for line in lines {
            self.font()
                .label(canvas, points, y, &line, self.config.colors.text);
            y += height;
        }
    }

    fn clock_font(&self) -> Text<'_> {
        Text(self.clock_font.as_ref().or(self.font.as_ref()))
    }

    fn font(&self) -> Text<'_> {
        Text(self.font.as_ref().or(self.italic_font.as_ref()))
    }

    fn italic_font(&self) -> Text<'_> {
        Text(self.italic_font.as_ref().or(self.font.as_ref()))
    }
}

/// Nothing is written if no font could be read.
struct Text<'a>(Option<&'a Font>);

impl Text<'_> {
    /// In the middle of the screen, with the middle of the line at `y`.
    fn label(&self, canvas: &mut Canvas, points: f32, y: f32, text: &str, colour: Colour) {
        let Some(font) = self.0 else {
            return;
        };
        let (height, ascent) = font.line(points);
        let x = (canvas.width as f32 - font.width(points, text)) / 2.0;
        // On whole pixels, so that lines are sharp.
        let baseline = (y - height / 2.0 + ascent).round();
        canvas.text(font, points, (x.round(), baseline), text, colour);
    }
}

/// In the middle of the screen, and `up` from there.
fn centred(canvas: &Canvas, (width, height): (f32, f32), up: f32) -> Rect {
    Rect {
        x: ((canvas.width as f32 - width) / 2.0).round(),
        y: ((canvas.height as f32 - height) / 2.0 - up).round(),
        width,
        height,
    }
}
