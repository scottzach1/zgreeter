//! The login screen.

use zgreeter_core::{
    config::{Colour, Config},
    layout,
    login::Key,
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
        let mut load = |path: &Option<String>| {
            let picture = Picture::load(path.as_deref()?);
            picture.map_err(&mut complain).ok()
        };
        if let Some(wallpaper) = load(&config.wallpaper) {
            background.blurred(
                &wallpaper,
                layout::BLUR,
                layout::CONTRAST,
                layout::BRIGHTNESS,
            );
        }
        let picture = load(&config.picture);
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
            top: (top as usize).min(height),
            right: (width / 2 + half_width as usize).min(width),
            bottom: (bottom as usize).min(height),
        };
        let middle = height as f32 / 2.0;
        let (half_width, up, down) = layout::MIDDLE_AREA;
        let (bottom_half_width, bottom_height) = layout::BOTTOM_AREA;
        [
            area(half_width, middle - up, middle + down),
            area(
                bottom_half_width,
                height as f32 - bottom_height,
                height as f32,
            ),
        ]
    }

    /// The key that a click at this place stands for.
    #[must_use]
    pub fn key_at(&self, (x, y): (f64, f64), view: &View) -> Option<Key> {
        let (x, y) = (x as f32, y as f32);
        if self.name_rect(view).is_some_and(|rect| rect.contains(x, y)) {
            return Some(Key::OtherUser);
        }
        let mut keys = self.bottom_line(view).into_iter();
        keys.find(|(rect, ..)| rect.grown(layout::CLICK_MARGIN).contains(x, y))
            .map(|(.., key)| key)
    }

    /// `clock` is the time as it should be shown, and `hover` what the mouse is over.
    pub fn draw(&self, canvas: &mut Canvas, view: &View, clock: &str, hover: Option<Key>) {
        let areas = self.areas();
        for area in areas {
            canvas.restore(&self.background, area);
        }
        canvas.clip = areas[0];
        self.draw_middle(canvas, view, clock, hover == Some(Key::OtherUser));
        canvas.clip = areas[1];
        self.draw_bottom(canvas, view, hover);
    }

    fn draw_middle(&self, canvas: &mut Canvas, view: &View, clock: &str, hover: bool) {
        let colours = &self.config.colors;
        let middle = canvas.height as f32 / 2.0;
        if let Some(picture) = &self.picture {
            let size = (layout::PICTURE, layout::PICTURE);
            let rect = centred(canvas, size, layout::PICTURE_UP);
            if view.has_picture {
                canvas.picture(rect, picture);
            } else {
                canvas.pill(rect, colours.base);
                let letter: String = view.user.chars().take(1).collect();
                let y = rect.y + rect.height / 2.0;
                let letter = letter.to_uppercase();
                self.font()
                    .label(canvas, layout::LETTER_POINTS, y, &letter, colours.accent);
            }
        }
        let clock_y = middle - layout::CLOCK_UP;
        self.clock_font()
            .label(canvas, layout::CLOCK_POINTS, clock_y, clock, colours.clock);
        let name_y = middle - layout::NAME_UP;
        self.font().label(
            canvas,
            layout::NAME_POINTS,
            name_y,
            view.user,
            if hover { colours.text } else { colours.user },
        );

        let rect = centred(canvas, layout::BOX, layout::BOX_UP);
        self.draw_box(canvas, view, rect);
        let top = rect.y + rect.height + layout::MESSAGE_GAP;
        self.draw_message(canvas, view.message, top);
    }

    fn draw_bottom(&self, canvas: &mut Canvas, view: &View, hover: Option<Key>) {
        let colours = &self.config.colors;
        for (rect, text, key) in self.bottom_line(view) {
            let colour = if hover == Some(key) || view.power.is_some() {
                colours.text
            } else {
                colours.user
            };
            let y = rect.y + rect.height / 2.0;
            self.font()
                .text(canvas, layout::BOTTOM_POINTS, (rect.x, y), text, colour);
        }
    }

    /// Without the picture, which is large and easily clicked by accident.
    fn name_rect(&self, view: &View) -> Option<Rect> {
        let font = self.font().0?;
        let width = font.width(layout::NAME_POINTS, view.user);
        let (height, _) = font.line(layout::NAME_POINTS);
        let rect = centred(&self.background, (width, height), layout::NAME_UP);
        Some(rect.grown(layout::CLICK_MARGIN))
    }

    /// What the bottom of the screen says, where, and which key it stands for.
    fn bottom_line(&self, view: &View) -> Vec<(Rect, &'static str, Key)> {
        let (from_edge, texts) = match view.power {
            None => (
                layout::BOTTOM_FROM_EDGE,
                vec![
                    ("F1  Restart", Key::Power(Power::Restart)),
                    ("F2  Shut down", Key::Power(Power::ShutDown)),
                    ("F3  Text login", Key::Power(Power::TextLogin)),
                    ("F4  Other user", Key::OtherUser),
                ],
            ),
            Some(power) => {
                let text = match power {
                    Power::Restart => "Press F1 or click again to restart",
                    Power::ShutDown => "Press F2 or click again to shut down",
                    Power::TextLogin => "Press F3 or click again for the text login",
                };
                (layout::CONFIRM_FROM_EDGE, vec![(text, Key::Power(power))])
            }
        };
        let Some(font) = self.font().0 else {
            return vec![];
        };
        let width = |text| font.width(layout::BOTTOM_POINTS, text);
        let (height, _) = font.line(layout::BOTTOM_POINTS);
        let all: f32 = texts.iter().map(|(text, _)| width(text)).sum();
        let gaps = (texts.len() - 1) as f32 * layout::BOTTOM_GAP;
        let mut x = (self.background.width as f32 - all - gaps) / 2.0;
        let y = self.background.height as f32 - from_edge - height / 2.0;
        let mut line = Vec::new();
        for (text, key) in texts {
            let width = width(text);
            let rect = Rect {
                x,
                y,
                width,
                height,
            };
            line.push((rect, text, key));
            x += width + layout::BOTTOM_GAP;
        }
        line
    }

    fn draw_box(&self, canvas: &mut Canvas, view: &View, rect: Rect) {
        let colours = &self.config.colors;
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
            left: (rect.x as usize).clamp(clip.left, clip.right),
            right: ((rect.x + rect.width) as usize).clamp(clip.left, clip.right),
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

    fn draw_message(&self, canvas: &mut Canvas, message: &str, top: f32) {
        let text = self.font();
        let Some(font) = text.0 else {
            return;
        };
        let points = layout::MESSAGE_POINTS;
        let measure = |text: &str| font.width(points, text);
        let (height, _) = font.line(points);
        let mut y = top + height / 2.0;
        for line in layout::wrap(message, layout::MESSAGE_WIDTH, measure) {
            text.label(canvas, points, y, &line, self.config.colors.text);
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
        let x = (canvas.width as f32 - font.width(points, text)) / 2.0;
        self.text(canvas, points, (x, y), text, colour);
    }

    /// From `x` to the right.
    fn text(
        &self,
        canvas: &mut Canvas,
        points: f32,
        (x, y): (f32, f32),
        text: &str,
        colour: Colour,
    ) {
        let Some(font) = self.0 else {
            return;
        };
        let (height, ascent) = font.line(points);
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
