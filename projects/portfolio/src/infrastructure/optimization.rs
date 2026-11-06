//! Bounded decode, EXIF orientation, proportional resize and adaptive WebP.
use image::{DynamicImage, ImageDecoder};
use std::io::Cursor;
pub const MAIN_EDGE: u32 = 1600;
pub const PREVIEW_EDGE: u32 = 800;
pub struct Optimized {
    pub main: Vec<u8>,
    pub preview: Vec<u8>,
}
fn encode(image: &DynamicImage, qualities: &[f32], target: usize) -> Result<Vec<u8>, String> {
    let rgba = image.to_rgba8();
    let encoder = webp::Encoder::from_rgba(&rgba, rgba.width(), rgba.height());
    let mut result = Vec::new();
    for quality in qualities {
        let data = encoder
            .encode_simple(false, *quality)
            .map_err(|_| "Não foi possível otimizar esta imagem.".to_owned())?
            .to_vec();
        if result.is_empty() || data.len() < result.len() {
            result = data;
        }
        if result.len() <= target {
            break;
        }
    }
    // Small illustrations often compress better without losing any color.
    if rgba.width() as u64 * rgba.height() as u64 <= 262144 {
        let lossless = encoder
            .encode_simple(true, 75.)
            .map_err(|_| "Não foi possível otimizar esta imagem.".to_owned())?;
        if lossless.len() < result.len() {
            result = lossless.to_vec();
        }
    }
    Ok(result)
}
pub fn optimize(bytes: &[u8]) -> Result<Optimized, String> {
    // Limit both native decoder memory and waiting requests across all tenants.
    static SLOTS: std::sync::LazyLock<(std::sync::Mutex<(usize, usize)>, std::sync::Condvar)> =
        std::sync::LazyLock::new(|| (std::sync::Mutex::new((0, 0)), std::sync::Condvar::new()));
    let (lock, available) = &*SLOTS;
    let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
    if state.0 >= 2 {
        if state.1 >= 8 {
            return Err("Há imagens sendo processadas. Tente enviar novamente.".into());
        }
        state.1 += 1;
        while state.0 >= 2 {
            state = available.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        state.1 -= 1;
    }
    state.0 += 1;
    drop(state);
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) {
            let (lock, available) = &*SLOTS;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.0 -= 1;
            available.notify_one();
        }
    }
    let _slot = Slot;
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Imagem inválida.".to_owned())?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP)
    ) {
        return Err("Use PNG, JPEG ou WebP.".into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| "Imagem inválida ou maior que 4096 × 4096 pixels.".to_owned())?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut decoded = DynamicImage::from_decoder(decoder)
        .map_err(|_| "Imagem inválida ou maior que 4096 × 4096 pixels.".to_owned())?;
    decoded.apply_orientation(orientation);
    let main = if decoded.width() > MAIN_EDGE || decoded.height() > MAIN_EDGE {
        decoded.resize(MAIN_EDGE, MAIN_EDGE, image::imageops::FilterType::Lanczos3)
    } else {
        decoded
    };
    let preview = main.thumbnail(PREVIEW_EDGE, PREVIEW_EDGE);
    Ok(Optimized {
        main: encode(&main, &[82., 74., 68.], 320 * 1024)?,
        preview: encode(&preview, &[78., 70., 65.], 96 * 1024)?,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jpeg_orientation_is_applied_before_metadata_is_removed() {
        use image::ImageEncoder;
        let image = image::RgbImage::new(16, 8);
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new(&mut bytes);
        // TIFF little endian, one Orientation tag = 6 (90 degrees clockwise).
        let exif = vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ];
        encoder.set_exif_metadata(exif).unwrap();
        encoder
            .encode_image(&DynamicImage::ImageRgb8(image))
            .unwrap();
        let optimized = optimize(&bytes).unwrap();
        let decoded = image::load_from_memory(&optimized.main).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (8, 16));
    }

    #[test]
    fn large_images_shrink_without_upscaling_or_losing_transparency() {
        let original = image::RgbaImage::from_fn(2400, 1200, |x, y| {
            image::Rgba([
                (x % 256) as u8,
                (y % 256) as u8,
                120,
                if x < 1200 { 0 } else { 128 },
            ])
        });
        let mut input = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(original)
            .write_to(&mut input, image::ImageFormat::Png)
            .unwrap();
        let encoded = optimize(input.get_ref()).unwrap();
        let main = image::load_from_memory(&encoded.main).unwrap();
        let preview = image::load_from_memory(&encoded.preview).unwrap();
        assert_eq!((main.width(), main.height()), (1600, 800));
        assert_eq!((preview.width(), preview.height()), (800, 400));
        let alpha = main.to_rgba8();
        assert_eq!(alpha.get_pixel(0, 0)[3], 0);
        assert_eq!(alpha.get_pixel(1500, 400)[3], 128);
        assert!(encoded.main.len() < input.get_ref().len());
        let tiny = DynamicImage::new_rgb8(13, 7);
        let mut bytes = Cursor::new(Vec::new());
        tiny.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let tiny = optimize(bytes.get_ref()).unwrap();
        assert_eq!(image::load_from_memory(&tiny.main).unwrap().width(), 13);
        assert!(optimize(b"invalid image").is_err());
        eprintln!(
            "PNG {} bytes -> main WebP {} bytes; thumbnail {} bytes",
            input.get_ref().len(),
            encoded.main.len(),
            encoded.preview.len()
        );
    }
}
