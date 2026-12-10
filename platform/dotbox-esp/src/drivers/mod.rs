//! `dotbox-core` 하드웨어 트레잇의 ESP32 구현체 모음.

pub mod buzzer;
pub mod clock;
pub mod display;
pub mod input;
pub mod link;
pub mod storage;

pub use buzzer::EspBuzzer;
pub use clock::EspClock;
pub use display::EspDisplay;
pub use input::EspInput;
pub use link::EspLink;
pub use storage::EspStorage;