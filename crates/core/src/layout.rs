//! Where everything goes. The numbers are those of hyprlock.conf and of hyprlock 0.9.8.
//!
//! Heights count from the middle of the screen upwards, as hyprlock's positions do, and mean
//! the middle of the thing. Only the line at the bottom counts from the edge.

/// Of a screen or a picture, in pixels. Larger than any, and keeps calculations in range.
pub const MAX_SIDE: u32 = 16384;

pub const CLOCK_POINTS: f32 = 64.0;
pub const CLOCK_UP: f32 = 292.0;
pub const NAME_POINTS: f32 = 18.0;
pub const NAME_UP: f32 = 80.0;

pub const BOX: (f32, f32) = (320.0, 50.0);
pub const BOX_UP: f32 = -20.0;
pub const OUTLINE: f32 = 2.0;
/// A quarter of the height, without the fraction.
pub const BOX_POINTS: f32 = 12.0;
/// A quarter of the height, as an even number.
pub const DOT: f32 = 12.0;
/// A fifth of a dot, without the fraction.
const DOT_GAP: f32 = 2.0;

/// Between the name and the clock, so the clock is higher than on the lock screen.
pub const PICTURE: f32 = 128.0;
pub const PICTURE_UP: f32 = 172.0;
/// Of the letter that other users have instead.
pub const LETTER_POINTS: f32 = 48.0;

pub const MESSAGE_POINTS: f32 = 12.0;
/// Below the box, to the top of the first line.
pub const MESSAGE_GAP: f32 = 20.0;
pub const MESSAGE_WIDTH: f32 = 640.0;
const MESSAGE_LINES: usize = 3;

pub const BOTTOM_POINTS: f32 = 10.0;
/// From the bottom of the screen to the middle of the line.
pub const BOTTOM_FROM_EDGE: f32 = 40.0;
/// The question whether it was meant is higher, so that a double click does not answer it.
pub const CONFIRM_FROM_EDGE: f32 = 90.0;
/// Between two of them.
pub const BOTTOM_GAP: f32 = 22.0;
/// How far around a text a click still counts.
pub const CLICK_MARGIN: f32 = 10.0;

/// All that ever changes is in here, and below in `BOTTOM_AREA`, so nothing else is drawn
/// again. From the middle of the screen: half the width, up, and down.
pub const MIDDLE_AREA: (f32, f32, f32) = (340.0, 360.0, 150.0);
/// Half the width, and the height from the bottom of the screen.
pub const BOTTOM_AREA: (f32, f32) = (340.0, 120.0);

/// hyprlock's defaults for a background with blur.
pub const CONTRAST: f32 = 0.8917;
pub const BRIGHTNESS: f32 = 0.8172;
/// The standard deviation, in pixels, of what its blur does with size 6 in 2 passes.
pub const BLUR: f32 = 12.2;

/// The left edge of each dot from the left edge of the box. If there are too many, the last
/// ones stay in view.
#[must_use]
pub fn dots(count: usize) -> Vec<f32> {
    let step = DOT + DOT_GAP;
    let padding = (BOX.1 - DOT) / 2.0;
    let most = ((BOX.0 - 2.0 * padding) / step).round() as usize;
    let shown = count.min(most);
    let width = shown as f32 * step - DOT_GAP;
    (0..shown)
        .map(|index| (BOX.0 - width) / 2.0 + index as f32 * step)
        .collect()
}

/// Splits a message into lines. PAM and programs behind it can say anything, so there is a
/// limit, and only printable characters are left.
#[must_use]
pub fn wrap(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let word: String = word.chars().filter(|&c| is_plain(c)).take(200).collect();
            if word.is_empty() {
                continue;
            }
            let longer = if line.is_empty() {
                word.clone()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || measure(&longer) <= width {
                line = longer;
            } else {
                lines.push(std::mem::replace(&mut line, word));
            }
            if lines.len() == MESSAGE_LINES {
                return lines;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        if lines.len() == MESSAGE_LINES {
            break;
        }
    }
    lines
}

/// Without control characters, and without those that change the reading direction.
#[must_use]
pub fn is_plain(c: char) -> bool {
    !c.is_control()
        && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_are_centred_and_stay_inside() {
        assert!(dots(0).is_empty());
        assert_eq!(dots(1), [154.0]);
        assert_eq!(dots(2), [147.0, 161.0]);
        for count in [20, 21, 1000] {
            let dots = dots(count);
            assert_eq!(dots.len(), 20);
            assert!(dots[0] > 0.0 && dots[19] + DOT < BOX.0);
        }
    }

    #[test]
    fn wraps_messages() {
        let measure = |text: &str| text.chars().count() as f32;
        assert_eq!(
            wrap("The account is locked\n(9 minutes left)", 12.0, measure),
            ["The account", "is locked", "(9 minutes"]
        );
        assert_eq!(wrap("a\n\n \nb", 10.0, measure), ["a", "b"]);
        assert_eq!(wrap("verylongword x", 4.0, measure), ["verylongword", "x"]);
        assert_eq!(wrap("a\u{1b}[31mb\u{202e}c", 90.0, measure), ["a[31mbc"]);
        assert!(wrap("", 10.0, measure).is_empty());
    }
}
