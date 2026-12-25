//! Rust port of the playback half of the `donechime` npm package. It reads the same
//! `~/.donechime.json` and shares the cooldown stamps, so an event reported to both the npm hooks
//! and this crate sounds once.

mod config;
mod output;
mod sounds;
mod wav;

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub use config::{Choice, Config};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Claude finished its turn.
    Stop,
    /// Claude needs the user.
    Notification,
    /// The turn died on an API error.
    StopFailure,
}

impl Event {
    /// The Claude Code hook name, also the key in the config file.
    pub fn name(self) -> &'static str {
        match self {
            Self::Stop => "Stop",
            Self::Notification => "Notification",
            Self::StopFailure => "StopFailure",
        }
    }
}

#[derive(Debug, PartialEq)]
enum Sound {
    Memory(Vec<u8>),
    File(PathBuf),
}

/// Play the sound for `event` and wait for it to end. Does nothing when the event is muted or
/// played within the cooldown.
pub fn play(event: Event) -> io::Result<()> {
    let config = Config::load();
    let Some(sound) = resolve(event, &config)? else {
        return Ok(());
    };
    if throttled(
        event,
        config.cooldown,
        &std::env::temp_dir(),
        SystemTime::now(),
    )? {
        return Ok(());
    }
    output::play(&sound)
}

fn resolve(event: Event, config: &Config) -> io::Result<Option<Sound>> {
    if config.volume == 0 {
        return Ok(None);
    }
    let gain = f64::from(config.volume) / 100.0;
    Ok(match config.choice(event) {
        Choice::Muted => None,
        Choice::Bundled => Some(Sound::Memory(sounds::render(event, gain))),
        Choice::Custom(path) => {
            let bytes = fs::read(path)?;
            let scaled = (config.volume < 100).then(|| wav::scale(&bytes, gain));
            Some(match scaled {
                Some(Ok(scaled)) => Sound::Memory(scaled),
                // Formats that cannot be scaled play at full volume.
                _ => Sound::File(path.clone()),
            })
        }
    })
}

/// True if `event` already played within the cooldown; otherwise records this play. The npm
/// package checks the same file.
fn throttled(event: Event, cooldown: Duration, dir: &Path, now: SystemTime) -> io::Result<bool> {
    let stamp = dir.join(format!("donechime-{}.stamp", event.name()));
    if let Ok(last) = fs::metadata(&stamp).and_then(|m| m.modified())
        && now.duration_since(last).unwrap_or_default() < cooldown
    {
        return Ok(true);
    }
    File::create(&stamp)?.set_modified(now)?;
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("donechime-test-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_cooldown_blocks_repeats_of_the_same_event_only() {
        let dir = temp_dir("cooldown");
        let (now, cooldown) = (SystemTime::now(), Duration::from_secs(2));
        let at =
            |event, ms| throttled(event, cooldown, &dir, now + Duration::from_millis(ms)).unwrap();
        assert!(!at(Event::Stop, 0));
        assert!(at(Event::Stop, 500));
        assert!(!at(Event::Notification, 500));
        assert!(!at(Event::Stop, 5000));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mute_and_zero_volume_are_silent() {
        let muted = Config::parse(r#"{"Stop": false}"#);
        assert_eq!(resolve(Event::Stop, &muted).unwrap(), None);
        assert!(resolve(Event::Notification, &muted).unwrap().is_some());
        let zero = Config::parse(r#"{"volume": 0}"#);
        assert_eq!(resolve(Event::Stop, &zero).unwrap(), None);
    }

    #[test]
    fn custom_sounds_are_scaled_when_possible() {
        let dir = temp_dir("custom");
        let path = dir.join("a.wav");
        let config = |volume| {
            Config::parse(&serde_json::json!({ "Stop": path, "volume": volume }).to_string())
        };
        assert!(resolve(Event::Stop, &config(50)).is_err());

        let bytes = sounds::render(Event::Stop, 1.0);
        fs::write(&path, &bytes).unwrap();
        let file = Some(Sound::File(path.clone()));
        assert_eq!(resolve(Event::Stop, &config(100)).unwrap(), file);
        let scaled = Some(Sound::Memory(wav::scale(&bytes, 0.5).unwrap()));
        assert_eq!(resolve(Event::Stop, &config(50)).unwrap(), scaled);

        fs::write(&path, b"not a wav").unwrap();
        assert_eq!(resolve(Event::Stop, &config(50)).unwrap(), file);
        fs::remove_dir_all(dir).unwrap();
    }
}
