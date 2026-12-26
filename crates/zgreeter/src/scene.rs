//! The login screen.

use zgreeter_core::{
    config::{Colour, Config},
    layout,
    view::{BoxState, Content, Power, View},
};

use crate::draw::{Area, Canvas, Font, Picture, Rect};

pub struct Scene {
    config: Config,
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
            config,
        }
    }

    /// To draw on, again and again.
    #[must_use]
    pub fn canvas(&self) -> Canvas {
        self.background.clone()
    }

    /// The only parts that `draw` changes.
    #[must_use]
    pub fn areas(&self) -> [Area; 2] {
        let (width, height) = (self.background.width, self.background.height);
        let area = |half_width: f32, top: f32, bottom: f32| Area {
            left: (width / 2).saturating_sub(half_width as usize),
            top: (top.max(0.0) as usize).min(height),
            right: (width / 2 + half_width as usize).min(width),
            bottom: (bottom.max(0.0) as usize).min(height),
        };
        let middle = height as f32 / 2.0;
        let (half_width, up, down) = layout::MIDDLE_AREA;
        let (power_width, power_height) = layout::POWER_AREA;
        [
            area(half_width, middle - up, middle + down),
            area(power_width, height as f32 - power_height, height as f32),
        ]
    }

    /// `clock` is the time as it should be shown.
    pub fn draw(&self, canvas: &mut Canvas, view: &View, clock: &str) {
        let areas = self.areas();
        for area in areas {
            canvas.restore(&self.background, area);
        }
        canvas.clip = areas[0];
        self.draw_middle(canvas, view, clock);
        canvas.clip = areas[1];
        self.draw_power(canvas, view);
    }

    fn draw_middle(&self, canvas: &mut Canvas, view: &View, clock: &str) {
        let colours = &self.config.colors;
        let middle = canvas.height as f32 / 2.0;
        if let Some(picture) = &self.picture {
            let size = (layout::PICTURE, layout::PICTURE);
            canvas.picture(centred(canvas, size, layout::PICTURE_UP), picture);
        }
        let clock_y = middle - layout::CLOCK_UP;
        self.clock_font()
            .label(canvas, layout::CLOCK_POINTS, clock_y, clock, colours.clock);
        let name_y = middle - layout::NAME_UP;
        self.font().label(
            canvas,
            layout::NAME_POINTS,
            name_y,
            &self.config.user,
            colours.user,
        );

        self.draw_box(canvas, view);
        self.draw_message(canvas, view);
    }

    fn draw_power(&self, canvas: &mut Canvas, view: &View) {
        let colours = &self.config.colors;
        let (text, colour) = match view.power {
            None => (
                "F1  Restart     F2  Shut down     F3  Text login",
                colours.user,
            ),
            Some(Power::Restart) => ("Press F1 again to restart", colours.text),
            Some(Power::ShutDown) => ("Press F2 again to shut down", colours.text),
            Some(Power::TextLogin) => ("Press F3 again for the text login", colours.text),
        };
        let bottom = canvas.height as f32 - layout::POWER_BOTTOM;
        self.font()
            .label(canvas, layout::POWER_POINTS, bottom, text, colour);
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

        // Nothing that is typed or asked may leave the box.
        let clip = canvas.clip;
        canvas.clip = Area {
            left: clip.left.max(rect.x.max(0.0) as usize).min(clip.right),
            right: clip
                .right
                .min((rect.x + rect.width).max(0.0) as usize)
                .max(clip.left),
            ..clip
        };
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
        canvas.clip = clip;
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
