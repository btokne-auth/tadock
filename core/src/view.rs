//! How large the picture of a reminder shows, and where. It's never larger than it is and never stretched, and
//! whatever is around it still fits on the screen.
//!
//! The numbers are the ones of the screens in `app/ui/`: `edit.slint`, `cards.slint` and `notices.slint`.

/// A width and a height.
pub type Size = (f32, f32);

/// How wide the calendar screen is without a picture, and how much wider than the picture it gets with one.
const CALENDAR: f32 = 480.0;
const BESIDE: Size = (28.0, 40.0);
/// The most that fits in the box with the note, and how much higher than the picture the screen gets with it.
const ABOVE: Size = (424.0, 140.0);
const ABOVE_MORE: f32 = 24.0;
/// The whole month is this much higher than seven days.
const MONTH: f32 = 56.0;
/// What is around the picture on the other screens.
const LARGE: Size = (56.0, 146.0);
const CARD: Size = (40.0, 24.0);
const BANNER: Size = (36.0, 82.0);

/// As large as it fits in here, and in its own size at most.
fn inside((w, h): Size, room: Size) -> Size {
    let zoom = (room.0 / w).min(room.1 / h).clamp(0.0, 1.0);
    (w * zoom, h * zoom)
}

/// Where it is on the calendar screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// Next to the calendar, so everything there stays where it was.
    Beside,
    /// Above the note. That's enough for a low and wide one, and the panel stays narrow.
    Above,
}

/// On the calendar screen, which is `high` without it. `room` is how large TaDock can get on this screen.
pub fn on_calendar(picture: Size, high: f32, room: Size) -> (Place, Size) {
    let beside = inside(picture, ((room.0 - CALENDAR - BESIDE.0).min(440.0), high - BESIDE.1));
    let left = room.1 - high - MONTH - ABOVE_MORE;
    let above = inside(picture, (ABOVE.0, left.min(ABOVE.1)));
    if above.1 * 1.1 >= beside.1 { (Place::Above, above) } else { (Place::Beside, beside) }
}

/// With only its name and two buttons around it.
pub fn large(picture: Size, room: Size) -> Size {
    inside(picture, (room.0 - LARGE.0, room.1 - LARGE.1))
}

/// In the card of a reminder that is due, which is `high` without it.
pub fn on_card(picture: Size, high: f32, room: Size) -> Size {
    inside(picture, ((room.0 - CARD.0).min(760.0), room.1 - high - CARD.1))
}

/// In the banner under a panel that is this wide.
pub fn on_banner(picture: Size, wide: f32, room: Size) -> Size {
    inside(picture, (wide - BANNER.0, (room.1 - BANNER.1).min(320.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How large TaDock can get on a few screens: Pau's laptop, a small one, a very small one, a large one, and
    /// one that stands upright.
    const ROOMS: [Size; 5] =
        [(1520.0, 852.0), (1077.0, 506.0), (894.0, 404.0), (2544.0, 1332.0), (704.0, 1172.0)];
    /// The calendar with one line in the note, with five and with ten.
    const HIGHS: [f32; 3] = [408.0, 481.0, 572.0];

    #[test]
    fn it_never_gets_larger_or_stretched() {
        let sizes =
            [(340.0, 292.0), (360.0, 500.0), (424.0, 60.0), (1536.0, 960.0), (3.0, 900.0), (4000.0, 9.0)];
        for picture in sizes {
            for room in ROOMS {
                for high in HIGHS {
                    let (_, calendar) = on_calendar(picture, high, room);
                    let others = [
                        large(picture, room),
                        on_card(picture, 200.0, room),
                        on_banner(picture, 424.0, room),
                    ];
                    for (w, h) in others.into_iter().chain([calendar]) {
                        assert!(w <= picture.0 && h <= picture.1, "{picture:?} in {room:?}");
                        assert!((w * picture.1 - h * picture.0).abs() < 0.5, "{picture:?} is {w} x {h}");
                    }
                }
            }
        }
    }

    #[test]
    fn everything_stays_on_the_screen() {
        for picture in [(340.0, 292.0), (360.0, 500.0), (424.0, 60.0), (900.0, 250.0), (1536.0, 960.0)] {
            for room in ROOMS {
                for high in HIGHS.into_iter().filter(|high| *high <= room.1) {
                    let (place, (w, h)) = on_calendar(picture, high, room);
                    let (wide, tall) = match place {
                        Place::Beside => (CALENDAR + BESIDE.0 + w, high.max(h + BESIDE.1)),
                        // The whole month needs more.
                        Place::Above => (CALENDAR, high + MONTH + h + ABOVE_MORE),
                    };
                    assert!(wide <= room.0 && tall <= room.1, "{picture:?} in {room:?}: {wide} x {tall}");
                }
                let (w, h) = large(picture, room);
                assert!(w + LARGE.0 <= room.0 && h + LARGE.1 <= room.1);
                let (w, h) = on_card(picture, 200.0, room);
                assert!(w + CARD.0 <= room.0 && 200.0 + h + CARD.1 <= room.1);
            }
        }
    }

    #[test]
    fn beside_the_calendar_or_above_the_note() {
        let laptop = ROOMS[0];
        for (picture, place, size) in [
            // A chat with a map in it, and a poster.
            ((340.0, 292.0), Place::Beside, (340.0, 292.0)),
            ((360.0, 500.0), Place::Beside, (317.5, 441.0)),
            // One message, also a long one.
            ((300.0, 82.0), Place::Above, (300.0, 82.0)),
            ((900.0, 250.0), Place::Above, (424.0, 117.8)),
            // The whole screen.
            ((1536.0, 960.0), Place::Beside, (440.0, 275.0)),
        ] {
            let (its, (w, h)) = on_calendar(picture, 481.0, laptop);
            assert_eq!(its, place, "{picture:?}");
            assert!((w - size.0).abs() < 0.1 && (h - size.1).abs() < 0.1, "{picture:?} is {w} x {h}");
        }
        // On a low screen there's no room above the note, and an upright one has none beside the calendar.
        assert_eq!(on_calendar((300.0, 82.0), 481.0, ROOMS[1]).0, Place::Beside);
        assert_eq!(on_calendar((360.0, 500.0), 481.0, ROOMS[4]).0, Place::Beside);
        assert_eq!(on_calendar((340.0, 292.0), 481.0, (560.0, 1172.0)).0, Place::Above);
    }
}
