//! A WAV file with one channel of 16-bit PCM samples.

use std::path::Path;
use std::{fs, io};

/// The bytes before the samples: the RIFF, "fmt " and "data" headers.
pub const HEADER: usize = 44;
const BYTES_PER_SAMPLE: u16 = 2;

/// The bytes of a WAV file with these samples.
pub fn encode(samples: &[i16], rate: u32) -> Vec<u8> {
    let data = samples.len() as u32 * u32::from(BYTES_PER_SAMPLE);
    let mut bytes = Vec::with_capacity(HEADER + data as usize);
    bytes.extend(b"RIFF");
    bytes.extend((HEADER as u32 - 8 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    // Format 1 is PCM. Then the number of channels.
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * u32::from(BYTES_PER_SAMPLE)).to_le_bytes());
    bytes.extend(BYTES_PER_SAMPLE.to_le_bytes());
    bytes.extend((BYTES_PER_SAMPLE * 8).to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    bytes
}

/// Writes the samples as a WAV file, in place of a file that is there. Makes the folder.
pub fn write(path: &Path, samples: &[i16], rate: u32) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, encode(samples, rate))
}

/// One channel of 16-bit samples, as read from a WAV file.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub rate: u32,
    pub samples: Vec<i16>,
}

impl Sound {
    /// The samples from -1 to 1, as the speech models take them.
    pub fn floats(&self) -> Vec<f32> {
        floats(&self.samples)
    }
}

/// 16-bit samples as numbers from -1 to 1.
pub fn floats(samples: &[i16]) -> Vec<f32> {
    let scale = f32::from(i16::MAX);
    samples.iter().map(|s| f32::from(*s) / scale).collect()
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

/// Reads the bytes of a WAV file. It takes only what Odyn writes: PCM, one channel, 16 bits.
pub fn decode(bytes: &[u8]) -> io::Result<Sound> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(invalid("not a WAV file"));
    }
    let mut rate = None;
    let mut rest = &bytes[12..];
    // Other programs put more chunks than "fmt " and "data" into the file. They are skipped.
    while rest.len() >= 8 {
        let size = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
        let body = &rest[8..rest.len().min(8 + size)];
        match &rest[..4] {
            b"fmt " if body.len() >= 16 => {
                let field = |at: usize| u16::from_le_bytes([body[at], body[at + 1]]);
                if (field(0), field(2), field(14)) != (1, 1, 16) {
                    return Err(invalid("not PCM with one channel of 16 bits"));
                }
                rate = Some(u32::from_le_bytes([body[4], body[5], body[6], body[7]]));
            }
            b"data" => {
                let rate = rate.ok_or_else(|| invalid("no format before the samples"))?;
                let (pairs, _) = body.as_chunks::<2>();
                let samples = pairs.iter().map(|pair| i16::from_le_bytes(*pair)).collect();
                return Ok(Sound { rate, samples });
            }
            _ => {}
        }
        // A chunk with an odd size has one more byte after it.
        rest = rest.get(8 + size + size % 2..).unwrap_or_default();
    }
    Err(invalid("no samples in the WAV file"))
}

/// Reads a WAV file.
pub fn read(path: &Path) -> io::Result<Sound> {
    decode(&fs::read(path)?)
}
