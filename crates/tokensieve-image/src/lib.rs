//! Local image pipeline. No OCR is included in this version (see docs/ROADMAP.md).
//!
//! Image token costs are provider-specific. `estimate_tokens` implements each provider's
//! *documented* formula and labels it as such; changing pixel size does NOT change token
//! count proportionally, and for some providers it may not change it at all.

use image::{imageops::FilterType, DynamicImage, GenericImageView, ImageFormat};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImageError {
    #[error("could not decode the image: {0}")]
    Decode(String),
    #[error("could not encode the image: {0}")]
    Encode(String),
    #[error("the crop rectangle is outside the image ({0})")]
    BadCrop(String),
    #[error("invalid option: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageKind {
    TextHeavy,
    Graphic,
    Photo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub bytes: usize,
    pub has_alpha: bool,
    pub kind: ImageKind,
    /// Plain-language hint derived from `kind`; a heuristic, not a promise.
    pub suggestion: String,
}

fn format_name(f: ImageFormat) -> String {
    match f {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpeg",
        ImageFormat::WebP => "webp",
        ImageFormat::Gif => "gif",
        ImageFormat::Bmp => "bmp",
        _ => "other",
    }
    .to_string()
}

fn decode(bytes: &[u8]) -> Result<(DynamicImage, ImageFormat), ImageError> {
    let fmt = image::guess_format(bytes).map_err(|e| ImageError::Decode(e.to_string()))?;
    let img = image::load_from_memory_with_format(bytes, fmt).map_err(|e| ImageError::Decode(e.to_string()))?;
    Ok((img, fmt))
}

/// Heuristic image classification from a downsampled copy: few distinct colours + two dominant
/// luminance bands suggests text/UI; many colours suggests a photograph.
pub fn classify(img: &DynamicImage) -> ImageKind {
    // Nearest-neighbour sampling: averaging would blur noisy photos into flat colour.
    let small = img.resize(128, 128, FilterType::Nearest).to_rgb8();
    let mut buckets = std::collections::HashSet::new();
    let mut lum_hist = [0usize; 16];
    let total = (small.width() * small.height()) as usize;
    for p in small.pixels() {
        buckets.insert((p[0] >> 4, p[1] >> 4, p[2] >> 4));
        let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) as usize;
        lum_hist[(l >> 4).min(15)] += 1;
    }
    let mut sorted = lum_hist;
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    let top_two = (sorted[0] + sorted[1]) as f32 / total.max(1) as f32;
    if buckets.len() < 40 && top_two > 0.85 {
        ImageKind::TextHeavy
    } else if buckets.len() < 200 {
        ImageKind::Graphic
    } else {
        ImageKind::Photo
    }
}

pub fn inspect(bytes: &[u8]) -> Result<ImageInfo, ImageError> {
    let (img, fmt) = decode(bytes)?;
    let (width, height) = img.dimensions();
    let kind = classify(&img);
    let suggestion = match kind {
        ImageKind::TextHeavy => "Looks like text or a simple UI. If only the text matters, typing or OCR-ing it is usually cheaper than sending the image; this build has no OCR, so crop to the relevant region instead.",
        ImageKind::Graphic => "Looks like a diagram, chart or graphic. Keep it as an image; crop to the relevant region and avoid heavy compression.",
        ImageKind::Photo => "Looks like a photograph. Keep it as an image; crop to the relevant region and resize only as far as the details you need stay legible.",
    }
    .to_string();
    Ok(ImageInfo { width, height, format: format_name(fmt), bytes: bytes.len(), has_alpha: img.color().has_alpha(), kind, suggestion })
}

// ---------------------------------------------------------------- token estimates

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    OpenAi,
    Claude,
    Gemini,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageTokenEstimate {
    pub provider: Provider,
    pub tokens: u64,
    /// Always "documented_formula": a published formula, not a measurement of a specific model.
    pub accuracy: String,
    pub method: String,
}

fn fit_within(w: f64, h: f64, max_edge: f64) -> (f64, f64) {
    let m = w.max(h);
    if m <= max_edge {
        (w, h)
    } else {
        let s = max_edge / m;
        (w * s, h * s)
    }
}

/// Estimate vision tokens for an image of the given pixel size.
pub fn estimate_tokens(provider: Provider, width: u32, height: u32) -> ImageTokenEstimate {
    let (w, h) = (width as f64, height as f64);
    match provider {
        Provider::OpenAi => {
            // GPT-4o-style "high detail": fit in 2048², scale shortest side to 768, 512px tiles.
            let (mut w2, mut h2) = fit_within(w, h, 2048.0);
            let short = w2.min(h2);
            if short > 768.0 {
                let s = 768.0 / short;
                w2 *= s;
                h2 *= s;
            }
            let tiles = (w2 / 512.0).ceil() * (h2 / 512.0).ceil();
            ImageTokenEstimate {
                provider,
                tokens: (85.0 + 170.0 * tiles) as u64,
                accuracy: "documented_formula".into(),
                method: "OpenAI documented high-detail rule: fit in 2048×2048, shortest side to 768, 85 + 170 tokens per 512px tile. Other OpenAI models use different rules; verify for yours.".into(),
            }
        }
        Provider::Claude => {
            let (w2, h2) = fit_within(w, h, 1568.0);
            ImageTokenEstimate {
                provider,
                tokens: (w2 * h2 / 750.0).round() as u64,
                accuracy: "documented_formula".into(),
                method: "Anthropic documented rule of thumb: tokens ≈ width×height / 750, after the image is downscaled so its long edge is at most 1568px. Newer models may differ.".into(),
            }
        }
        Provider::Gemini => {
            let tokens = if width <= 384 && height <= 384 { 258 } else { ((w / 768.0).ceil() * (h / 768.0).ceil() * 258.0) as u64 };
            ImageTokenEstimate {
                provider,
                tokens,
                accuracy: "documented_formula".into(),
                method: "Gemini documented rule: images ≤384px per side cost 258 tokens; larger images are tiled at 768px with 258 tokens per tile. Newer models may differ.".into(),
            }
        }
    }
}

pub fn provider_long_edge_limit(provider: Provider) -> u32 {
    match provider {
        Provider::OpenAi => 2048,
        Provider::Claude => 1568,
        Provider::Gemini => 3072,
    }
}

// ---------------------------------------------------------------- transforms

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutFormat {
    SameAsInput,
    Png,
    Jpeg,
    /// Lossy WebP (uses `quality`).
    Webp,
    WebpLossless,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TransformOptions {
    pub crop: Option<CropRect>,
    /// Fit within this box, preserving aspect ratio, never upscaling.
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
    /// Alternatively scale by a percentage (1..=100). Applied before max_* limits.
    pub scale_percent: Option<f32>,
    pub format: OutFormat,
    /// 1..=100, used by JPEG and lossy WebP.
    pub quality: u8,
}

impl Default for TransformOptions {
    fn default() -> Self {
        Self { crop: None, max_width: None, max_height: None, scale_percent: None, format: OutFormat::SameAsInput, quality: 85 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformResult {
    #[serde(skip)]
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub original_bytes: usize,
    pub new_bytes: usize,
    pub original_width: u32,
    pub original_height: u32,
    pub warnings: Vec<String>,
}

pub fn transform(input: &[u8], opts: &TransformOptions) -> Result<TransformResult, ImageError> {
    let (mut img, in_fmt) = decode(input)?;
    let (ow, oh) = img.dimensions();
    let mut warnings = Vec::new();
    if !(1..=100).contains(&opts.quality) {
        return Err(ImageError::Invalid("quality must be between 1 and 100".into()));
    }
    if let Some(c) = opts.crop {
        if c.width == 0 || c.height == 0 || c.x.saturating_add(c.width) > ow || c.y.saturating_add(c.height) > oh {
            return Err(ImageError::BadCrop(format!("{}×{} at ({}, {}) in a {}×{} image", c.width, c.height, c.x, c.y, ow, oh)));
        }
        img = img.crop_imm(c.x, c.y, c.width, c.height);
    }
    if let Some(p) = opts.scale_percent {
        if !(1.0..=100.0).contains(&p) {
            return Err(ImageError::Invalid("scale percent must be between 1 and 100".into()));
        }
        if p < 100.0 {
            let (w, h) = img.dimensions();
            let nw = ((w as f32 * p / 100.0).round() as u32).max(1);
            let nh = ((h as f32 * p / 100.0).round() as u32).max(1);
            img = img.resize_exact(nw, nh, FilterType::Lanczos3);
        }
    }
    let (w, h) = img.dimensions();
    let mw = opts.max_width.unwrap_or(w).max(1);
    let mh = opts.max_height.unwrap_or(h).max(1);
    if w > mw || h > mh {
        img = img.resize(mw, mh, FilterType::Lanczos3); // preserves aspect ratio
    }
    let (w, h) = img.dimensions();

    let out_fmt = match opts.format {
        OutFormat::SameAsInput => match in_fmt {
            ImageFormat::Jpeg => OutFormat::Jpeg,
            ImageFormat::WebP => OutFormat::Webp,
            _ => OutFormat::Png,
        },
        f => f,
    };
    let mut buf = Vec::new();
    let name;
    match out_fmt {
        OutFormat::Png => {
            img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Png).map_err(|e| ImageError::Encode(e.to_string()))?;
            name = "png";
        }
        OutFormat::Jpeg => {
            if img.color().has_alpha() {
                warnings.push("JPEG has no transparency; transparent areas were flattened.".into());
            }
            let rgb = DynamicImage::ImageRgb8(img.to_rgb8());
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, opts.quality);
            rgb.write_with_encoder(enc).map_err(|e| ImageError::Encode(e.to_string()))?;
            name = "jpeg";
        }
        OutFormat::Webp | OutFormat::WebpLossless => {
            let rgba = img.to_rgba8();
            let enc = webp::Encoder::from_rgba(rgba.as_raw(), w, h);
            let mem = if out_fmt == OutFormat::WebpLossless { enc.encode_lossless() } else { enc.encode(opts.quality as f32) };
            buf = mem.to_vec();
            name = "webp";
        }
        OutFormat::SameAsInput => unreachable!("resolved above"),
    }
    if opts.quality < 50 && matches!(out_fmt, OutFormat::Jpeg | OutFormat::Webp) {
        warnings.push("Low quality can blur fine detail or small text. Inspect the result before sending.".into());
    }
    Ok(TransformResult { new_bytes: buf.len(), bytes: buf, width: w, height: h, format: name.into(), original_bytes: input.len(), original_width: ow, original_height: oh, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn gradient_png(w: u32, h: u32) -> Vec<u8> {
        let img = RgbImage::from_fn(w, h, |x, y| Rgb([(x * 255 / w) as u8, (y * 255 / h) as u8, ((x + y) % 256) as u8]));
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(img).write_to(&mut Cursor::new(&mut out), ImageFormat::Png).unwrap();
        out
    }

    fn text_like_png() -> Vec<u8> {
        // white page with a few dark "text lines"
        let img = RgbImage::from_fn(200, 100, |x, y| if (y % 20) < 3 && (10..180).contains(&x) { Rgb([0, 0, 0]) } else { Rgb([255, 255, 255]) });
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(img).write_to(&mut Cursor::new(&mut out), ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn inspect_reports_dimensions_format_and_kind() {
        let i = inspect(&gradient_png(300, 200)).unwrap();
        assert_eq!((i.width, i.height, i.format.as_str()), (300, 200, "png"));
        assert_eq!(i.kind, ImageKind::Photo);
        assert_eq!(inspect(&text_like_png()).unwrap().kind, ImageKind::TextHeavy);
    }

    #[test]
    fn noisy_grayscale_is_not_mistaken_for_text() {
        let img = image::GrayImage::from_fn(300, 300, |x, y| image::Luma([((x * 7919 + y * 104729) % 251) as u8]));
        let mut out = Vec::new();
        DynamicImage::ImageLuma8(img).write_to(&mut Cursor::new(&mut out), ImageFormat::Png).unwrap();
        assert_ne!(inspect(&out).unwrap().kind, ImageKind::TextHeavy);
    }

    #[test]
    fn resize_preserves_aspect_ratio_and_never_upscales() {
        let r = transform(&gradient_png(400, 200), &TransformOptions { max_width: Some(100), max_height: Some(100), ..Default::default() }).unwrap();
        assert_eq!((r.width, r.height), (100, 50));
        let r = transform(&gradient_png(40, 20), &TransformOptions { max_width: Some(1000), ..Default::default() }).unwrap();
        assert_eq!((r.width, r.height), (40, 20));
    }

    #[test]
    fn crop_and_scale_percent() {
        let r = transform(&gradient_png(400, 200), &TransformOptions { crop: Some(CropRect { x: 100, y: 50, width: 200, height: 100 }), scale_percent: Some(50.0), ..Default::default() }).unwrap();
        assert_eq!((r.width, r.height), (100, 50));
    }

    #[test]
    fn bad_crop_and_bad_quality_are_errors() {
        let png = gradient_png(100, 100);
        assert!(matches!(transform(&png, &TransformOptions { crop: Some(CropRect { x: 90, y: 0, width: 50, height: 10 }), ..Default::default() }), Err(ImageError::BadCrop(_))));
        assert!(matches!(transform(&png, &TransformOptions { quality: 0, ..Default::default() }), Err(ImageError::Invalid(_))));
        assert!(matches!(inspect(b"not an image"), Err(ImageError::Decode(_))));
    }

    #[test]
    fn converts_between_formats_and_output_decodes() {
        let png = gradient_png(128, 128);
        for (fmt, name) in [(OutFormat::Jpeg, "jpeg"), (OutFormat::Webp, "webp"), (OutFormat::WebpLossless, "webp"), (OutFormat::Png, "png")] {
            let r = transform(&png, &TransformOptions { format: fmt, quality: 70, ..Default::default() }).unwrap();
            assert_eq!(r.format, name);
            let info = inspect(&r.bytes).unwrap();
            assert_eq!((info.width, info.height, info.format.as_str()), (128, 128, name));
        }
    }

    #[test]
    fn lower_jpeg_quality_gives_smaller_file() {
        let png = gradient_png(256, 256);
        let hi = transform(&png, &TransformOptions { format: OutFormat::Jpeg, quality: 95, ..Default::default() }).unwrap();
        let lo = transform(&png, &TransformOptions { format: OutFormat::Jpeg, quality: 30, ..Default::default() }).unwrap();
        assert!(lo.new_bytes < hi.new_bytes);
        assert!(lo.warnings.iter().any(|w| w.contains("Low quality")));
    }

    #[test]
    fn token_estimates_are_not_proportional_to_pixels() {
        // Halving each side (¼ of the pixels) must not be reported as a 50% token cut for OpenAI.
        let a = estimate_tokens(Provider::OpenAi, 2000, 2000).tokens;
        let b = estimate_tokens(Provider::OpenAi, 1000, 1000).tokens;
        assert_eq!(a, 85 + 170 * 4);
        assert_eq!(b, 85 + 170 * 4);
        // Claude formula: tokens ≈ w*h/750 with a 1568px long-edge cap.
        assert_eq!(estimate_tokens(Provider::Claude, 1000, 1000).tokens, 1333);
        assert_eq!(estimate_tokens(Provider::Claude, 4000, 4000).tokens, estimate_tokens(Provider::Claude, 1568, 1568).tokens);
        assert_eq!(estimate_tokens(Provider::Gemini, 300, 300).tokens, 258);
        assert!(estimate_tokens(Provider::Gemini, 1000, 1000).tokens > 258);
        assert!(estimate_tokens(Provider::Claude, 10, 10).method.contains("Anthropic"));
    }
}
