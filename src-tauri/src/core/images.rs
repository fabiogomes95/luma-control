//! Recorte dos fundos e cálculo de preto.
use super::{Error, Result};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgb, RgbImage,
    codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use serde::{Deserialize, Serialize};
use std::{io::Cursor, path::Path};

pub const WIDTH: u32 = 1920;
pub const HEIGHT: u32 = 1080;
const MAX_FILE: u64 = 60 * 1024 * 1024;
const MAX_SIDE: u32 = 16_384;
const PREVIEW: u32 = 1280;
/// Até aqui conta como preto: absorve o ruído do JPEG, que o olho não distingue de apagado.
const BLACK: u8 = 3;

/// Área 16:9 escolhida, em frações da largura e da altura da imagem.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
}

pub struct Opened {
    pub width: u32,
    pub height: u32,
    pub preview: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Measured {
    pub black: u8,
    /// A área escolhida é menor que a tela e será ampliada.
    pub enlarged: bool,
}

pub fn load(path: &Path) -> Result<RgbImage> {
    let size = std::fs::metadata(path).map_err(|_| Error::Invalid("Não foi possível abrir a imagem."))?;
    if !size.is_file() || size.len() > MAX_FILE {
        return Err(Error::Invalid("A imagem passa de 60 MB."));
    }
    decode(&std::fs::read(path).map_err(|_| Error::Invalid("Não foi possível abrir a imagem."))?)
}

fn decode(bytes: &[u8]) -> Result<RgbImage> {
    const KIND: Error = Error::Invalid("Use uma imagem JPEG, PNG ou WebP.");
    const BROKEN: Error = Error::Invalid("A imagem está corrompida ou é grande demais.");
    let format = image::guess_format(bytes).map_err(|_| KIND)?;
    if !matches!(format, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP) {
        return Err(KIND);
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(1024 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| BROKEN)?;
    let orientation = decoder.orientation().map_err(|_| BROKEN)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| BROKEN)?;
    image.apply_orientation(orientation);
    if !image.color().has_alpha() {
        return Ok(image.to_rgb8());
    }
    // Transparência vira preto, que é o fundo mais seguro para OLED.
    let rgba = image.to_rgba8();
    Ok(RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        Rgb([r, g, b].map(|c| u8::try_from(u16::from(c) * u16::from(a) / 255).unwrap_or(c)))
    }))
}

pub fn open(image: &RgbImage) -> Result<Opened> {
    let (width, height) = image.dimensions();
    let scale = (f64::from(PREVIEW) / f64::from(width.max(height))).min(1.);
    let side = |value: u32| ((f64::from(value) * scale).round() as u32).max(1);
    let small = image::imageops::resize(image, side(width), side(height), FilterType::Triangle);
    Ok(Opened { width, height, preview: jpeg(&small, 85)? })
}

/// Posição e tamanho em pixels, sempre dentro da imagem.
fn area(image: &RgbImage, crop: Crop) -> Result<(u32, u32, u32, u32)> {
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    if ![crop.x, crop.y, crop.width].iter().all(|v| v.is_finite()) || crop.width <= 0. {
        return Err(Error::Invalid("Área de recorte inválida."));
    }
    let w = (crop.width * width).min(width).min(height * 16. / 9.);
    let h = w * 9. / 16.;
    if w < 16. {
        return Err(Error::Invalid("A área escolhida é pequena demais."));
    }
    let x = (crop.x * width).clamp(0., width - w);
    let y = (crop.y * height).clamp(0., height - h);
    let (w, h) = (w.round() as u32, h.round() as u32);
    Ok((
        (x.round() as u32).min(image.width().saturating_sub(w)),
        (y.round() as u32).min(image.height().saturating_sub(h)),
        w.min(image.width()),
        h.min(image.height()),
    ))
}

/// O JPEG de 1920 × 1080 que o Luma aceita.
pub fn crop(image: &RgbImage, crop: Crop) -> Result<Vec<u8>> {
    let (x, y, w, h) = area(image, crop)?;
    let view = image::imageops::crop_imm(image, x, y, w, h).to_image();
    let full = if (w, h) == (WIDTH, HEIGHT) {
        view
    } else {
        image::imageops::resize(&view, WIDTH, HEIGHT, FilterType::Lanczos3)
    };
    jpeg(&full, 94)
}

pub fn measure(image: &RgbImage, crop: Crop) -> Result<Measured> {
    let (x, y, w, h) = area(image, crop)?;
    let view = image::imageops::crop_imm(image, x, y, w, h);
    let pixels = (0..h).flat_map(|v| (0..w).map(move |u| (u, v))).map(|(u, v)| {
        *image.get_pixel(view.offsets().0 + u, view.offsets().1 + v)
    });
    Ok(Measured { black: percent(pixels), enlarged: w < WIDTH })
}

pub fn black_of(bytes: &[u8]) -> Result<u8> {
    Ok(percent(decode(bytes)?.pixels().copied()))
}

/// Arredonda para baixo: 100% só quando tudo é preto.
fn percent(pixels: impl Iterator<Item = Rgb<u8>>) -> u8 {
    let (mut black, mut all) = (0u64, 0u64);
    for pixel in pixels {
        all += 1;
        black += u64::from(pixel.0.iter().all(|c| *c <= BLACK));
    }
    u8::try_from(black * 100 / all.max(1)).unwrap_or(100)
}

fn jpeg(image: &RgbImage, quality: u8) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(image)
        .map_err(|_| Error::Invalid("Não foi possível preparar a imagem."))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn half() -> RgbImage {
        RgbImage::from_fn(400, 300, |x, _| if x < 200 { Rgb([0, 2, 1]) } else { Rgb([90, 0, 0]) })
    }

    #[test]
    fn recorta_em_16_por_9_mesmo_com_area_fora_da_imagem() {
        for (x, y, width) in [(0., 0., 1.), (0.9, 0.9, 1.), (-3., 5., 0.5), (0.2, 0.1, 40.)] {
            let bytes = crop(&half(), Crop { x, y, width }).unwrap();
            assert_eq!(decode(&bytes).unwrap().dimensions(), (WIDTH, HEIGHT));
        }
        for width in [0., -1., f64::NAN] {
            assert!(crop(&half(), Crop { x: 0., y: 0., width }).is_err());
        }
    }

    #[test]
    fn mede_o_preto_da_area_escolhida() {
        let measured = |x, width| measure(&half(), Crop { x, y: 0., width }).unwrap();
        assert_eq!(measured(0., 1.), Measured { black: 50, enlarged: true });
        assert_eq!(measured(0., 0.5).black, 100);
        assert_eq!(measured(0.5, 0.5).black, 0);
    }

    #[test]
    fn recusa_o_que_nao_e_imagem() {
        assert!(decode(b"<svg/>").is_err());
        assert!(decode(&[0xff, 0xd8, 0xff, 0xe0, 1, 2]).is_err());
    }
}
