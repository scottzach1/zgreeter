//! Drawing into memory: pictures, blur, text and rounded boxes.
//!
//! Colours are mixed as they are stored, without converting them to linear light, because
//! that is what hyprlock does.

use std::{fs::File, io::BufReader};

use ab_glyph::{Font as _, FontVec, ScaleFont as _, point};
use zgreeter_core::config::Colour;

/// The largest side of a picture. Enough for any screen, and keeps the sizes below in range.
const MAX_SIDE: u32 = 16384;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    #[must_use]
    pub fn contains(self, x: f32, y: f32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    #[must_use]
    pub fn grown(self, by: f32) -> Self {
        Self {
            x: self.x - by,
            y: self.y - by,
            width: self.width + 2.0 * by,
            height: self.height + 2.0 * by,
        }
    }
}

/// Whole pixels, without `right` and `bottom` themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

/// Red, green, blue and alpha, with the colours already multiplied by alpha.
pub struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

impl Picture {
    pub fn load(path: &str) -> Result<Self, String> {
        Self::decode(path).map_err(|error| format!("{path}: {error}"))
    }

    fn decode(path: &str) -> Result<Self, String> {
        let file = File::open(path).map_err(|error| error.to_string())?;
        let mut decoder = png::Decoder::new(BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
        let (width, height) = reader.info().size();
        if width == 0 || height == 0 || width.max(height) > MAX_SIDE {
            return Err(format!("{width}x{height} is not a size that works"));
        }
        let size = reader.output_buffer_size().ok_or("too large")?;
        let mut data = vec![0; size];
        let info = reader
            .next_frame(&mut data)
            .map_err(|error| error.to_string())?;
        let over = |c: u8, a: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
        let data = &data[..info.buffer_size()];
        let pixels = match info.color_type {
            png::ColorType::Rgb => pixels(data, |[r, g, b]| [r, g, b, 255]),
            png::ColorType::Rgba => {
                pixels(data, |[r, g, b, a]| [over(r, a), over(g, a), over(b, a), a])
            }
            png::ColorType::Grayscale => pixels(data, |[v]| [v, v, v, 255]),
            png::ColorType::GrayscaleAlpha => pixels(data, |[v, a]| {
                let v = over(v, a);
                [v, v, v, a]
            }),
            png::ColorType::Indexed => return Err("the palette was not resolved".into()),
        };
        Ok(Self {
            width: width as usize,
            height: height as usize,
            pixels,
        })
    }

    /// Fills `width`x`height` and cuts off what is too much, as hyprlock does. Every value is
    /// the average of 16 places, which is enough down to a quarter of the size.
    fn cover(&self, width: usize, height: usize) -> impl Fn(usize, usize) -> [f32; 4] {
        let scale = (self.width as f32 / width as f32).min(self.height as f32 / height as f32);
        let left = (self.width as f32 - width as f32 * scale) / 2.0;
        let top = (self.height as f32 - height as f32 * scale) / 2.0;
        move |x, y| {
            let mut sum = [0.0; 4];
            for step in 0..16 {
                let at_x = left + (x as f32 + ((step % 4) as f32 + 0.5) / 4.0) * scale;
                let at_y = top + (y as f32 + ((step / 4) as f32 + 0.5) / 4.0) * scale;
                let at_x = (at_x as usize).min(self.width - 1);
                let at_y = (at_y as usize).min(self.height - 1);
                let pixel = self.pixels[at_y * self.width + at_x];
                for (sum, value) in sum.iter_mut().zip(pixel) {
                    *sum += f32::from(value) / 16.0;
                }
            }
            sum
        }
    }
}

fn pixels<const N: usize>(data: &[u8], convert: impl Fn([u8; N]) -> [u8; 4]) -> Vec<[u8; 4]> {
    let (chunks, _) = data.as_chunks::<N>();
    chunks.iter().map(|&chunk| convert(chunk)).collect()
}

pub struct Font(FontVec);

impl Font {
    pub fn load(path: &str) -> Result<Self, String> {
        let data = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
        FontVec::try_from_vec(data)
            .map(Self)
            .map_err(|error| format!("{path}: {error}"))
    }

    /// Calls `place` with every letter, how far it is from the start, and returns the width.
    fn walk(&self, points: f32, text: &str, mut place: impl FnMut(ab_glyph::GlyphId, f32)) -> f32 {
        let Some(scale) = self.0.pt_to_px_scale(points) else {
            return 0.0;
        };
        let font = self.0.as_scaled(scale);
        let mut x = 0.0;
        let mut previous = None;
        for c in text.chars() {
            let glyph = font.glyph_id(c);
            if let Some(previous) = previous {
                x += font.kern(previous, glyph);
            }
            place(glyph, x);
            x += font.h_advance(glyph);
            previous = Some(glyph);
        }
        x
    }

    #[must_use]
    pub fn width(&self, points: f32, text: &str) -> f32 {
        self.walk(points, text, |_, _| {})
    }

    /// The height of a line, and how much of it is above the baseline.
    #[must_use]
    pub fn line(&self, points: f32) -> (f32, f32) {
        self.0.pt_to_px_scale(points).map_or((0.0, 0.0), |scale| {
            let font = self.0.as_scaled(scale);
            (font.height(), font.ascent())
        })
    }
}

/// Blue, green, red and an unused byte, as `wl_shm` calls `xrgb8888`.
#[derive(Clone)]
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
    /// Nothing is drawn outside of it.
    pub clip: Area,
}

impl Canvas {
    #[must_use]
    pub fn new(width: usize, height: usize, Colour([red, green, blue]): Colour) -> Self {
        Self {
            width,
            height,
            pixels: vec![[blue, green, red, 255]; width * height],
            clip: Area {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
        }
    }

    /// Takes one area from another canvas of the same size.
    pub fn restore(&mut self, from: &Self, area: Area) {
        for y in area.top..area.bottom {
            let row = y * self.width + area.left..y * self.width + area.right;
            self.pixels[row.clone()].copy_from_slice(&from.pixels[row]);
        }
    }

    fn blend(&mut self, x: usize, y: usize, colour: [f32; 3], alpha: f32) {
        let pixel = &mut self.pixels[y * self.width + x];
        for (old, new) in pixel.iter_mut().zip([colour[2], colour[1], colour[0]]) {
            *old = (f32::from(*old) * (1.0 - alpha) + new * alpha).round() as u8;
        }
    }

    /// Calls `alpha` for the middle of every pixel in `rect`, and blends `colour` by that.
    fn paint(&mut self, rect: Rect, mut colour: impl FnMut(usize, usize) -> ([f32; 3], f32)) {
        let clip = self.clip;
        let clamp =
            |value: f32, least: usize, most: usize| (value.max(0.0) as usize).clamp(least, most);
        let columns = clamp(rect.x.floor(), clip.left, clip.right)
            ..clamp((rect.x + rect.width).ceil(), clip.left, clip.right);
        for y in clamp(rect.y.floor(), clip.top, clip.bottom)
            ..clamp((rect.y + rect.height).ceil(), clip.top, clip.bottom)
        {
            for x in columns.clone() {
                let (colour, alpha) = colour(x, y);
                if alpha > 0.0 {
                    self.blend(x, y, colour, alpha.min(1.0));
                }
            }
        }
    }

    /// A box whose ends are half circles.
    pub fn pill(&mut self, rect: Rect, Colour(colour): Colour) {
        let colour = colour.map(f32::from);
        self.paint(rect, |x, y| (colour, inside(rect, x, y)));
    }

    /// Cut to a circle, or to a pill if `rect` is not a square.
    pub fn picture(&mut self, rect: Rect, picture: &Picture) {
        let value = picture.cover(rect.width as usize, rect.height as usize);
        self.paint(rect, |x, y| {
            let [red, green, blue, alpha] = value(
                x.saturating_sub(rect.x as usize),
                y.saturating_sub(rect.y as usize),
            );
            if alpha == 0.0 {
                return ([0.0; 3], 0.0);
            }
            let colour = [red, green, blue].map(|c| (c * 255.0 / alpha).min(255.0));
            (colour, alpha / 255.0 * inside(rect, x, y))
        });
    }

    /// `x` is the left edge, and `y` the baseline.
    pub fn text(
        &mut self,
        font: &Font,
        points: f32,
        (x, y): (f32, f32),
        text: &str,
        Colour(colour): Colour,
    ) {
        let Some(scale) = font.0.pt_to_px_scale(points) else {
            return;
        };
        let colour = colour.map(f32::from);
        font.walk(points, text, |glyph, offset| {
            let glyph = glyph.with_scale_and_position(scale, point(x + offset, y));
            let Some(outline) = font.0.outline_glyph(glyph) else {
                return;
            };
            let bounds = outline.px_bounds();
            outline.draw(|glyph_x, glyph_y, alpha| {
                let x = bounds.min.x as i64 + i64::from(glyph_x);
                let y = bounds.min.y as i64 + i64::from(glyph_y);
                if let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y))
                    && (self.clip.left..self.clip.right).contains(&x)
                    && (self.clip.top..self.clip.bottom).contains(&y)
                {
                    self.blend(x, y, colour, alpha.min(1.0));
                }
            });
        });
    }

    /// The wallpaper, changed as hyprlock does it: contrast, blur, and then brightness.
    pub fn blurred(&mut self, picture: &Picture, deviation: f32, contrast: f32, brightness: f32) {
        // Nothing smaller than this survives the blur, so it can work on much less.
        const PART: usize = 4;
        let width = self.width.div_ceil(PART);
        let height = self.height.div_ceil(PART);
        let value = picture.cover(width, height);
        let gain = |x: f32| {
            let half = |x: f32| 0.5 * (2.0 * x).powf(contrast);
            if x < 0.5 {
                half(x)
            } else {
                1.0 - half(1.0 - x)
            }
        };
        let mut small: Vec<[f32; 3]> = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let [red, green, blue, _] = value(x, y);
                small.push([blue, green, red].map(|c| gain(c / 255.0)));
            }
        }

        // Three box blurs come close to a Gaussian one. A box of `size` has a variance of
        // (size² - 1) / 12.
        let deviation = deviation / PART as f32;
        let size = (4.0 * deviation * deviation + 1.0).sqrt();
        let radius = ((size - 1.0) / 2.0).round() as usize;
        let mut other = small.clone();
        for _ in 0..3 {
            box_blur(&small, &mut other, width, radius, false);
            box_blur(&other, &mut small, width, radius, true);
        }

        for y in 0..self.height {
            let (top, bottom, down) = between(y, PART, height);
            for x in 0..self.width {
                let (left, right, along) = between(x, PART, width);
                let at = |row: usize, column: usize| small[row * width + column];
                let (a, b, c, d) = (
                    at(top, left),
                    at(top, right),
                    at(bottom, left),
                    at(bottom, right),
                );
                let pixel = &mut self.pixels[y * self.width + x];
                for channel in 0..3 {
                    let upper = a[channel] + (b[channel] - a[channel]) * along;
                    let lower = c[channel] + (d[channel] - c[channel]) * along;
                    let value = upper + (lower - upper) * down;
                    pixel[channel] = (value * brightness * 255.0).round() as u8;
                }
            }
        }
    }
}

/// How much of a pixel is inside of a pill, from 0 to 1.
fn inside(rect: Rect, x: usize, y: usize) -> f32 {
    let radius = rect.width.min(rect.height) / 2.0;
    let from_middle = |at: usize, start: f32, length: f32| {
        ((at as f32 + 0.5 - start - length / 2.0).abs() - (length / 2.0 - radius)).max(0.0)
    };
    let distance = from_middle(x, rect.x, rect.width).hypot(from_middle(y, rect.y, rect.height));
    (radius - distance + 0.5).clamp(0.0, 1.0)
}

/// The two places in the small picture that `at` is between, and how far it is to the second.
fn between(at: usize, part: usize, length: usize) -> (usize, usize, f32) {
    let place = ((at as f32 + 0.5) / part as f32 - 0.5).clamp(0.0, (length - 1) as f32);
    let first = place as usize;
    (first, (first + 1).min(length - 1), place - first as f32)
}

/// Averages `2 * radius + 1` neighbours, in rows or in columns. The edges repeat.
fn box_blur(from: &[[f32; 3]], to: &mut [[f32; 3]], width: usize, radius: usize, columns: bool) {
    let height = from.len() / width;
    let (lines, length, line_step, step) = if columns {
        (width, height, 1, width)
    } else {
        (height, width, width, 1)
    };
    let share = 1.0 / (2 * radius + 1) as f32;
    for line in 0..lines {
        let start = line * line_step;
        let at = |index: usize| from[start + index.min(length - 1) * step];
        let mut sum = at(0).map(|value| value * radius as f32);
        for index in 0..=radius {
            add(&mut sum, at(index), 1.0);
        }
        for index in 0..length {
            to[start + index * step] = sum.map(|value| (value * share).clamp(0.0, 1.0));
            add(&mut sum, at(index + radius + 1), 1.0);
            add(&mut sum, at(index.saturating_sub(radius)), -1.0);
        }
    }
}

fn add(sum: &mut [f32; 3], value: [f32; 3], sign: f32) {
    for (sum, value) in sum.iter_mut().zip(value) {
        *sum += value * sign;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: Colour = Colour([0; 3]);
    const WHITE: Colour = Colour([255; 3]);

    #[test]
    fn blur_keeps_plain_colours_and_the_amount_of_light() {
        let flat = vec![[0.5; 3]; 40 * 30];
        let mut out = flat.clone();
        box_blur(&flat, &mut out, 40, 4, false);
        assert!(out.iter().all(|p| (p[0] - 0.5).abs() < 1e-4));

        let mut dot = vec![[0.0; 3]; 40 * 30];
        dot[15 * 40 + 20] = [1.0; 3];
        for columns in [false, true] {
            box_blur(&dot, &mut out, 40, 4, columns);
            let light: f32 = out.iter().map(|p| p[1]).sum();
            assert!((light - 1.0).abs() < 1e-3, "{light}");
        }
    }

    #[test]
    fn a_pill_has_round_ends() {
        let mut canvas = Canvas::new(40, 20, BLACK);
        let rect = Rect {
            x: 5.0,
            y: 5.0,
            width: 30.0,
            height: 10.0,
        };
        canvas.pill(rect, WHITE);
        let at = |x: usize, y: usize| canvas.pixels[y * 40 + x][0];
        assert_eq!(
            (at(20, 5), at(20, 4), at(20, 14), at(20, 15)),
            (255, 0, 255, 0)
        );
        assert_eq!((at(5, 5), at(34, 14)), (0, 0));
        assert_eq!((at(6, 9), at(33, 10)), (255, 255));
    }

    #[test]
    fn nothing_is_drawn_outside() {
        let mut canvas = Canvas::new(10, 10, BLACK);
        for (x, y) in [(-50.0, -50.0), (-5.0, 3.0), (8.0, 8.0), (90.0, 90.0)] {
            canvas.pill(
                Rect {
                    x,
                    y,
                    width: 12.0,
                    height: 6.0,
                },
                WHITE,
            );
        }
        assert_eq!(canvas.pixels.len(), 100);
    }

    #[test]
    fn a_wallpaper_of_another_shape_covers_the_screen() {
        // Red, green and blue columns. A square shows only the one in the middle.
        let row = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
        let picture = Picture {
            width: 3,
            height: 1,
            pixels: row.to_vec(),
        };
        let value = picture.cover(8, 8);
        assert_eq!(value(0, 0), [0.0, 255.0, 0.0, 255.0]);
        assert_eq!(value(7, 7), [0.0, 255.0, 0.0, 255.0]);
    }
}
