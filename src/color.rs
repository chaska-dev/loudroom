//! The color of a person, exactly as they chose it.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    /// Main color of base.png. Must match `BASE_RED` in overlay/people.js.
    pub const BASE: Self = Self([240, 72, 84]);
    /// Color of the pictures of designs. The same as `from_hue(0)`, and as the first one in
    /// overlay/capture.js.
    pub const DRAWING: Self = Self([240, 76, 76]);

    /// Accepts `#ff5533`, `ff5533` and `f53`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let digits: Vec<u8> = text
            .strip_prefix('#')
            .unwrap_or(text)
            .chars()
            .map(|digit| digit.to_digit(16).map(|digit| digit as u8))
            .collect::<Option<_>>()?;
        match digits[..] {
            [r, g, b] => Some(Self([r * 17, g * 17, b * 17])),
            [a, b, c, d, e, f] => Some(Self([a * 16 + b, c * 16 + d, e * 16 + f])),
            _ => None,
        }
    }

    /// The color given to a new person: `hsl(hue 85% 62%)` in CSS.
    pub fn from_hue(hue: u16) -> Self {
        let (saturation, lightness) = (0.85_f32, 0.62_f32);
        let reach = saturation * lightness.min(1.0 - lightness);
        let channel = |offset: f32| {
            let turn = (offset + f32::from(hue % 360) / 30.0) % 12.0;
            let value = lightness - reach * (turn - 3.0).min(9.0 - turn).clamp(-1.0, 1.0);
            (value * 255.0).round() as u8
        };
        Self([channel(0.0), channel(8.0), channel(4.0)])
    }

    /// `None` for grays.
    pub fn hue(self) -> Option<u16> {
        let [red, green, blue] = self.0.map(f32::from);
        let maximum = red.max(green).max(blue);
        let range = maximum - red.min(green).min(blue);
        if range == 0.0 {
            return None;
        }
        let sixth = if maximum == red {
            (green - blue) / range
        } else if maximum == green {
            (blue - red) / range + 2.0
        } else {
            (red - green) / range + 4.0
        };
        Some((sixth * 60.0).rem_euclid(360.0).round() as u16 % 360)
    }

    /// Recolors a picture drawn in `from`, which is a red. That color becomes exactly `self`
    /// and its shades follow, while whites, grays and blacks stay.
    pub fn matrix(self, from: Self) -> [[f32; 3]; 3] {
        let from = from.0.map(f32::from);
        let strength = 1.0 / (from[0] - (from[1] + from[2]) / 2.0);
        let mut matrix = [[0.0; 3]; 3];
        for (row, line) in matrix.iter_mut().enumerate() {
            let change = (f32::from(self.0[row]) - from[row]) * strength;
            *line = [change, -change / 2.0, -change / 2.0];
            line[row] += 1.0;
        }
        matrix
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let [red, green, blue] = self.0;
        write!(formatter, "#{red:02x}{green:02x}{blue:02x}")
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom(format!("{text} is not a color")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_people_write() {
        let orange = Some(Rgb([255, 85, 51]));
        assert_eq!(Rgb::parse("#ff5533"), orange);
        assert_eq!(Rgb::parse(" FF5533 "), orange);
        assert_eq!(Rgb::parse("#f53"), orange);
        assert_eq!(Rgb([1, 2, 255]).to_string(), "#0102ff");
        for wrong in ["", "#", "#ff553", "#gg5533", "red", "#ff553344", "#ñ53"] {
            assert_eq!(Rgb::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn hues_match_css() {
        assert_eq!(Rgb::from_hue(0), Rgb::DRAWING);
        assert_eq!(Rgb::from_hue(120).to_string(), "#4cf04c");
        for hue in (0..360).step_by(10) {
            let found = Rgb::from_hue(hue).hue().unwrap();
            assert!(found.abs_diff(hue) <= 1, "{hue} became {found}");
        }
        assert_eq!(Rgb([90, 90, 90]).hue(), None);
    }

    #[test]
    fn recoloring_is_exact_and_keeps_grays() {
        let target = Rgb([20, 200, 90]);
        let matrix = target.matrix(Rgb::BASE);
        let apply = |color: [f32; 3]| {
            matrix.map(|row| {
                let sum: f32 = row.iter().zip(color).map(|(a, b)| a * b).sum();
                sum.round() as i32
            })
        };
        assert_eq!(apply([240.0, 72.0, 84.0]), [20, 200, 90]);
        assert_eq!(apply([120.0, 36.0, 42.0]), [10, 100, 45]);
        assert_eq!(apply([255.0, 255.0, 255.0]), [255, 255, 255]);
        assert_eq!(apply([0.0, 0.0, 0.0]), [0, 0, 0]);
    }
}
