//! Header-only image dimension reader for PNG and WebP (VP8, VP8L, VP8X).
//!
//! The screenshot gate (`gui_tour_parity`) measures committed images instead of
//! trusting manifest numbers. No decoder, no new crate: only the fixed-offset
//! header fields are read, and every access goes through `bytes.get(..)` so a
//! truncated or hostile file returns `Err` and never panics.

use anyhow::{Result, anyhow, bail};

const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

fn le24(b: &[u8]) -> u32 {
    u32::from(b[0]) | (u32::from(b[1]) << 8) | (u32::from(b[2]) << 16)
}

/// Pixel `(width, height)` of a PNG or WebP image, read from its header only.
pub fn image_dimensions(bytes: &[u8]) -> Result<(u32, u32)> {
    if bytes.get(..8) == Some(PNG_SIG.as_slice()) {
        let w = bytes
            .get(16..20)
            .ok_or_else(|| anyhow!("truncated PNG IHDR"))?;
        let h = bytes
            .get(20..24)
            .ok_or_else(|| anyhow!("truncated PNG IHDR"))?;
        return Ok((
            u32::from_be_bytes([w[0], w[1], w[2], w[3]]),
            u32::from_be_bytes([h[0], h[1], h[2], h[3]]),
        ));
    }
    if bytes.get(..4) == Some(b"RIFF".as_slice()) && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
        let fourcc = bytes
            .get(12..16)
            .ok_or_else(|| anyhow!("truncated WebP chunk header"))?;
        return match fourcc {
            b"VP8X" => {
                let w = bytes
                    .get(24..27)
                    .ok_or_else(|| anyhow!("truncated VP8X canvas"))?;
                let h = bytes
                    .get(27..30)
                    .ok_or_else(|| anyhow!("truncated VP8X canvas"))?;
                Ok((le24(w) + 1, le24(h) + 1))
            }
            b"VP8 " => {
                if bytes.get(23..26) != Some([0x9d, 0x01, 0x2a].as_slice()) {
                    bail!("VP8 start code missing");
                }
                let w = bytes
                    .get(26..28)
                    .ok_or_else(|| anyhow!("truncated VP8 frame"))?;
                let h = bytes
                    .get(28..30)
                    .ok_or_else(|| anyhow!("truncated VP8 frame"))?;
                Ok((
                    u32::from(u16::from_le_bytes([w[0], w[1]]) & 0x3fff),
                    u32::from(u16::from_le_bytes([h[0], h[1]]) & 0x3fff),
                ))
            }
            b"VP8L" => {
                if bytes.get(20) != Some(&0x2f) {
                    bail!("VP8L signature byte missing");
                }
                let p = bytes
                    .get(21..25)
                    .ok_or_else(|| anyhow!("truncated VP8L header"))?;
                let bits = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
                Ok(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
            }
            other => bail!(
                "unsupported WebP chunk {:?}",
                String::from_utf8_lossy(other)
            ),
        };
    }
    bail!("unrecognised image format (expected PNG or WebP)")
}

/// Minimal valid-looking WebP (VP8X header) of the given size, padded with `tag`
/// so two images of equal size still hash differently. Test fixtures only.
#[cfg(test)]
pub(crate) fn fake_webp(width: u32, height: u32, tag: &str) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(b"WEBPVP8X");
    v.extend_from_slice(&10u32.to_le_bytes());
    v.extend_from_slice(&[0, 0, 0, 0]);
    v.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
    v.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
    v.extend_from_slice(tag.as_bytes());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn riff(fourcc: &[u8; 4]) -> Vec<u8> {
        let mut v = b"RIFF\0\0\0\0WEBP".to_vec();
        v.extend_from_slice(fourcc);
        v.extend_from_slice(&[0; 4]);
        v
    }

    #[test]
    fn png_header() {
        let mut v = PNG_SIG.to_vec();
        v.extend_from_slice(&[0, 0, 0, 13]);
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&2880u32.to_be_bytes());
        v.extend_from_slice(&1800u32.to_be_bytes());
        assert_eq!(image_dimensions(&v).unwrap(), (2880, 1800));
    }

    #[test]
    fn webp_vp8x_animated() {
        let mut v = fake_webp(1280, 4000, "x");
        v[20] = 0x02; // animation flag set; canvas fields unchanged
        assert_eq!(image_dimensions(&v).unwrap(), (1280, 4000));
    }

    #[test]
    fn webp_vp8_lossy() {
        let mut v = riff(b"VP8 ");
        v.extend_from_slice(&[0, 0, 0, 0x9d, 0x01, 0x2a]);
        v.extend_from_slice(&1504u16.to_le_bytes());
        v.extend_from_slice(&(500u16 | 0xc000).to_le_bytes()); // scale bits must be masked
        assert_eq!(image_dimensions(&v).unwrap(), (1504, 500));
    }

    #[test]
    fn webp_vp8l_lossless() {
        let mut v = riff(b"VP8L");
        v.push(0x2f);
        let bits: u32 = (751) | (249 << 14);
        v.extend_from_slice(&bits.to_le_bytes());
        assert_eq!(image_dimensions(&v).unwrap(), (752, 250));
    }

    #[test]
    fn truncated_and_unknown_are_errors() {
        let full = fake_webp(1504, 500, "");
        for n in 0..full.len() {
            assert!(image_dimensions(&full[..n]).is_err(), "len {n} must be Err");
        }
        assert!(image_dimensions(&PNG_SIG[..]).is_err());
        assert!(image_dimensions(b"GIF89a....................").is_err());
        assert!(image_dimensions(&[]).is_err());
        let mut bad = riff(b"VP8 ");
        bad.extend_from_slice(&[0; 12]);
        assert!(image_dimensions(&bad).is_err(), "missing VP8 start code");
    }
}
