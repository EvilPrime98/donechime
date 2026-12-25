use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use crate::Event;

const DEFAULT_COOLDOWN: Duration = Duration::from_millis(2000);
const DEFAULT_VOLUME: u8 = 100;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Choice {
    #[default]
    Bundled,
    Custom(PathBuf),
    Muted,
}

/// `~/.donechime.json`: event name to WAV path (or `false` to mute), `cooldownMs` and `volume`.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub stop: Choice,
    pub notification: Choice,
    pub stop_failure: Choice,
    pub cooldown: Duration,
    /// 0 to 100, linear amplitude.
    pub volume: u8,
}

impl Config {
    /// A missing or broken file gives the defaults.
    pub fn load() -> Self {
        let text = dirs::home_dir()
            .and_then(|home| std::fs::read_to_string(home.join(".donechime.json")).ok())
            .unwrap_or_default();
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Self {
        let file: Value = serde_json::from_str(text).unwrap_or_default();
        let choice = |event: Event| match &file[event.name()] {
            Value::Bool(false) => Choice::Muted,
            Value::String(path) => Choice::Custom(path.into()),
            _ => Choice::Bundled,
        };
        Self {
            stop: choice(Event::Stop),
            notification: choice(Event::Notification),
            stop_failure: choice(Event::StopFailure),
            cooldown: file["cooldownMs"].as_f64().map_or(DEFAULT_COOLDOWN, |ms| {
                Duration::from_millis(ms.max(0.0) as u64)
            }),
            volume: volume(&file["volume"]).unwrap_or(DEFAULT_VOLUME),
        }
    }

    pub fn choice(&self, event: Event) -> &Choice {
        match event {
            Event::Stop => &self.stop,
            Event::Notification => &self.notification,
            Event::StopFailure => &self.stop_failure,
        }
    }
}

fn volume(value: &Value) -> Option<u8> {
    let n = match value {
        Value::String(s) => s.trim().parse().ok()?,
        v => v.as_f64()?,
    };
    n.is_finite().then(|| n.clamp(0.0, 100.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_broken_files_give_the_defaults() {
        for text in ["", "{", "[]", "{}"] {
            let c = Config::parse(text);
            assert_eq!(c.choice(Event::Stop), &Choice::Bundled);
            assert_eq!((c.cooldown, c.volume), (DEFAULT_COOLDOWN, DEFAULT_VOLUME));
        }
    }

    #[test]
    fn reads_paths_mutes_and_cooldown() {
        let c = Config::parse(r#"{"Notification":"C:/a.wav","Stop":false,"cooldownMs":3000}"#);
        assert_eq!(
            c.choice(Event::Notification),
            &Choice::Custom("C:/a.wav".into())
        );
        assert_eq!(c.choice(Event::Stop), &Choice::Muted);
        assert_eq!(c.choice(Event::StopFailure), &Choice::Bundled);
        assert_eq!(c.cooldown, Duration::from_secs(3));
    }

    #[test]
    fn volume_is_clamped_and_rounded() {
        for (text, expected) in [
            ("50", 50),
            (r#""50""#, 50),
            ("50.6", 51),
            ("-5", 0),
            ("150", 100),
            (r#""50%""#, DEFAULT_VOLUME),
            ("null", DEFAULT_VOLUME),
        ] {
            let c = Config::parse(&format!(r#"{{"volume":{text}}}"#));
            assert_eq!(c.volume, expected, "{text}");
        }
    }
}
