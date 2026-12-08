//! Müziği 16 bit stereo WAV olarak yazar: dinlemek ya da ayrı yayımlamak için.
//! `cargo run --release -p pbattle-audio --example music_wav -- cephe-hatti.wav`

use std::io::Write;

fn main() -> std::io::Result<()> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "cephe-hatti.wav".into());
    let s = pbattle_audio::render();
    let data_len = (s.len() * 2) as u32;
    let sr = pbattle_audio::SAMPLE_RATE;
    let mut f = std::io::BufWriter::new(std::fs::File::create(&path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&sr.to_le_bytes())?;
    f.write_all(&(sr * 4).to_le_bytes())?;
    f.write_all(&4u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for v in s {
        f.write_all(&((v * i16::MAX as f32) as i16).to_le_bytes())?;
    }
    eprintln!("{path}: {:.1} sn", pbattle_audio::loop_secs());
    Ok(())
}
