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
