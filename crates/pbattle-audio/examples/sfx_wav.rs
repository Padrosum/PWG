//! Bütün ses efektlerini aralarında sessizlikle tek kanallı WAV'a yazar ve
//! her birinin süresini, tepe ve RMS düzeyini basar.
//! `cargo run --release -p pbattle-audio --example sfx_wav -- efektler.wav`

use std::io::Write;

use pbattle_audio::{Cue, SAMPLE_RATE};

fn main() -> std::io::Result<()> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "efektler.wav".into());
    let gap = vec![0.0f32; (SAMPLE_RATE as f32 * 0.6) as usize];
    let mut all = Vec::new();
    for (cue, s) in Cue::ALL.iter().zip(pbattle_audio::sfx::render_all()) {
        let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
        let rms = (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
        println!(
            "{:<11} {:>5.2} sn  tepe {:>5.1} dB  rms {:>5.1} dB",
            format!("{cue:?}"),
            s.len() as f32 / SAMPLE_RATE as f32,
            20.0 * peak.log10(),
            20.0 * rms.log10()
        );
        all.extend_from_slice(&s);
        all.extend_from_slice(&gap);
    }
    let data_len = (all.len() * 2) as u32;
    let mut f = std::io::BufWriter::new(std::fs::File::create(&path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&SAMPLE_RATE.to_le_bytes())?;
    f.write_all(&(SAMPLE_RATE * 2).to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for v in all {
        f.write_all(&((v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes())?;
    }
    eprintln!("{path} yazıldı");
    Ok(())
}
