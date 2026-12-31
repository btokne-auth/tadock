use tadock_core::pinned::{
    Bookmark, Crop, Details, Leaf, Marks, Pen, Stroke, beside_panel, draw, free_spot, is_own, is_pin,
    pens_in_words, read_pens,
};
use tadock_core::resize::Side;

const SNAP: (i32, i32) = (200, 100);

fn crop(x: i32, y: i32, w: i32, h: i32) -> Crop {
    Crop { x, y, w, h }
}

#[test]
fn cropping() {
    let whole = Crop::whole(SNAP);
    let pull = |from: Crop, side, by| from.pulled(side, by, SNAP, 20);
    // One side at a time.
    assert_eq!(pull(whole, Side(-1, 0), (30, 9)), crop(30, 0, 170, 100));
    assert_eq!(pull(whole, Side(1, 0), (-30, 9)), crop(0, 0, 170, 100));
    assert_eq!(pull(whole, Side(0, -1), (9, 30)), crop(0, 30, 200, 70));
    assert_eq!(pull(whole, Side(0, 1), (9, -30)), crop(0, 0, 200, 70));
    // A corner.
    let part = pull(whole, Side(-1, 1), (50, -40));
    assert_eq!(part, crop(50, 0, 150, 60));
    // All of it.
    assert_eq!(pull(part, Side(0, 0), (-20, 10)), crop(30, 10, 150, 60));
    // Not outside of the snap, and never too small.
    assert_eq!(pull(part, Side(0, 0), (-900, 900)), crop(0, 40, 150, 60));
    assert_eq!(pull(part, Side(1, -1), (900, -900)), crop(50, 0, 150, 60));
    assert_eq!(pull(part, Side(-1, -1), (900, 900)), crop(180, 40, 20, 20));
    assert_eq!(pull(part, Side(1, 1), (-900, -900)), crop(50, 0, 20, 20));
    // A snap that is smaller than that.
    let tiny = Crop::whole((9, 12));
    for side in [Side(-1, -1), Side(0, 0), Side(1, 1), Side(-1, 1), Side(1, 0)] {
        for by in [(-50, -50), (3, -2), (50, 50)] {
            assert_eq!(tiny.pulled(side, by, (9, 12), 20), tiny);
        }
    }
    // The pixels of a part.
    let pixels: Vec<u8> = (0..4 * 3).flat_map(|i| [i, i, i]).collect();
    assert_eq!(crop(1, 1, 2, 2).of(&pixels, 4), [5, 5, 5, 6, 6, 6, 9, 9, 9, 10, 10, 10]);
}

struct Sheet(Vec<u8>);

impl Sheet {
    fn new(colour: u8) -> Sheet {
        Sheet(vec![colour; (SNAP.0 * SNAP.1 * 3) as usize])
    }
    fn draw(&mut self, pen: Pen, wide: f32, points: &[(f32, f32)]) {
        let mut stroke = Stroke::new(pen, wide, points[0]);
        points[1..].iter().for_each(|at| _ = stroke.go(*at));
        draw(&mut self.0, SNAP, &stroke);
    }
    fn at(&self, x: i32, y: i32) -> [u8; 3] {
        let i = ((y * SNAP.0 + x) * 3) as usize;
        self.0[i..i + 3].try_into().unwrap()
    }
}

#[test]
fn drawing() {
    const RED: [u8; 3] = [217, 45, 32];
    const PAPER: [u8; 3] = [255; 3];
    let mut sheet = Sheet::new(255);
    sheet.draw(Pen::RED, 4.0, &[(20.0, 50.0), (180.0, 50.0)]);
    assert_eq!((sheet.at(100, 49), sheet.at(100, 50), sheet.at(19, 50)), (RED, RED, RED));
    assert_eq!(
        (sheet.at(100, 46), sheet.at(100, 54), sheet.at(15, 50), sheet.at(185, 50)),
        (PAPER, PAPER, PAPER, PAPER)
    );
    let count = |sheet: &Sheet| sheet.0.chunks_exact(3).filter(|p| *p != PAPER).count();
    assert!((640..720).contains(&count(&sheet)), "{}", count(&sheet));
    // A click is a dot.
    let mut sheet = Sheet::new(255);
    sheet.draw(Pen::BLACK, 6.0, &[(50.0, 50.0)]);
    assert_eq!((sheet.at(50, 50), sheet.at(54, 50)), ([27, 28, 30], PAPER));
    assert!((20..50).contains(&count(&sheet)));
    // A bend is round, and doesn't reach the corner.
    let mut sheet = Sheet::new(255);
    sheet.draw(Pen::RED, 4.0, &[(20.0, 80.0), (100.0, 10.0), (180.0, 80.0)]);
    assert_eq!((sheet.at(20, 80), sheet.at(180, 79), sheet.at(100, 10)), (RED, RED, PAPER));
    assert!((25..30).any(|y| sheet.at(100, y) == RED));
    // Over the sides, and completely outside of the snap.
    let mut sheet = Sheet::new(255);
    sheet.draw(Pen::RED, 4.0, &[(-50.0, 50.0), (400.0, 50.0)]);
    assert_eq!((sheet.at(0, 50), sheet.at(199, 50)), (RED, RED));
    let mut sheet = Sheet::new(255);
    for (x, y) in [(-90.0, -90.0), (900.0, 20.0), (50.0, 5000.0), (199.0, 99.0), (0.0, 0.0), (200.0, 100.0)] {
        sheet.draw(Pen::MARKER, 16.0, &[(x, y), (x + 3.0, y), (x, y + 9.0)]);
    }
    assert_eq!(sheet.at(100, 50), PAPER);
}

#[test]
fn a_marker_never_hides_what_is_under_it() {
    // Black letters on white paper, and white ones on a dark screen.
    for (paper, letter) in [(255u8, 20u8), (30, 235)] {
        let mut sheet = Sheet::new(paper);
        for x in 90..110 {
            for y in 45..55 {
                let i = ((y * SNAP.0 + x) * 3) as usize;
                sheet.0[i..i + 3].fill(letter);
            }
        }
        sheet.draw(Pen::MARKER, 16.0, &[(20.0, 50.0), (180.0, 50.0)]);
        let ([r, g, b], [r2, _, b2]) = (sheet.at(40, 50), sheet.at(100, 50));
        assert!(r > b && g > b, "it's yellow: {r} {g} {b}");
        let light = |r: u8, b: u8| r as i32 + b as i32;
        assert!((light(r, b) - light(r2, b2)).abs() > 180, "{paper}: {r} {b} {r2} {b2}");
        // It isn't stronger where it crosses itself.
        let mut twice = Sheet::new(paper);
        twice.draw(Pen::MARKER, 16.0, &[(20.0, 50.0), (150.0, 50.0), (150.0, 52.0), (20.0, 52.0)]);
        assert_eq!(twice.at(60, 50), [r, g, b]);
    }
}

#[test]
fn a_marker_in_every_colour() {
    // Black letters on white paper can be read through all of them, also through a black one.
    for ink in [[0, 0, 0], [27, 28, 30], [37, 99, 235], [217, 45, 32], [47, 158, 84], [138, 90, 59], [255; 3]]
    {
        let mut sheet = Sheet::new(255);
        for x in 90..110 {
            for y in 45..55 {
                let i = ((y * SNAP.0 + x) * 3) as usize;
                sheet.0[i..i + 3].fill(20);
            }
        }
        sheet.draw(Pen { ink, marker: true }, 16.0, &[(20.0, 50.0), (180.0, 50.0)]);
        let light = |[r, g, b]: [u8; 3]| r as i32 * 30 + g as i32 * 59 + b as i32 * 11;
        let (paper, letter) = (light(sheet.at(40, 50)), light(sheet.at(100, 50)));
        assert!(paper - letter > 12_500, "{ink:?}: {paper} {letter}");
    }
    // The ones to pick from look like on the button, and the four from the start are in there.
    for (first, pen) in Pen::FIRST.into_iter().zip(["red", "black", "white", "marker"]) {
        let others = first.others();
        assert!(others.contains(&first), "{pen}");
        assert!(others.iter().all(|other| other.marker == first.marker));
        for (i, other) in others.iter().enumerate() {
            assert!(!others[..i].contains(other), "{pen}: {other} is there twice");
            let mut sheet = Sheet::new(255);
            sheet.draw(*other, 16.0, &[(20.0, 50.0), (180.0, 50.0)]);
            let far = sheet.at(100, 50).iter().zip(other.ink).map(|(a, b)| a.abs_diff(b)).max();
            assert!(far <= Some(if other.marker { 26 } else { 0 }), "{other}: {:?}", sheet.at(100, 50));
        }
    }
    // A pen leaves exactly its own colour.
    let mut sheet = Sheet::new(255);
    sheet.draw(Pen { ink: [37, 99, 235], marker: false }, 4.0, &[(20.0, 50.0), (180.0, 50.0)]);
    assert_eq!(sheet.at(100, 50), [37, 99, 235]);
}

#[test]
fn saving_the_pens() {
    assert_eq!(pens_in_words(Pen::FIRST), "red black white marker");
    let blue = Pen { ink: [37, 99, 235], marker: false };
    let pink = Pen { ink: [255, 105, 180], marker: true };
    let mine = [blue, Pen::BLACK, blue, pink];
    assert_eq!(pens_in_words(mine), "#2563eb black #2563eb marker#ff69b4");
    assert_eq!(read_pens(&pens_in_words(mine)), mine);
    // What isn't right is the one from the start, and the others stay.
    assert_eq!(read_pens(""), Pen::FIRST);
    assert_eq!(read_pens("#2563eb nonsense #12 marker#ff69b4 red"), [blue, Pen::BLACK, Pen::WHITE, pink]);
    assert_eq!(read_pens("marker black white red"), Pen::FIRST);
}

#[test]
fn how_close_the_pen_goes() {
    let mut stroke = Stroke::new(Pen::RED, 3.0, (5.0, 5.0));
    assert!(!stroke.go((5.4, 5.4)) && stroke.go((6.0, 5.0)) && !stroke.go((6.0, 5.0)));
    assert_eq!(stroke.points.len(), 2);
    for i in 0..50_000 {
        stroke.go((i as f32 * 2.0, 0.0));
    }
    assert_eq!(stroke.points.len(), 20_000);
}

#[test]
fn a_place_at_the_side() {
    let room = (40, 1000);
    let spot = |taken: &[i32], want| free_spot(taken, want, 68, room);
    assert_eq!(spot(&[], 300), 300);
    assert_eq!((spot(&[], -50), spot(&[], 5000)), (40, 932));
    // Next to the one that is there already, on the closer side.
    assert_eq!((spot(&[300], 310), spot(&[300], 290), spot(&[300], 368)), (368, 232, 368));
    // Both of those are taken, too.
    assert_eq!(spot(&[300, 368, 232], 305), 436);
    assert_eq!(spot(&[300, 368, 232], 295), 164);
    // At the top, only below is left.
    assert_eq!(spot(&[40], 45), 108);
    // In a gap that is large enough, but not in one that is too small.
    assert_eq!(spot(&[100, 236], 170), 168);
    assert_eq!(spot(&[100, 235], 170), 303);
    // Full.
    let full: Vec<i32> = (0..20).map(|i| 40 + i * 48).collect();
    assert_eq!(spot(&full, 500), 500);
    assert_eq!(free_spot(&[0], 5, 68, (0, 30)), 0);
}

#[test]
fn a_new_pin_is_not_behind_tadock() {
    let room = [0, 0, 1920, 1140];
    // The card of a reminder in the middle, and one that was moved to the right.
    let (card, moved) = ([715, 65, 1205, 315], [1420, 65, 1910, 315]);
    assert_eq!(beside_panel(card, room, (440, 420), 10), (740, 325));
    assert_eq!(beside_panel(moved, room, (800, 420), 10), (1110, 325));
    // Too tall for below it, so it goes to the right. Or to the left, if there's more room.
    assert_eq!(beside_panel(card, room, (600, 900), 10), (1215, 65));
    assert_eq!(beside_panel(moved, room, (600, 900), 10), (810, 65));
    // The calendar with a picture leaves no room on a small screen. A part of it still shows.
    let calendar = [153, 60, 1213, 661];
    assert_eq!(beside_panel(calendar, [0, 0, 1366, 708], (440, 420), 10), (916, 278));
    // It never starts above the screen or left of it, however large it is. The second screen can be on the left.
    let (x, y) = beside_panel(calendar, [0, 0, 1366, 708], (1400, 900), 10);
    assert_eq!((x, y), (10, 10));
    assert_eq!(beside_panel([-1200, 60, -800, 300], [-1920, 0, 0, 1040], (440, 420), 10), (-1220, 310));
}

#[test]
fn the_same_page_in_another_size() {
    let mut line = Stroke::new(Pen::RED, 4.0, (20.0, 50.0));
    line.go((180.0, 50.0));
    let marks = Marks { size: SNAP, crop: crop(50, 25, 100, 50), strokes: vec![line] };
    let large = marks.clone().on((500, 250));
    assert_eq!((large.size, large.crop), ((500, 250), crop(125, 63, 250, 125)));
    let points = &large.strokes[0].points;
    assert_eq!((large.strokes[0].wide, points[..].to_vec()), (10.0, vec![(50.0, 125.0), (450.0, 125.0)]));
    // Back again, and also after many other sizes.
    let mut now = marks.clone();
    for w in [313, 1999, 57, 640, 201, 1200, 200] {
        now = now.on((w, (w + 1) / 2));
        assert!(now.crop.fits(now.size), "{now:?}");
    }
    assert_eq!((now.size, now.strokes[0].points.len()), (SNAP, 2));
    let far = |a: i32, b: i32| (a - b).abs();
    assert!(far(now.crop.x, 50) <= 2 && far(now.crop.w, 100) <= 3 && far(now.crop.y, 25) <= 2, "{now:?}");
    // All of it stays all of it, and a tiny part doesn't get lost.
    let whole = Marks { size: SNAP, crop: Crop::whole(SNAP), strokes: Vec::new() };
    for size in [(1, 1), (77, 39), (3001, 1500)] {
        assert_eq!(whole.clone().on(size).crop, Crop::whole(size));
        let dot = Marks { crop: crop(199, 99, 1, 1), ..whole.clone() }.on(size);
        assert!(dot.crop.fits(size), "{dot:?}");
    }
}

#[test]
fn saving_a_pin() {
    let mut line = Stroke::new(Pen::MARKER, 16.25, (3.12, -2.0));
    line.go((40.0, 20.06));
    let details = Details {
        snap: false,
        size: SNAP,
        crop: crop(10, 20, 50, 30),
        strokes: vec![
            line,
            Stroke::new(Pen::RED, 3.5, (9.0, 9.0)),
            Stroke::new(Pen { ink: [1, 2, 3], marker: false }, 3.5, (8.0, 8.0)),
            Stroke::new(Pen { ink: [1, 2, 3], marker: true }, 16.0, (7.0, 7.0)),
        ],
        at: (-1200, 300),
        wide: 75,
        whole: "Room 204; whole (2).png".into(),
    };
    let text = details.to_string();
    let back: Details = text.parse().unwrap();
    assert_eq!((back.size, back.crop, back.at, back.wide), (details.size, details.crop, details.at, 75));
    assert_eq!(back.whole, "Room 204; whole (2).png");
    assert!(back.strokes.iter().map(|s| s.pen).eq(details.strokes.iter().map(|s| s.pen)));
    assert_eq!(back.strokes[0].points, [(3.1, -2.0), (40.0, 20.1)]);
    assert_eq!(back.to_string(), text);
    // Nothing was changed.
    let plain = Details { strokes: Vec::new(), crop: Crop::whole(SNAP), whole: String::new(), ..details };
    assert_eq!(plain.to_string().parse(), Ok(plain.clone()));
    // The shelf only looks at the first word: a pin, or a snap that still looks like one there.
    let snap = Details { snap: true, ..plain.clone() }.to_string();
    assert!(is_pin(&text) && is_own(&text) && !is_pin(&snap) && is_own(&snap));
    assert!(!is_pin("") && !is_own("") && !is_own(&Bookmark::default().to_string()));
    assert_eq!(snap.parse(), Ok(Details { snap: true, ..plain }));
    // Damaged.
    for (old, new) in [
        ("pin 200", "pin"),
        ("pin 200", "pin 0"),
        ("pin 200", "pin 99999"),
        ("10 20 50 30", "160 20 50 30"),
        ("10 20 50 30", "10 -1 50 30"),
        ("10 20 50 30", "10 20 0 30"),
        ("10 20 50 30", "2147483647 20 50 30"),
        (" 75\n", " 0\n"),
        (" 75\n", " \n"),
        ("marker", "crayon"),
        ("40.0", "inf"),
        ("40.0", "NaN"),
        ("red 3.5 9.0 9.0", "red 3.5"),
        ("whole ", ""),
    ] {
        assert!(text.contains(old), "{old}");
        assert_eq!(text.replacen(old, new, 1).parse::<Details>(), Err(()), "{old} {new}");
    }
    for end in 0..text.len() - 24 {
        assert_eq!(text[..end].parse::<Details>(), Err(()));
    }
    assert_eq!("".parse::<Details>(), Err(()));
}

#[test]
fn putting_a_file_back() {
    let line = |pen: Pen, wide: f32, points: &[(f32, f32)]| {
        let mut line = Stroke::new(pen, wide, points[0]);
        points[1..].iter().for_each(|to| _ = line.go(*to));
        line
    };
    let page = |size, crop, strokes, wide| Leaf { marks: Marks { size, crop, strokes }, wide };
    let blue = Pen { ink: [37, 99, 235], marker: false };
    // Drawn on the first page and on page 12. Only a part of page 4 shows.
    let mark = Bookmark {
        page: 11,
        at: (-1200, 300),
        wide: 640,
        name: "Page 2 of the plan".into(),
        leaves: [
            (0, page((400, 600), Crop::whole((400, 600)), vec![line(Pen::RED, 3.5, &[(9.0, 9.5)])], None)),
            (3, page((400, 600), crop(20, 30, 100, 50), Vec::new(), Some(700))),
            (
                11,
                page(
                    (1600, 900),
                    crop(0, 0, 800, 900),
                    vec![
                        line(blue, 7.0, &[(1.0, 2.0), (30.5, 40.0), (60.0, -5.0)]),
                        line(Pen::MARKER, 32.0, &[(100.0, 100.0), (200.0, 100.5)]),
                    ],
                    Some(500),
                ),
            ),
        ]
        .into(),
    };
    let text = mark.to_string();
    assert_eq!(text.parse(), Ok(mark.clone()));
    assert!(!is_pin(&text) && !is_own(&text));
    // Only looked at.
    let plain = Bookmark { page: 2, at: (5, 6), wide: 7, ..Bookmark::default() };
    assert_eq!((plain.to_string().as_str(), "pages 2 5 6 7".parse()), ("pages 2 5 6 7", Ok(plain)));
    // Damaged.
    for (old, new) in [
        ("pages 11", "pages -1"),
        ("pages 11", "pages"),
        ("pages 11", "pin 11"),
        ("300 640", "300 0"),
        ("page 3 400 600", "page 3 0 600"),
        ("page 3 400 600", "page 3 99999 600"),
        ("page 3 400", "page -3 400"),
        ("20 30 100 50", "20 30 400 50"),
        ("20 30 100 50 700", "20 30 100 50"),
        ("page 0 400 600 0 0 400 600 0\n", ""), // a line that isn't on any page
        ("red 3.5", "red"),
        ("marker 32.0", "crayon 32.0"),
        ("200.0", "inf"),
    ] {
        assert!(text.contains(old), "{old}");
        assert_eq!(text.replacen(old, new, 1).parse::<Bookmark>(), Err(()), "{old} {new}");
    }
    assert!("".parse::<Bookmark>().is_err() && "pages 1 2 3 4 5".parse::<Bookmark>().is_err());
    // Wherever it's cut off, nothing goes wrong.
    (0..text.len()).for_each(|end| _ = text[..end].parse::<Bookmark>());
}
