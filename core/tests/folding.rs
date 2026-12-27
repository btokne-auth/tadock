//! Pictures that take less memory while nobody needs their pixels.

use tadock_core::fold::Folded;

/// Draws a picture from a rule: which colour goes where.
fn draw((w, h): (usize, usize), rule: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| rule(x, y)).collect()
}

/// Folds it, checks that nothing got lost, and says how many bytes are left.
fn fold(picture: &[u8]) -> usize {
    let folded = Folded::new(picture);
    let mut again = vec![7; picture.len()];
    folded.open(&mut again);
    assert!(again == picture, "it isn't the same anymore");
    folded.size()
}

/// The same numbers every time, but nobody could guess the next one.
fn dice(mut seed: u64) -> impl FnMut() -> u8 {
    move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 24) as u8
    }
}

#[test]
fn a_page_gets_much_smaller() {
    // Lines of dark letters on white, with soft edges.
    let page = draw((900, 1200), |x, y| match (y % 24, (x * x + y * 7) % 19) {
        (6..18, 0..6) if (90..810).contains(&x) => [20; 3],
        (6..18, 6) if (90..810).contains(&x) => [140; 3],
        _ => [255; 3],
    });
    let size = fold(&page);
    assert!(size * 6 < page.len(), "{size} of {}", page.len());
    let white = draw((900, 1200), |_, _| [255; 3]);
    assert!(fold(&white) < 20_000);
}

#[test]
fn a_photo_gets_smaller_too() {
    // Soft light, and a little noise like in every photo.
    let mut noise = dice(5);
    let mut photo = draw((400, 300), |x, y| [(x / 2) as u8, (y / 2 + 40) as u8, ((x + y) / 4) as u8]);
    photo.iter_mut().for_each(|part| *part = part.saturating_add(noise() % 6));
    let size = fold(&photo);
    assert!(size * 10 < photo.len() * 8, "{size} of {}", photo.len());
}

#[test]
fn nothing_ever_gets_lost() {
    fold(&[]);
    fold(&[0, 0, 0]);
    fold(&[255, 0, 1]);
    // The same colour as often as it can be counted in one go, and around that.
    for wide in [1, 2, 61, 62, 63, 64, 124, 125, 126, 1000] {
        for colour in [[0; 3], [9, 8, 7]] {
            fold(&draw((wide, 1), |_, _| colour));
            fold(&draw((wide + 1, 1), |x, _| if x < wide { colour } else { [1, 2, 3] }));
        }
    }
    // Every step from one colour to the next.
    for step in 0..=255_u8 {
        for steps in [[step, 0, 0], [0, step, 0], [0, 0, step], [step; 3], [step, step.wrapping_add(7), 200]]
        {
            fold(&draw((40, 2), |x, y| {
                steps.map(|step| step.wrapping_mul((x + y * 40) as u8).wrapping_add(3))
            }));
        }
    }
    // Anything at all, from calm to wild.
    let mut any = dice(77);
    for round in 0..400 {
        let most = [1, 2, 3, 5, 9, 17, 40, 255][round % 8];
        let mut last = [any(), any(), any()];
        let picture: Vec<u8> = (0..1 + round * 5)
            .flat_map(|_| {
                if !any().is_multiple_of(3) {
                    last = last.map(|part| part.wrapping_add(any() % most).wrapping_sub(most / 2));
                }
                last
            })
            .collect();
        fold(&picture);
    }
}

#[test]
fn wild_dots_only_grow_a_little() {
    let mut any = dice(9);
    let dots: Vec<u8> = (0..30_000).map(|_| any()).collect();
    let size = fold(&dots);
    assert!(size > dots.len() && size * 3 <= dots.len() * 4, "{size}");
}
