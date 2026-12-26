//! Colours the way people pick them: a hue, how strong it is, and how light.

pub type Rgb = [u8; 3];

/// All three go from 0 to 1. The hue goes once around, from red over green and blue back to red.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shade {
    pub hue: f32,
    pub strong: f32,
    pub light: f32,
}

impl Shade {
    /// Grey has no hue, so it keeps the one from before.
    pub fn of(colour: Rgb, before: f32) -> Shade {
        let [r, g, b] = colour.map(|part| part as f32 / 255.0);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let far = most - least;
        let hue = match most {
            _ if far <= 0.0 => before,
            _ if most == r => ((g - b) / far).rem_euclid(6.0) / 6.0,
            _ if most == g => ((b - r) / far + 2.0) / 6.0,
            _ => ((r - g) / far + 4.0) / 6.0,
        };
        Shade { hue, strong: if most > 0.0 { far / most } else { 0.0 }, light: most }
    }

    pub fn rgb(self) -> Rgb {
        let part = |shift: f32| {
            let at = (self.hue * 6.0 + shift).rem_euclid(6.0);
            let much = (at.min(4.0 - at)).clamp(0.0, 1.0);
            ((self.light - self.light * self.strong * much) * 255.0).round() as u8
        };
        [part(5.0), part(3.0), part(1.0)]
    }
}

/// "#2563eb"
pub fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn read_hex(text: &str) -> Option<Rgb> {
    let digits =
        text.strip_prefix('#').filter(|d| d.len() == 6 && d.bytes().all(|c| c.is_ascii_hexdigit()))?;
    let part = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let colour = [r as u8, g as u8, b as u8];
                    let shade = Shade::of(colour, 0.3);
                    assert_eq!(shade.rgb(), colour, "{shade:?}");
                    assert!([shade.hue, shade.strong, shade.light].iter().all(|n| (0.0..=1.0).contains(n)));
                    assert_eq!(read_hex(&hex(colour)), Some(colour));
                }
            }
        }
        let shade = |hue, strong, light| Shade { hue, strong, light }.rgb();
        assert_eq!((shade(0.0, 1.0, 1.0), shade(1.0, 1.0, 1.0)), ([255, 0, 0], [255, 0, 0]));
        assert_eq!((shade(0.5, 1.0, 1.0), shade(0.5, 0.0, 1.0)), ([0, 255, 255], [255; 3]));
        assert_eq!(shade(0.7, 1.0, 0.0), [0; 3]);
        // Black and grey keep the hue that was picked before.
        assert_eq!((Shade::of([0; 3], 0.6).hue, Shade::of([90; 3], 0.6).hue), (0.6, 0.6));
    }

    #[test]
    fn hex_of_a_colour() {
        assert_eq!((hex([37, 99, 235]).as_str(), read_hex("#2563EB")), ("#2563eb", Some([37, 99, 235])));
        for bad in ["", "#", "2563eb", "#2563e", "#2563ebf", "#ééé", "#+12345", "red"] {
            assert_eq!(read_hex(bad), None, "{bad}");
        }
    }
}
