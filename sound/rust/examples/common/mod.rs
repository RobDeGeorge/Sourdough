use std::io::Write;

/// Writes 48 kHz stereo sound to a file.
pub fn wav(name: &str, out: &[f32]) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(name)?);
    let n = out.len() as u32 * 2;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + n).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    for v in [16u32, 2 << 16 | 1, 48000, 48000 * 4, 16 << 16 | 4] {
        f.write_all(&v.to_le_bytes())?;
    }
    f.write_all(b"data")?;
    f.write_all(&n.to_le_bytes())?;
    for x in out {
        f.write_all(&((x * 32767.0) as i16).to_le_bytes())?;
    }
    Ok(())
}
