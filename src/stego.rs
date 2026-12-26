//! LSB steganography core, plus PNG and WAV containers.
//!
//! Data is hidden in the least-significant bit of carrier bytes. A payload is
//! framed as: magic (4 bytes) || length (4 bytes, BE) || data. The magic marker
//! lets `extract` tell a stego carrier from a clean one.

use image::RgbImage;

const MAGIC: &[u8; 4] = b"STGD";

fn bytes_to_bits(data: &[u8]) -> Vec<bool> {
    let mut v = Vec::with_capacity(data.len() * 8);
    for &b in data {
        for i in (0..8).rev() {
            v.push((b >> i) & 1 == 1);
        }
    }
    v
}

fn bits_to_bytes(bits: &[bool]) -> Vec<u8> {
    let mut v = Vec::new();
    for chunk in bits.chunks(8) {
        let mut b = 0u8;
        for &bit in chunk {
            b = (b << 1) | bit as u8;
        }
        if chunk.len() < 8 {
            b <<= 8 - chunk.len();
        }
        v.push(b);
    }
    v
}

fn frame(data: &[u8]) -> Vec<bool> {
    let mut bits = bytes_to_bits(MAGIC);
    bits.extend(bytes_to_bits(&(data.len() as u32).to_be_bytes()));
    bits.extend(bytes_to_bits(data));
    bits
}

/// Embed `data` into the LSB of `cover` (one bit per byte). Returns an error if
/// the carrier can't hold the payload.
pub fn embed_bytes(cover: &mut [u8], data: &[u8]) -> Result<(), String> {
    let bits = frame(data);
    if cover.len() < bits.len() {
        return Err(format!(
            "capacity insufficient: need {} carrier bytes, have {}",
            bits.len(),
            cover.len()
        ));
    }
    for (i, bit) in bits.iter().enumerate() {
        if *bit {
            cover[i] |= 1;
        } else {
            cover[i] &= !1;
        }
    }
    Ok(())
}

/// Recover a payload from the LSB of `cover`, if a valid frame is present.
pub fn extract_bytes(cover: &[u8]) -> Option<Vec<u8>> {
    let bits: Vec<bool> = cover.iter().map(|b| b & 1 == 1).collect();
    let magic = bytes_to_bits(MAGIC);
    let pos = (0..bits.len().saturating_sub(magic.len()))
        .find(|&i| bits[i..i + magic.len()] == magic[..])?;
    let len_start = pos + magic.len();
    if len_start + 32 > bits.len() {
        return None;
    }
    let b = bits_to_bytes(&bits[len_start..len_start + 32]);
    let n = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let data_start = len_start + 32;
    if data_start + n * 8 > bits.len() {
        return None;
    }
    Some(bits_to_bytes(&bits[data_start..data_start + n * 8]))
}

/// How many payload bytes a carrier of `carrier_len` bytes can hide.
pub fn capacity_bytes(carrier_len: usize) -> usize {
    // bits available minus 64 bits of framing (magic + length)
    (carrier_len.saturating_sub(8)) / 8
}

// ---------------------------------------------------------------------------
// PNG container
// ---------------------------------------------------------------------------

pub fn png_load(path: &std::path::Path) -> Result<(u32, u32, Vec<u8>), String> {
    let img = image::open(path)
        .map_err(|e| format!("cannot open image: {e}"))?
        .to_rgb8();
    let (w, h) = img.dimensions();
    Ok((w, h, img.into_raw()))
}

pub fn png_save(path: &std::path::Path, w: u32, h: u32, data: &[u8]) -> Result<(), String> {
    let img = RgbImage::from_raw(w, h, data.to_vec()).ok_or("invalid image dimensions")?;
    img.save(path).map_err(|e| format!("cannot save image: {e}"))
}

pub fn png_load_bytes(data: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let img = image::load_from_memory(data)
        .map_err(|e| format!("cannot decode image: {e}"))?
        .to_rgb8();
    let (w, h) = img.dimensions();
    Ok((w, h, img.into_raw()))
}

pub fn png_save_bytes(w: u32, h: u32, data: &[u8]) -> Result<Vec<u8>, String> {
    let img = RgbImage::from_raw(w, h, data.to_vec()).ok_or("invalid image dimensions")?;
    let mut buf = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut buf),
        image::ImageFormat::Png,
    )
    .map_err(|e| format!("cannot encode image: {e}"))?;
    Ok(buf)
}

// ---------------------------------------------------------------------------
// WAV container (16-bit PCM)
// ---------------------------------------------------------------------------

pub struct Wav {
    pub raw: Vec<u8>,
    pub data_offset: usize,
    pub data_len: usize,
}

impl Wav {
    pub fn load(path: &std::path::Path) -> Result<Wav, String> {
        let raw = std::fs::read(path).map_err(|e| format!("cannot read wav: {e}"))?;
        if raw.len() < 12 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WAVE" {
            return Err("not a RIFF/WAVE file".into());
        }
        let mut off = 12;
        while off + 8 <= raw.len() {
            let id = &raw[off..off + 4];
            let size = u32::from_le_bytes(raw[off + 4..off + 8].try_into().unwrap()) as usize;
            if id == b"data" {
                let start = off + 8;
                let end = (start + size).min(raw.len());
                return Ok(Wav {
                    raw,
                    data_offset: start,
                    data_len: end - start,
                });
            }
            off += 8 + size + (size & 1); // chunks are word-aligned
        }
        Err("no data chunk found".into())
    }

    pub fn samples_mut(&mut self) -> &mut [u8] {
        &mut self.raw[self.data_offset..self.data_offset + self.data_len]
    }

    pub fn samples(&self) -> &[u8] {
        &self.raw[self.data_offset..self.data_offset + self.data_len]
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        std::fs::write(path, &self.raw).map_err(|e| format!("cannot write wav: {e}"))
    }
}
