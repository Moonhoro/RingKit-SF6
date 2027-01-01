//! Colour maps only. Read one bounded mip level, not the complete streaming asset.
use anyhow::{ensure, Context, Result};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub fn albedo(name: &str) -> bool {
    name.rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .contains("_albd.tex.")
}
pub struct Texture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}
fn word(bytes: &[u8], i: usize) -> usize {
    u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize
}
pub fn decode(path: &Path) -> Result<Texture> {
    let mut f = File::open(path)?;
    let mut header = [0; 40];
    f.read_exact(&mut header)?;
    ensure!(
        &header[..4] == b"TEX\0" && word(&header, 4) == 143230113 && header[14] == 1,
        "贴图版本不支持"
    );
    let dims = word(&header, 8);
    let (mut w, mut h) = (dims & 65535, dims >> 16);
    let fmt = word(&header, 16);
    let stride = match fmt {
        71 | 72 => 8,
        77 | 78 | 98 | 99 => 16,
        _ => anyhow::bail!("贴图编码不支持"),
    };
    for _ in 0..header[15] / 16 {
        let mut mip = [0; 16];
        f.read_exact(&mut mip)?;
        if w.max(h) <= 512 {
            let pitch = w / 4 * stride;
            let size = pitch * (h / 4);
            ensure!(
                w >= 4
                    && h >= 4
                    && w % 4 == 0
                    && h % 4 == 0
                    && word(&mip, 8) == pitch
                    && word(&mip, 12) == size,
                "贴图尺寸无效"
            );
            let offset = u64::from_le_bytes(mip[0..8].try_into()?);
            ensure!(
                offset >= 40 + header[15] as u64
                    && offset.checked_add(size as u64).context("偏移错误")? <= f.metadata()?.len(),
                "贴图不完整"
            );
            f.seek(SeekFrom::Start(offset))?;
            let mut blocks = vec![0; size];
            f.read_exact(&mut blocks)?;
            let mut rgba = vec![0; w * h * 4];
            for (k, block) in blocks.chunks_exact(stride).enumerate() {
                let start = (k / (w / 4) * 4 * w + k % (w / 4) * 4) * 4;
                let out = &mut rgba[start..];
                match fmt {
                    71 | 72 => bcdec_rs::bc1(block, out, w * 4),
                    77 | 78 => bcdec_rs::bc3(block, out, w * 4),
                    _ => bcdec_rs::bc7(block, out, w * 4),
                }
            }
            return Ok(Texture {
                width: w,
                height: h,
                rgba,
            });
        }
        w /= 2;
        h /= 2;
    }
    anyhow::bail!("缺少预览尺寸")
}

#[test]
fn block_and_truncated_mip() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("cloth_albd.tex.143230113");
    let mut b = vec![0u8; 64];
    b[..4].copy_from_slice(b"TEX\0");
    for (offset, value) in [
        (4, 143230113u32),
        (8, 4 + 4 * 65536),
        (12, 0x10010001),
        (16, 72),
        (40, 56),
        (48, 8),
        (52, 8),
        (56, 0xf800),
    ] {
        b[offset..offset + 4].copy_from_slice(&value.to_le_bytes())
    }
    std::fs::write(&path, &b)?;
    assert_eq!(decode(&path)?.rgba[..3], [255, 0, 0]);
    std::fs::write(&path, &b[..63])?;
    assert!(decode(&path).is_err());
    Ok(())
}
