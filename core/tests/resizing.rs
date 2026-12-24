//! Pictures that get smaller and bigger.

use tadock_core::resize::{Side, resize};

const RED: [u8; 3] = [200, 30, 10];
const BLUE: [u8; 3] = [0, 60, 255];

/// Draws a picture from a rule: which colour goes where.
fn draw((w, h): (usize, usize), rule: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| rule(x, y)).collect()
}

fn pixel(picture: &[u8], wide: usize, x: usize, y: usize) -> [u8; 3] {
    picture[(y * wide + x) * 3..][..3].try_into().unwrap()
}

#[test]
fn the_same_size_changes_nothing() {
    let old = draw((37, 21), |x, y| [(x * 7) as u8, (y * 11) as u8, (x * y) as u8]);
    assert_eq!(resize(&old, (37, 21), (37, 21)), old);
}

#[test]
fn a_plain_colour_stays_that_colour() {
    let old = draw((40, 30), |_, _| RED);
    for to in [(1, 1), (7, 5), (39, 29), (40, 30), (41, 31), (133, 97)] {
        assert_eq!(resize(&old, (40, 30), to), draw(to, |_, _| RED), "{to:?}");
    }
}

#[test]
fn nothing_is_swapped_or_turned() {
    // Red on the left, blue on the right, and a white line on top.
    let rule = |x, y| {
        if y < 4 {
            [255; 3]
        } else if x < 20 {
            RED
        } else {
            BLUE
        }
    };
    let old = draw((40, 16), rule);
    for (w, h) in [(20, 8), (13, 40), (80, 32), (100, 9)] {
        let new = resize(&old, (40, 16), (w, h));
        assert_eq!(new.len(), w * h * 3);
        assert_eq!(pixel(&new, w, 0, 0), [255; 3]);
        assert_eq!(pixel(&new, w, w - 1, 0), [255; 3]);
        assert_eq!(pixel(&new, w, 0, h - 1), RED);
        assert_eq!(pixel(&new, w, w - 1, h - 1), BLUE);
    }
}

#[test]
fn thin_lines_never_vanish() {
    // Every tenth column is black, like the thin letters in small text.
    let old = draw((400, 3), |x, _| if x % 10 == 5 { [0; 3] } else { [255; 3] });
    for w in [390, 311, 200, 133, 100] {
        let new = resize(&old, (400, 3), (w, 3));
        for line in 0..40 {
            let near = |x: &usize| (x * 400 / w) / 10 == line;
            let darkest = (0..w).filter(near).map(|x| pixel(&new, w, x, 1)[0]).min().unwrap();
            assert!(darkest < 230, "line {line} is only {darkest} at {w} wide");
        }
    }
}

#[test]
fn every_side_and_corner_can_be_pulled() {
    let size = (300, 200);
    let at = |x, y| Side::at((x, y), size, 8, 24);
    assert_eq!([at(-3, 90), at(5, 90), at(7, 90)], [Side(-1, 0); 3]); // a little outside is fine too
    assert_eq!([at(8, 90), at(150, 100), at(291, 90)], [Side(0, 0); 3]);
    assert_eq!([at(292, 90), at(302, 90)], [Side(1, 0); 2]);
    assert_eq!([at(150, 2), at(150, 199)], [Side(0, -1), Side(0, 1)]);
    // Corners are easier to hit than sides.
    assert_eq!(
        [at(20, 20), at(280, 20), at(20, 180), at(280, 180)],
        [Side(-1, -1), Side(1, -1), Side(-1, 1), Side(1, 1)]
    );
    assert_eq!([at(2, 24), at(2, 23)], [Side(-1, 0), Side(-1, -1)]);

    // Away from the middle makes it bigger, and towards the middle makes it smaller.
    let pull = |x, y, by: (f32, f32)| Side(x, y).pull((300.0, 200.0), by).round();
    assert_eq!([pull(1, 0, (30.0, 99.0)), pull(-1, 0, (-30.0, 99.0))], [330.0; 2]);
    assert_eq!([pull(1, 0, (-30.0, 0.0)), pull(-1, 0, (30.0, 0.0))], [270.0; 2]);
    assert_eq!([pull(0, 1, (99.0, 20.0)), pull(0, -1, (99.0, -20.0))], [330.0; 2]);
    let corners = [(1, 1), (-1, 1), (1, -1), (-1, -1)];
    for (x, y) in corners {
        let out = (30.0 * x as f32, 20.0 * y as f32);
        assert_eq!([pull(x, y, out), pull(x, y, (-out.0, -out.1))], [330.0, 270.0]);
    }
}
