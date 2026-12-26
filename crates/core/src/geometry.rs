//! Places on the screen, in pixels.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    /// `up` counts from the middle of the screen, as hyprlock's positions do.
    #[must_use]
    pub fn centred(screen: (u32, u32), size: (f32, f32), up: f32) -> Self {
        Self {
            x: ((screen.0 as f32 - size.0) / 2.0).round(),
            y: ((screen.1 as f32 - size.1) / 2.0 - up).round(),
            width: size.0,
            height: size.1,
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_is_where_hyprlock_has_it() {
        let rect = Rect::centred((5120, 1440), (320.0, 50.0), -20.0);
        assert_eq!((rect.x, rect.y), (2400.0, 715.0));
        assert_eq!(rect.grown(2.0).width, 324.0);
    }
}
