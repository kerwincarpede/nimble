//! The opt-in Wayland keyboard helper, `nimble-keyd`.
//!
//! Wayland does not let an app watch keys it does not own, so tap, hold,
//! single-key leaders and Hyper need a separate root service that grabs the
//! keyboards, matches only the keys Nimble asks for and replays every other key
//! unchanged through a virtual keyboard. The binary in `src/bin/nimble_keyd.rs`
//! includes this module directly so it links nothing but `std`, `libc` and
//! `serde_json`; Nimble includes it for the protocol and the setup commands.
//!
//! The helper never sends keystrokes to Nimble, keeps none of them and writes
//! no files besides its socket. The only keys Nimble can ask it to press are
//! Shift+Insert and Left, to paste a snippet and place the cursor.

pub mod access;
pub mod press;
pub mod protocol;
pub mod router;
pub mod server;
pub mod setup;
pub mod uapi;
