use std::{error::Error, fs, path::Path};

fn write_floe_icon(path: &Path) -> Result<(), Box<dyn Error>> {
    const SIZE: usize = 32;
    const PIXEL_BYTES: usize = SIZE * SIZE * 4;
    const MASK_STRIDE: usize = ((SIZE + 31) / 32) * 4;
    const MASK_BYTES: usize = MASK_STRIDE * SIZE;
    const IMAGE_BYTES: usize = 40 + PIXEL_BYTES + MASK_BYTES;

    let mut ico = Vec::with_capacity(22 + IMAGE_BYTES);

    // ICONDIR and the single 32-bit image entry.
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&[SIZE as u8, SIZE as u8, 0, 0]);
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&(IMAGE_BYTES as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());

    // BITMAPINFOHEADER. ICO DIB height includes both XOR and AND masks.
    ico.extend_from_slice(&40u32.to_le_bytes());
    ico.extend_from_slice(&(SIZE as i32).to_le_bytes());
    ico.extend_from_slice(&((SIZE * 2) as i32).to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&0u32.to_le_bytes());
    ico.extend_from_slice(&(PIXEL_BYTES as u32).to_le_bytes());
    ico.extend_from_slice(&0i32.to_le_bytes());
    ico.extend_from_slice(&0i32.to_le_bytes());
    ico.extend_from_slice(&0u32.to_le_bytes());
    ico.extend_from_slice(&0u32.to_le_bytes());

    // A transparent, monochrome three-bar mark matching FLOE's compact UI mark.
    for y in (0..SIZE).rev() {
        for x in 0..SIZE {
            let left = (6..11).contains(&x) && (17..27).contains(&y);
            let center = (14..19).contains(&x) && (7..27).contains(&y);
            let right = (22..27).contains(&x) && (12..27).contains(&y);
            let alpha = if left || center || right { 255 } else { 0 };
            ico.extend_from_slice(&[238, 238, 240, alpha]);
        }
    }

    // AND mask: all pixels are handled by the 32-bit alpha channel.
    ico.resize(22 + IMAGE_BYTES, 0);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, ico)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let icon_path = Path::new("icons/icon.ico");
    write_floe_icon(icon_path)?;
    println!("cargo:rerun-if-changed=build.rs");
    tauri_build::build();
    Ok(())
}
