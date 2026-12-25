//! The bundled cues: rising for done, a double beep for attention, falling for failed. Original
//! synthesis, no licensing.

use std::f64::consts::PI;

use crate::Event;

const RATE: u32 = 22050;
const PEAK: f64 = 0.9;

/// Frequency in Hz (0 is a rest) and length in ms.
type Note = (f64, u32);

fn notes(event: Event) -> &'static [Note] {
    match event {
        Event::Stop => &[(659.0, 140), (880.0, 140), (1319.0, 320)],
        Event::Notification => &[
            (988.0, 120),
            (0.0, 60),
            (988.0, 120),
            (0.0, 60),
            (988.0, 200),
        ],
        Event::StopFailure => &[(392.0, 220), (294.0, 220), (196.0, 420)],
    }
}

/// A mono 16-bit PCM WAV with a short fade per note.
pub fn render(event: Event, gain: f64) -> Vec<u8> {
    let mut samples = Vec::new();
    for &(freq, ms) in notes(event) {
        let n = RATE * ms / 1000;
        for i in 0..n {
            let (i, n) = (f64::from(i), f64::from(n));
            let envelope = (i / 200.0).min((n - i) / (n * 0.6)).min(1.0);
            let wave = (2.0 * PI * freq * i / f64::from(RATE)).sin();
            let sample = (wave * envelope * PEAK * gain * 32767.0).round() as i16;
            samples.extend_from_slice(&sample.to_le_bytes());
        }
    }
    let len = samples.len() as u32;
    let mut out = Vec::with_capacity(44 + samples.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes()); // bytes per second
    out.extend_from_slice(&2u16.to_le_bytes()); // bytes per frame
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend(samples);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_have_the_size_of_the_npm_ones_and_scale_with_gain() {
        for (event, size) in [
            (Event::Stop, 26504),
            (Event::Notification, 24740),
            (Event::StopFailure, 37970),
        ] {
            let full = render(event, 1.0);
            assert_eq!(full.len(), size);
            let peak = |wav: &[u8]| {
                wav[44..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes(*b).unsigned_abs())
                    .max()
                    .unwrap()
            };
            assert!((29000..=29491).contains(&peak(&full)));
            assert!((14500..=14746).contains(&peak(&render(event, 0.5))));
        }
    }
}
