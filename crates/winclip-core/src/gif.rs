use crate::config::ConfigStore;
use crate::model::{GifProvider, Settings};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GifResult {
    pub id: String,
    pub title: String,
    pub preview_url: String,
    pub full_url: String,
}

#[derive(Debug, Deserialize)]
struct GiphyResponse {
    data: Vec<GiphyItem>,
}

#[derive(Debug, Deserialize)]
struct GiphyItem {
    id: String,
    #[serde(default)]
    title: String,
    images: GiphyImages,
}

#[derive(Debug, Deserialize)]
struct GiphyImages {
    #[serde(default)]
    fixed_width_small: Option<GiphyMedia>,
    #[serde(default)]
    fixed_width: Option<GiphyMedia>,
    #[serde(default)]
    original: Option<GiphyMedia>,
}

#[derive(Debug, Deserialize)]
struct GiphyMedia {
    url: String,
}

#[derive(Debug, Deserialize)]
struct KlipyResponse {
    data: KlipyDataWrapper,
}

#[derive(Debug, Deserialize)]
struct KlipyDataWrapper {
    data: Vec<KlipyItem>,
}

#[derive(Debug, Deserialize)]
struct KlipyItem {
    id: serde_json::Value,
    #[serde(default)]
    title: Option<String>,
    file: KlipyFiles,
}

#[derive(Debug, Deserialize)]
struct KlipyFiles {
    #[serde(default)]
    hd: Option<KlipyQuality>,
    #[serde(default)]
    md: Option<KlipyQuality>,
    #[serde(default)]
    sm: Option<KlipyQuality>,
}

#[derive(Debug, Deserialize)]
struct KlipyQuality {
    #[serde(default)]
    gif: Option<KlipyMedia>,
}

#[derive(Debug, Deserialize)]
struct KlipyMedia {
    url: String,
}

pub fn resolve_gif_key(settings: &Settings) -> Option<(GifProvider, String)> {
    match settings.gif_provider {
        GifProvider::Klipy => {
            let k = if !settings.klipy_api_key.trim().is_empty() {
                settings.klipy_api_key.trim().to_string()
            } else {
                std::env::var("WINCLIP_KLIPY_API_KEY").unwrap_or_default()
            };
            if !k.is_empty() {
                return Some((GifProvider::Klipy, k));
            }
            let gk = if !settings.giphy_api_key.trim().is_empty() {
                settings.giphy_api_key.trim().to_string()
            } else {
                std::env::var("WINCLIP_GIPHY_API_KEY").unwrap_or_default()
            };
            if !gk.is_empty() {
                return Some((GifProvider::Giphy, gk));
            }
            None
        }
        GifProvider::Giphy => {
            let gk = if !settings.giphy_api_key.trim().is_empty() {
                settings.giphy_api_key.trim().to_string()
            } else {
                std::env::var("WINCLIP_GIPHY_API_KEY").unwrap_or_default()
            };
            if !gk.is_empty() {
                return Some((GifProvider::Giphy, gk));
            }
            let k = if !settings.klipy_api_key.trim().is_empty() {
                settings.klipy_api_key.trim().to_string()
            } else {
                std::env::var("WINCLIP_KLIPY_API_KEY").unwrap_or_default()
            };
            if !k.is_empty() {
                return Some((GifProvider::Klipy, k));
            }
            None
        }
    }
}

pub async fn fetch_gifs(
    provider: GifProvider,
    api_key: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<GifResult>> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let q = query.trim();

    match provider {
        GifProvider::Giphy => {
            let endpoint = if q.is_empty() {
                "https://api.giphy.com/v1/gifs/trending"
            } else {
                "https://api.giphy.com/v1/gifs/search"
            };
            let mut req = client
                .get(endpoint)
                .query(&[
                    ("api_key", api_key),
                    ("limit", &limit.to_string()),
                    ("rating", "pg-13"),
                ]);
            if !q.is_empty() {
                req = req.query(&[("q", q)]);
            }
            let resp: GiphyResponse = req.send().await?.error_for_status()?.json().await?;
            let out = resp
                .data
                .into_iter()
                .filter_map(|item| {
                    let preview = item
                        .images
                        .fixed_width_small
                        .or(item.images.fixed_width)
                        .as_ref()
                        .map(|m| m.url.clone())?;
                    let full = item
                        .images
                        .original
                        .as_ref()
                        .map(|m| m.url.clone())
                        .unwrap_or_else(|| preview.clone());
                    Some(GifResult {
                        id: item.id,
                        title: item.title,
                        preview_url: preview,
                        full_url: full,
                    })
                })
                .collect();
            Ok(out)
        }
        GifProvider::Klipy => {
            let url = if q.is_empty() {
                format!("https://api.klipy.com/api/v1/{api_key}/gifs/trending")
            } else {
                format!("https://api.klipy.com/api/v1/{api_key}/gifs/search")
            };
            let mut req = client.get(&url).query(&[("per_page", &limit.to_string())]);
            if !q.is_empty() {
                req = req.query(&[("q", q)]);
            }
            let resp: KlipyResponse = req.send().await?.error_for_status()?.json().await?;
            let out = resp
                .data
                .data
                .into_iter()
                .filter_map(|item| {
                    let preview = item
                        .file
                        .sm
                        .as_ref()
                        .and_then(|q| q.gif.as_ref())
                        .or_else(|| item.file.md.as_ref().and_then(|q| q.gif.as_ref()))
                        .or_else(|| item.file.hd.as_ref().and_then(|q| q.gif.as_ref()))
                        .map(|m| m.url.clone())?;
                    let full = item
                        .file
                        .hd
                        .as_ref()
                        .and_then(|q| q.gif.as_ref())
                        .or_else(|| item.file.md.as_ref().and_then(|q| q.gif.as_ref()))
                        .map(|m| m.url.clone())
                        .unwrap_or_else(|| preview.clone());
                    Some(GifResult {
                        id: item.id.to_string(),
                        title: item.title.unwrap_or_default(),
                        preview_url: preview,
                        full_url: full,
                    })
                })
                .collect();
            Ok(out)
        }
    }
}

pub async fn download_cached_gif(id: &str, url: &str) -> Result<PathBuf> {
    let cache_dir = ConfigStore::cache_dir()?.join("gifs");
    fs::create_dir_all(&cache_dir)?;
    let safe_id: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let stem = if safe_id.is_empty() {
        blake3::hash(url.as_bytes()).to_hex().to_string()
    } else {
        safe_id
    };

    let is_preview = stem.starts_with("prev_");
    let gif_path = cache_dir.join(format!("{stem}.gif"));
    let png_preview_path = cache_dir.join(format!("{stem}.png"));

    if is_preview && png_preview_path.exists() {
        return Ok(png_preview_path);
    }
    if !is_preview && gif_path.exists() {
        return Ok(gif_path);
    }

    let bytes = if gif_path.exists() {
        fs::read(&gif_path)?
    } else {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()?;
        let downloaded = client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await
            .context("Failed to download GIF bytes")?;
        if downloaded.is_empty() {
            bail!("Downloaded empty GIF");
        }
        let tmp = gif_path.with_extension("gif.tmp");
        fs::write(&tmp, &downloaded)?;
        fs::rename(&tmp, &gif_path)?;
        downloaded.to_vec()
    };

    // For preview tiles inside GNOME Shell St.Widget, rasterize frame 0 into a crisp
    // 164×96 cover-cropped PNG so St.ThemeNode displays it reliably with zero artifacts!
    if is_preview {
        let png_out = png_preview_path.clone();
        let converted = tokio::task::spawn_blocking(move || -> Result<PathBuf> {
            let img = image::load_from_memory(&bytes)
                .context("Failed to decode GIF preview frame")?;
            let thumb = img.resize_to_fill(164, 96, image::imageops::FilterType::Triangle);
            let tmp = png_out.with_extension("png.tmp");
            thumb.save_with_format(&tmp, image::ImageFormat::Png)?;
            fs::rename(&tmp, &png_out)?;
            Ok(png_out)
        })
        .await;
        if let Ok(Ok(p)) = converted {
            return Ok(p);
        }
    }

    Ok(gif_path)
}
