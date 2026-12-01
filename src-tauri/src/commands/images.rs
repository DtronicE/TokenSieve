use super::{blocking, err};
use crate::state::{lock, AppState, ImageSession};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use tauri::State;
use tokensieve_image as img;

#[derive(Serialize)]
pub struct LoadedImage {
    pub id: String,
    pub name: String,
    pub info: img::ImageInfo,
    pub preview: String,
    pub estimates: Vec<img::ImageTokenEstimate>,
}

#[derive(Serialize)]
pub struct TransformedImage {
    pub preview: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub original_bytes: usize,
    pub new_bytes: usize,
    pub warnings: Vec<String>,
    pub estimates_before: Vec<img::ImageTokenEstimate>,
    pub estimates_after: Vec<img::ImageTokenEstimate>,
}

#[derive(Deserialize)]
pub struct Options {
    pub crop: Option<img::CropRect>,
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
    pub scale_percent: Option<f32>,
    pub format: img::OutFormat,
    pub quality: u8,
}

const PROVIDERS: [img::Provider; 3] = [img::Provider::OpenAi, img::Provider::Claude, img::Provider::Gemini];

fn estimates(w: u32, h: u32) -> Vec<img::ImageTokenEstimate> {
    PROVIDERS.iter().map(|p| img::estimate_tokens(*p, w, h)).collect()
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", STANDARD.encode(bytes))
}

fn mime(format: &str) -> &'static str {
    match format {
        "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => "image/png",
    }
}

/// A bounded-size preview so huge photos do not bloat the UI.
fn preview_of(bytes: &[u8], has_alpha: bool) -> Result<String, String> {
    let r = img::transform(bytes, &img::TransformOptions { max_width: Some(1600), max_height: Some(1600), format: if has_alpha { img::OutFormat::Png } else { img::OutFormat::Jpeg }, quality: 85, ..Default::default() }).map_err(err)?;
    Ok(data_url(mime(&r.format), &r.bytes))
}

#[tauri::command]
pub async fn load_image(state: State<'_, AppState>, path: String) -> Result<LoadedImage, String> {
    let max = lock(&state.settings).max_file_mb * 1024 * 1024;
    let (name, bytes, info, preview) = blocking(move || {
        let p = std::path::Path::new(&path);
        let meta = std::fs::metadata(p).map_err(|e| format!("cannot open {path}: {e}"))?;
        if meta.len() > max {
            return Err(format!("{path} is {} bytes, above the {} MB limit set in Settings", meta.len(), max / 1024 / 1024));
        }
        let bytes = std::fs::read(p).map_err(|e| format!("cannot read {path}: {e}"))?;
        let info = img::inspect(&bytes).map_err(err)?;
        let preview = preview_of(&bytes, info.has_alpha)?;
        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "image".into());
        Ok((name, bytes, info, preview))
    })
    .await?;
    let id = state.next_id("img");
    let est = estimates(info.width, info.height);
    let mut map = lock(&state.images);
    if map.len() >= 4 {
        map.clear();
    }
    map.insert(id.clone(), ImageSession { name: name.clone(), original: bytes, last_output: None });
    Ok(LoadedImage { id, name, info, preview, estimates: est })
}

#[tauri::command]
pub async fn transform_image(state: State<'_, AppState>, id: String, options: Options) -> Result<TransformedImage, String> {
    let original = lock(&state.images).get(&id).map(|s| s.original.clone()).ok_or("that image is no longer open; please open it again")?;
    let opts = img::TransformOptions { crop: options.crop, max_width: options.max_width, max_height: options.max_height, scale_percent: options.scale_percent, format: options.format, quality: options.quality };
    let (res, ow, oh) = blocking(move || {
        let res = img::transform(&original, &opts).map_err(err)?;
        Ok((res.clone(), res.original_width, res.original_height))
    })
    .await?;
    let preview = data_url(mime(&res.format), &res.bytes);
    let out = TransformedImage {
        preview,
        width: res.width,
        height: res.height,
        format: res.format.clone(),
        original_bytes: res.original_bytes,
        new_bytes: res.new_bytes,
        warnings: res.warnings.clone(),
        estimates_before: estimates(ow, oh),
        estimates_after: estimates(res.width, res.height),
    };
    if let Some(s) = lock(&state.images).get_mut(&id) {
        s.last_output = Some((res.bytes, res.format));
    }
    Ok(out)
}

#[tauri::command]
pub async fn save_image(state: State<'_, AppState>, id: String, path: String) -> Result<(), String> {
    let (bytes, _fmt) = lock(&state.images).get(&id).and_then(|s| s.last_output.clone()).ok_or("nothing to save yet: press Apply first")?;
    blocking(move || std::fs::write(&path, bytes).map_err(|e| format!("cannot write {path}: {e}"))).await
}
