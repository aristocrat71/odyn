//! Reading WAV files: Odyn's own, and files with more chunks, as `say` and other programs write.

use odyn_core::audio::wav::{self, Sound};

/// A WAV file of one chunk list: the format chunk, the chunks in `more`, then the samples.
fn file(format: u16, channels: u16, bits: u16, more: &[(&[u8; 4], &[u8])], data: &[u8]) -> Vec<u8> {
    let mut body = b"WAVEfmt ".to_vec();
    body.extend(16u32.to_le_bytes());
    body.extend([format, channels].iter().flat_map(|n| n.to_le_bytes()));
    body.extend(16_000u32.to_le_bytes());
    body.extend(32_000u32.to_le_bytes());
    body.extend([2, bits].iter().flat_map(|n| n.to_le_bytes()));
    for (name, bytes) in more.iter().copied().chain([(b"data", data)]) {
        body.extend(name);
        body.extend((bytes.len() as u32).to_le_bytes());
        body.extend(bytes);
        body.extend(&[0][..bytes.len() % 2]);
    }
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((body.len() as u32).to_le_bytes());
    bytes.extend(body);
    bytes
}

#[test]
fn what_odyn_writes_reads_back_the_same() {
    let samples = vec![0i16, 1, -1, i16::MAX, i16::MIN];
    let sound = wav::decode(&wav::encode(&samples, 16_000)).unwrap();
    assert_eq!(sound.rate, 16_000);
    assert_eq!(sound.samples, samples);
    assert!(
        wav::decode(&wav::encode(&[], 8_000))
            .unwrap()
            .samples
            .is_empty()
    );
}

#[test]
fn chunks_that_are_not_format_or_samples_are_skipped() {
    let more: [(&[u8; 4], &[u8]); 2] = [(b"FLLR", &[7; 5]), (b"LIST", &[9; 4])];
    let sound = wav::decode(&file(1, 1, 16, &more, &[1, 0, 2, 0])).unwrap();
    assert_eq!(sound.samples, [1, 2]);
}

#[test]
fn samples_are_numbers_from_minus_one_to_one() {
    let sound = Sound {
        rate: 16_000,
        samples: vec![0, i16::MAX, -i16::MAX],
    };
    assert_eq!(sound.floats(), [0.0, 1.0, -1.0]);
}

#[test]
fn other_kinds_of_file_are_refused_and_never_panic() {
    let refused = |bytes: &[u8]| wav::decode(bytes).unwrap_err().to_string();
    assert_eq!(refused(b"not a wav file at all"), "not a WAV file");
    assert_eq!(refused(b""), "not a WAV file");
    let stereo = file(1, 2, 16, &[], &[0; 8]);
    assert_eq!(refused(&stereo), "not PCM with one channel of 16 bits");
    let float = file(3, 1, 32, &[], &[0; 8]);
    assert_eq!(refused(&float), "not PCM with one channel of 16 bits");
    let good = file(1, 1, 16, &[], &[0; 8]);
    assert_eq!(refused(&good[..40]), "no samples in the WAV file");
    for cut in 0..good.len() {
        let _ = wav::decode(&good[..cut]);
    }
    // A data chunk that says it is longer than the file gives the samples that are there.
    assert_eq!(wav::decode(&good[..48]).unwrap().samples, [0, 0]);
}

#[test]
fn a_missing_file_is_an_error() {
    let path = std::env::temp_dir().join("odyn-no-such-file.wav");
    assert!(wav::read(&path).is_err());
}
