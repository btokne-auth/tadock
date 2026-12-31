//! TaDock's logic. There are no screens and no Windows code in here, so the phone app can use it later.

pub mod calendar;
pub mod case;
pub mod clock;
pub mod colour;
pub mod convert;
pub mod files;
pub mod fold;
pub mod keys;
pub mod letters;
pub mod pinned;
pub mod reading;
pub mod repeat;
pub mod resize;
pub mod say;
pub mod snap;
pub mod sound;
pub mod store;
pub mod typed;
pub mod view;
pub mod zone;

pub use clock::{Day, Moment};
pub use keys::Keys;
pub use reading::{Heard, read};
pub use repeat::Repeat;
pub use sound::Sound;
pub use store::{Finished, Reminder, Store};
