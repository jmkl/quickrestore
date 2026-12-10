use arboard::Clipboard;
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

pub fn clipboard_image() -> Option<Vec<u8>> {
    let img = Clipboard::new().ok()?.get_image().ok()?;
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(
            &img.bytes,
            img.width as u32,
            img.height as u32,
            ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(png)
}
