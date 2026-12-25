use std::ops::Range;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Where the 16-bit PCM samples are; anything else is an error.
fn find_pcm16(input: &[u8]) -> Result<Range<usize>, &'static str> {
    if input.get(..4) != Some(b"RIFF") || input.get(8..12) != Some(b"WAVE") {
        return Err("not a RIFF/WAVE file");
    }
    let mut bits = None;
    let mut pos = 12;
    while let (Some(id), Some(size)) = (input.get(pos..pos + 4), u32_at(input, pos + 4)) {
        let (start, size) = (pos + 8, size as usize);
        match id {
            b"fmt " => {
                if u16_at(input, start) != Some(1) {
                    return Err("only PCM is supported");
                }
                bits = u16_at(input, start + 14);
            }
            b"data" => {
                if bits != Some(16) {
                    return Err("only 16-bit samples are supported");
                }
                let len = size.min(input.len() - start);
                return Ok(start..start + len / 2 * 2);
            }
            _ => {}
        }
        pos = start.saturating_add(size).saturating_add(size % 2);
    }
    Err("no data chunk")
}

/// Multiply every sample by `gain`. The result ends with the samples and its sizes match its
/// length even when the input's lie, because the player trusts them.
pub fn scale(input: &[u8], gain: f64) -> Result<Vec<u8>, &'static str> {
    let data = find_pcm16(input)?;
    let mut out = input[..data.end].to_vec();
    for sample in out[data.clone()].as_chunks_mut::<2>().0 {
        let v = f64::from(i16::from_le_bytes(*sample)) * gain;
        // `as` clamps to the i16 range.
        *sample = (v.round() as i16).to_le_bytes();
    }
    let riff = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&riff.to_le_bytes());
    out[data.start - 4..data.start].copy_from_slice(&(data.len() as u32).to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(samples: &[i16], format: u16, bits: u16) -> Vec<u8> {
        let len = samples.len() as u32 * 2;
        let mut b = b"RIFF".to_vec();
        b.extend((36 + len).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        for v in [format, 1] {
            b.extend(v.to_le_bytes());
        }
        for v in [8000u32, 16000] {
            b.extend(v.to_le_bytes());
        }
        for v in [2, bits] {
            b.extend(v.to_le_bytes());
        }
        b.extend(b"data");
        b.extend(len.to_le_bytes());
        b.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
        b
    }

    #[test]
    fn scales_and_clamps_samples_and_keeps_the_header() {
        let input = wav(&[1000, -2000, 0], 1, 16);
        assert_eq!(scale(&input, 1.0).unwrap(), input);
        assert_eq!(scale(&input, 0.5).unwrap(), wav(&[500, -1000, 0], 1, 16));
        assert_eq!(
            scale(&wav(&[30000, -30000], 1, 16), 2.0).unwrap(),
            wav(&[32767, -32768], 1, 16)
        );
    }

    #[test]
    fn rejects_other_formats_and_truncated_files() {
        assert!(scale(&[0; 44], 1.0).is_err());
        assert!(scale(&wav(&[1], 3, 16), 1.0).is_err());
        assert!(scale(&wav(&[1], 1, 24), 1.0).is_err());
        let input = wav(&[1], 1, 16);
        for end in 0..44 {
            assert!(scale(&input[..end], 1.0).is_err(), "{end}");
        }
    }

    #[test]
    fn sizes_beyond_the_file_are_corrected() {
        let expected = wav(&[1000, 2000], 1, 16);
        let mut input = expected.clone();
        input[4..8].fill(0xff);
        input[40..44].fill(0xff);
        assert_eq!(scale(&input, 1.0).unwrap(), expected);
    }
}
