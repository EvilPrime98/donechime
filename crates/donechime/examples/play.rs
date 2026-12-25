//! `cargo run -p donechime --example play`: hear the three cues with your own config.

use donechime::Event;

fn main() -> std::io::Result<()> {
    for event in [Event::Stop, Event::Notification, Event::StopFailure] {
        println!("{}", event.name());
        donechime::play(event)?;
    }
    Ok(())
}
