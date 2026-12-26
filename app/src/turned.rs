//! Lays a drawing on its side. Slint can't turn anything while it runs, so the cat and the paw at the side of
//! the screen get their shapes from here.

use std::fmt::Write;

/// Turns the commands of a path. `size` is the grid it's drawn on. With way 1 its top points to the left, for
/// something that looks out from the right side of the screen, and with way 2 to the right.
///
/// Only knows the capital letters that TaDock's drawings use: M, L, H, V, C, A and Z.
pub fn turned(path: &str, way: i32, (w, h): (f32, f32)) -> String {
    let spot = |x: f32, y: f32| if way == 1 { (y, w - x) } else { (h - y, x) };
    let mut out = String::with_capacity(path.len() + 16);
    let (mut x, mut y) = (0.0, 0.0);
    let starts = path.char_indices().filter(|(_, c)| c.is_ascii_uppercase()).map(|(at, _)| at);
    let ends = starts.clone().skip(1).chain([path.len()]);
    for (from, to) in starts.zip(ends) {
        let (letter, numbers) = path[from..to].split_at(1);
        let numbers: Vec<f32> = numbers.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        if letter == "Z" {
            out.push('Z');
            continue;
        }
        let each = match letter {
            "C" => 6,
            "A" => 7,
            "H" | "V" => 1,
            _ => 2,
        };
        for part in numbers.chunks_exact(each) {
            // Along becomes up and down, so these two need both numbers now.
            out.push(if each == 1 { 'L' } else { letter.as_bytes()[0] as char });
            let mut points = part;
            match letter {
                "H" => x = part[0],
                "V" => y = part[0],
                "A" => {
                    // The wide side of an oval is the high one now. The way around it stays the same.
                    let _ = write!(out, "{} {} {} {} {} ", part[1], part[0], part[2], part[3], part[4]);
                    points = &part[5..];
                }
                _ => {}
            }
            if each > 1 {
                (x, y) = (points[points.len() - 2], points[points.len() - 1]);
            }
            let last = [x, y];
            let points = if each == 1 { &last[..] } else { points };
            for (i, point) in points.chunks_exact(2).enumerate() {
                let (x, y) = spot(point[0], point[1]);
                let _ = write!(out, "{}{x:.2} {y:.2}", if i > 0 { " " } else { "" });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawing_on_its_side() {
        let ear = "M10 96V52H13C10 25 7 16 6 8L-1.5 3.25ZM2 6A7 5 20 0 1 8 -1Z";
        // The top points to the left. What was at the bottom is on the right.
        assert_eq!(
            turned(ear, 1, (96.0, 96.0)),
            "M96.00 86.00L52.00 86.00L52.00 83.00C25.00 86.00 16.00 89.00 8.00 90.00L3.25 97.50Z\
             M6.00 94.00A5 7 20 0 1 -1.00 88.00Z"
        );
        // To the right, on a grid that is higher than wide.
        assert_eq!(
            turned("M8 50V24H26A4.6 5.6 -24 1 1 1 2", 2, (34.0, 50.0)),
            "M0.00 8.00L26.00 8.00L26.00 26.00A5.6 4.6 -24 1 1 48.00 1.00"
        );
        // Twice to the left and twice to the right is how it was.
        let square = "M1.00 2.00L9.00 2.00L9.00 7.00Z";
        assert_eq!(turned(&turned(square, 1, (10.0, 10.0)), 2, (10.0, 10.0)), square);
        assert_eq!(turned("", 1, (1.0, 1.0)), "");
    }
}
