//! In-app AI wallpaper generator tailored to the active Lucent theme.
//! Supports Google Imagen (reusing `gemini_api_key`), OpenAI-compatible `/v1/images/generations`
//! endpoints (OpenAI `gpt-image-1` / `dall-e-3` or self-hosted servers), and local Stable Diffusion
//! WebUI / Forge (`sdapi/v1/txt2img`). Saved images land in `Pictures\Lucent Wallpapers\`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

pub const GEMINI_MODEL: &str = "imagen-3.0-generate-002";
pub const OPENAI_MODEL: &str = "gpt-image-1";
pub const OPENAI_URL: &str = "https://api.openai.com/v1";
pub const SD_WEBUI_URL: &str = "http://127.0.0.1:7860";

const GEN_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_IMAGE_BYTES: usize = 25 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct GenerateRequest {
    pub provider: String,
    pub url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub prompt: String,
    pub theme_name: String,
    pub screen_size: (u32, u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageReply {
    Bytes(Vec<u8>),
    Url(String),
}

/// Default endpoint base URL for the selected wallpaper AI provider. Pure.
pub fn default_url(provider: &str) -> &'static str {
    match provider {
        "sd-webui" => SD_WEBUI_URL,
        "openai" => OPENAI_URL,
        _ => "",
    }
}

/// Effective base URL (`configured` if non-empty, else provider default). Pure.
pub fn effective_url<'a>(provider: &str, configured: &'a str) -> &'a str {
    let trimmed = configured.trim();
    if trimmed.is_empty() { default_url(provider) } else { trimmed }
}

/// Default model name for the selected provider. Pure.
pub fn default_model(provider: &str) -> &'static str {
    match provider {
        "gemini" => GEMINI_MODEL,
        "openai" | "custom" => OPENAI_MODEL,
        _ => "",
    }
}

/// Allow HTTPS anywhere, or plain HTTP strictly on loopback hosts. Rejects empty/control URLs. Pure.
pub fn is_safe_url(raw: &str) -> bool {
    let url = raw.trim();
    if url.is_empty() || url.len() > 512 || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("https://") {
        return !url[8..].is_empty() && !url[8..].contains('@');
    }
    if let Some(rest) = lower.strip_prefix("http://") {
        if rest.contains('@') {
            return false;
        }
        let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = if let Some(after) = host_port.strip_prefix('[') {
            after.split(']').next().unwrap_or("")
        } else {
            host_port.split(':').next().unwrap_or("")
        };
        return matches!(host, "127.0.0.1" | "localhost" | "::1");
    }
    false
}

/// Build the full target endpoint URL for generation. Pure.
pub fn endpoint_url(provider: &str, configured_url: &str, model: &str) -> Result<String, String> {
    match provider {
        "gemini" => {
            let m = if model.trim().is_empty() { GEMINI_MODEL } else { model.trim() };
            if !m.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
                return Err("Invalid Gemini model name".into());
            }
            Ok(format!("https://generativelanguage.googleapis.com/v1beta/models/{m}:predict"))
        }
        "sd-webui" => {
            let base = effective_url(provider, configured_url).trim_end_matches('/');
            if !is_safe_url(base) {
                return Err("Use http://127.0.0.1 (local) or https:// for the Stable Diffusion URL".into());
            }
            let base = base.strip_suffix("/sdapi/v1/txt2img").unwrap_or(base);
            Ok(format!("{base}/sdapi/v1/txt2img"))
        }
        "openai" | "custom" => {
            let base = effective_url(provider, configured_url).trim_end_matches('/');
            if base.is_empty() {
                return Err("Enter an OpenAI-compatible endpoint URL first".into());
            }
            if !is_safe_url(base) {
                return Err("Use https:// (or http://localhost for a local server)".into());
            }
            if base.ends_with("/images/generations") {
                Ok(base.to_string())
            } else if base.ends_with("/v1") {
                Ok(format!("{base}/images/generations"))
            } else {
                Ok(format!("{base}/v1/images/generations"))
            }
        }
        _ => Err(format!("Unknown wallpaper provider '{provider}'")),
    }
}

/// Closest aspect ratio supported by Imagen 3 (`16:9`, `4:3`, `1:1`, `3:4`, `9:16`). Pure.
pub fn gemini_aspect_ratio((w, h): (u32, u32)) -> &'static str {
    if w == 0 || h == 0 {
        return "16:9";
    }
    let ratio = w as f32 / h as f32;
    if ratio >= 1.55 {
        "16:9"
    } else if ratio >= 1.15 {
        "4:3"
    } else if ratio >= 0.85 {
        "1:1"
    } else if ratio >= 0.65 {
        "3:4"
    } else {
        "9:16"
    }
}

/// Target dimensions (multiples of 64) for local Stable Diffusion WebUI / Forge. Pure.
pub fn sd_size((w, h): (u32, u32)) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (1344, 768);
    }
    let ratio = w as f32 / h as f32;
    if ratio >= 2.0 {
        (1536, 640)
    } else if ratio >= 1.2 {
        (1344, 768)
    } else if ratio >= 0.85 {
        (1024, 1024)
    } else {
        (768, 1344)
    }
}

/// Target image size string for OpenAI-compatible image generation models. Pure.
pub fn openai_size(model: &str, (w, h): (u32, u32)) -> &'static str {
    let is_dalle3 = model.to_ascii_lowercase().contains("dall-e-3");
    if w == 0 || h == 0 {
        return if is_dalle3 { "1792x1024" } else { "1536x1024" };
    }
    let ratio = w as f32 / h as f32;
    if ratio >= 1.15 {
        if is_dalle3 { "1792x1024" } else { "1536x1024" }
    } else if ratio <= 0.85 {
        if is_dalle3 { "1024x1792" } else { "1024x1536" }
    } else {
        "1024x1024"
    }
}

/// Compose a theme-aware desktop wallpaper prompt optimized for glass taskbar contrast. Pure.
pub fn build_prompt(
    theme_name: &str,
    primary_hex: &str,
    secondary_hex: &str,
    accent_hex: &str,
    light: bool,
    style: &str,
    custom: &str,
) -> String {
    let mood = if light {
        "bright, airy, soft daylight tones, subtle warm highlights, clean negative space"
    } else {
        "moody dark depth, rich shadows, luminous subtle rim lighting, high contrast without harsh glare"
    };
    let style_desc = match style {
        "minimal" => "minimalist layered matte shapes, ultra-clean smooth gradients, serene composition",
        "landscape" => "atmospheric serene landscape, distant silhouettes, volumetric mist, painterly realism",
        "aurora" => "flowing silk aurora ribbons glowing softly across a deep gradient backdrop",
        "geometric" => "refined translucent glass planes, smooth optical refraction, architectural symmetry",
        _ => "abstract flowing liquid glass folds, subtle optical caustics, silky layered depth",
    };
    let palette = if secondary_hex.is_empty() || secondary_hex.eq_ignore_ascii_case(primary_hex) {
        format!("primary {primary_hex} and accent {accent_hex}")
    } else {
        format!("primary {primary_hex}, secondary {secondary_hex}, and accent {accent_hex}")
    };
    let extra = custom.trim();
    let tail = if extra.is_empty() {
        String::new()
    } else {
        format!(" Scene detail: {extra}.")
    };
    format!(
        "Desktop wallpaper designed for a translucent glass taskbar inspired by the '{theme_name}' theme. \
         Style: {style_desc}. Color palette strictly harmonized around {palette}. Lighting: {mood}. \
         Clean uncluttered lower edge so taskbar icons stay legible. No text, no logos, no watermarks, no UI elements.{tail}"
    )
}

fn decode_b64_image(raw: &str) -> Result<Vec<u8>, String> {
    let body = raw.split_once(',').map_or(raw, |(_, b)| b).trim();
    let bytes = STANDARD.decode(body).map_err(|e| format!("Invalid base64 image data: {e}"))?;
    if bytes.is_empty() {
        return Err("Provider returned an empty image".into());
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("Generated image exceeds the 25 MB safety limit".into());
    }
    Ok(bytes)
}

/// Extract image bytes from a Google Imagen `:predict` response JSON. Pure.
pub fn parse_gemini_b64(body: &Value) -> Result<Vec<u8>, String> {
    let b64 = body
        .get("predictions")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|p| p.get("bytesBase64Encoded"))
        .and_then(Value::as_str)
        .ok_or_else(|| "Gemini Imagen response did not contain an image".to_string())?;
    decode_b64_image(b64)
}

/// Extract image bytes from a Stable Diffusion WebUI / Forge `/sdapi/v1/txt2img` response JSON. Pure.
pub fn parse_sd_b64(body: &Value) -> Result<Vec<u8>, String> {
    let b64 = body
        .get("images")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(Value::as_str)
        .ok_or_else(|| "Stable Diffusion response did not contain an image".to_string())?;
    decode_b64_image(b64)
}

/// Extract either inline base64 bytes or a download URL from an OpenAI-compatible response. Pure.
pub fn parse_openai_reply(body: &Value) -> Result<ImageReply, String> {
    let item = body
        .get("data")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .ok_or_else(|| "Image API response did not contain any image data".to_string())?;
    if let Some(b64) = item.get("b64_json").and_then(Value::as_str) {
        return Ok(ImageReply::Bytes(decode_b64_image(b64)?));
    }
    if let Some(url) = item.get("url").and_then(Value::as_str) {
        if !is_safe_url(url) {
            return Err("Image API returned an unsafe download URL".into());
        }
        return Ok(ImageReply::Url(url.to_string()));
    }
    Err("Image API response contained neither b64_json nor url".into())
}

fn slug(theme_name: &str) -> String {
    let s: String = theme_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    let trimmed = s.trim_matches('-');
    if trimmed.is_empty() { "theme".into() } else { trimmed.chars().take(24).collect() }
}

/// Decode, validate, and atomically write a generated wallpaper PNG into `dir`.
pub fn save_png(dir: &Path, theme_name: &str, raw: &[u8]) -> Result<PathBuf, String> {
    if raw.len() > MAX_IMAGE_BYTES {
        return Err("Generated image exceeds the 25 MB safety limit".into());
    }
    let img = image::load_from_memory(raw).map_err(|e| format!("Could not decode generated image: {e}"))?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let stem = slug(theme_name);
    let target = (0..100)
        .map(|n| {
            let suffix = if n == 0 { String::new() } else { format!("-{n}") };
            dir.join(format!("lucent-ai-{stem}-{stamp}{suffix}.png"))
        })
        .find(|p| !p.exists())
        .ok_or_else(|| "Could not choose a free wallpaper filename".to_string())?;
    let tmp = dir.join(format!(".generating-{}.tmp", std::process::id()));
    img.to_rgb8()
        .save_with_format(&tmp, image::ImageFormat::Png)
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })?;
    std::fs::rename(&tmp, &target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    Ok(target)
}

fn is_loopback(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("http://").or_else(|| lower.strip_prefix("https://")).unwrap_or("");
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = if let Some(after) = host_port.strip_prefix('[') {
        after.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

fn build_client(url: &str) -> Result<reqwest::Client, String> {
    let mut b = reqwest::Client::builder().timeout(GEN_TIMEOUT);
    if is_loopback(url) {
        b = b.no_proxy();
    }
    b.build().map_err(|e| e.to_string())
}

fn api_error(status: reqwest::StatusCode, text: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        if let Some(msg) = v.pointer("/error/message").and_then(Value::as_str) {
            return format!("HTTP {}: {}", status.as_u16(), msg.chars().take(180).collect::<String>());
        }
        if let Some(msg) = v.get("detail").and_then(Value::as_str) {
            return format!("HTTP {}: {}", status.as_u16(), msg.chars().take(180).collect::<String>());
        }
    }
    format!("Provider returned HTTP {}", status.as_u16())
}

/// Call the configured AI image backend and save the resulting PNG into `out_dir`.
pub async fn generate(req: GenerateRequest, out_dir: &Path) -> Result<PathBuf, String> {
    let provider = req.provider.trim();
    let url = endpoint_url(provider, &req.url, &req.model)?;
    let client = build_client(&url)?;

    let raw_bytes = match provider {
        "gemini" => {
            let key = req.api_key.as_deref().map(str::trim).filter(|k| !k.is_empty())
                .ok_or_else(|| "Add a Gemini API key in Settings > AI Chat > Accounts & Keys first".to_string())?;
            let body = json!({
                "instances": [{ "prompt": req.prompt }],
                "parameters": {
                    "sampleCount": 1,
                    "aspectRatio": gemini_aspect_ratio(req.screen_size),
                }
            });
            let resp = client
                .post(&url)
                .header("x-goog-api-key", key)
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("Could not reach Gemini Imagen: {e}"))?;
            let status = resp.status();
            let text = resp.text().await.map_err(|e| e.to_string())?;
            if !status.is_success() {
                return Err(api_error(status, &text));
            }
            let json: Value = serde_json::from_str(&text).map_err(|e| format!("Invalid Gemini response: {e}"))?;
            parse_gemini_b64(&json)?
        }
        "sd-webui" => {
            let (w, h) = sd_size(req.screen_size);
            let body = json!({
                "prompt": req.prompt,
                "negative_prompt": "text, watermark, logo, signature, blurry, lowres, ui, taskbar, icons, frame, border",
                "width": w,
                "height": h,
                "steps": 24,
                "cfg_scale": 6.5,
            });
            let resp = client
                .post(&url)
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("Could not reach Stable Diffusion WebUI: {e}"))?;
            let status = resp.status();
            let text = resp.text().await.map_err(|e| e.to_string())?;
            if !status.is_success() {
                return Err(api_error(status, &text));
            }
            let json: Value = serde_json::from_str(&text).map_err(|e| format!("Invalid Stable Diffusion response: {e}"))?;
            parse_sd_b64(&json)?
        }
        "openai" | "custom" => {
            let model = if req.model.trim().is_empty() { OPENAI_MODEL } else { req.model.trim() };
            let mut body = json!({
                "model": model,
                "prompt": req.prompt,
                "n": 1,
                "size": openai_size(model, req.screen_size),
            });
            if model.to_ascii_lowercase().contains("dall-e") {
                body["response_format"] = Value::String("b64_json".into());
            }
            let mut call = client.post(&url).json(&body);
            if let Some(key) = req.api_key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
                call = call.bearer_auth(key);
            }
            let resp = call.send().await.map_err(|e| format!("Could not reach image endpoint: {e}"))?;
            let status = resp.status();
            let text = resp.text().await.map_err(|e| e.to_string())?;
            if !status.is_success() {
                return Err(api_error(status, &text));
            }
            let json: Value = serde_json::from_str(&text).map_err(|e| format!("Invalid image API response: {e}"))?;
            match parse_openai_reply(&json)? {
                ImageReply::Bytes(b) => b,
                ImageReply::Url(dl_url) => {
                    let dl_client = build_client(&dl_url)?;
                    let dl = dl_client.get(&dl_url).send().await.map_err(|e| format!("Failed to download image: {e}"))?;
                    if !dl.status().is_success() {
                        return Err(format!("Image download returned HTTP {}", dl.status().as_u16()));
                    }
                    let bytes = dl.bytes().await.map_err(|e| e.to_string())?;
                    if bytes.len() > MAX_IMAGE_BYTES {
                        return Err("Downloaded image exceeds the 25 MB safety limit".into());
                    }
                    bytes.to_vec()
                }
            }
        }
        other => return Err(format!("Unknown wallpaper provider '{other}'")),
    };

    save_png(out_dir, &req.theme_name, &raw_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_safe_urls_and_builds_endpoints() {
        assert!(is_safe_url("https://api.openai.com/v1"));
        assert!(is_safe_url("http://127.0.0.1:7860"));
        assert!(is_safe_url("http://localhost:8080/v1"));
        assert!(is_safe_url("http://[::1]:7860"));
        assert!(!is_safe_url("http://example.com/v1"));
        assert!(!is_safe_url("https://user:pass@example.com/v1"));
        assert!(!is_safe_url("file:///C:/secret.png"));
        assert!(!is_safe_url(""));

        assert_eq!(
            endpoint_url("gemini", "", "").unwrap(),
            "https://generativelanguage.googleapis.com/v1beta/models/imagen-3.0-generate-002:predict"
        );
        assert_eq!(endpoint_url("sd-webui", "", "").unwrap(), "http://127.0.0.1:7860/sdapi/v1/txt2img");
        assert_eq!(endpoint_url("openai", "", "").unwrap(), "https://api.openai.com/v1/images/generations");
        assert_eq!(endpoint_url("custom", "http://127.0.0.1:9000", "").unwrap(), "http://127.0.0.1:9000/v1/images/generations");
        assert!(endpoint_url("custom", "", "").is_err());
        assert!(endpoint_url("custom", "http://remote.example.com", "").is_err());
    }

    #[test]
    fn computes_aspect_and_sizes_for_screens() {
        assert_eq!(gemini_aspect_ratio((3440, 1440)), "16:9");
        assert_eq!(gemini_aspect_ratio((1440, 2560)), "9:16");
        assert_eq!(sd_size((3440, 1440)), (1536, 640));
        assert_eq!(sd_size((1920, 1080)), (1344, 768));
        assert_eq!(openai_size("gpt-image-1", (1920, 1080)), "1536x1024");
        assert_eq!(openai_size("dall-e-3", (1920, 1080)), "1792x1024");
    }

    #[test]
    fn builds_theme_aware_prompt() {
        let p = build_prompt("Liquid Glass", "#0B2B33", "#1F6F78", "#4CC9F0", false, "aurora", "misty ocean");
        assert!(p.contains("Liquid Glass"));
        assert!(p.contains("#0B2B33"));
        assert!(p.contains("#1F6F78"));
        assert!(p.contains("#4CC9F0"));
        assert!(p.contains("aurora"));
        assert!(p.contains("misty ocean"));
        assert!(p.contains("No text"));
    }

    #[test]
    fn parses_provider_responses() {
        let tiny_b64 = STANDARD.encode(b"\x89PNG\r\n\x1a\n");
        let g = json!({ "predictions": [{ "bytesBase64Encoded": tiny_b64 }] });
        assert_eq!(parse_gemini_b64(&g).unwrap(), b"\x89PNG\r\n\x1a\n");

        let sd = json!({ "images": [format!("data:image/png;base64,{tiny_b64}")] });
        assert_eq!(parse_sd_b64(&sd).unwrap(), b"\x89PNG\r\n\x1a\n");

        let oa_b64 = json!({ "data": [{ "b64_json": tiny_b64 }] });
        assert_eq!(parse_openai_reply(&oa_b64).unwrap(), ImageReply::Bytes(b"\x89PNG\r\n\x1a\n".to_vec()));

        let oa_url = json!({ "data": [{ "url": "https://cdn.example.com/wall.png" }] });
        assert_eq!(parse_openai_reply(&oa_url).unwrap(), ImageReply::Url("https://cdn.example.com/wall.png".into()));

        let bad_url = json!({ "data": [{ "url": "http://evil.example.com/wall.png" }] });
        assert!(parse_openai_reply(&bad_url).is_err());
    }
}
