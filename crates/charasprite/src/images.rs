use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
};

use charasprite_format::{Picture, Point};
use image::{ImageReader, RgbaImage};

/// 他の人の素材を読むときの上限。
pub mod limits {
    /// 画像の一辺。
    pub const IMAGE_SIZE: u32 = 4096;
    /// `at` とずれ量の絶対値。
    pub const POSITION: i32 = 4096;
    /// 出力の一辺。
    pub const OUTPUT_SIZE: u32 = 8192;
    /// 1つのパッケージのファイル数。
    pub const FILES: usize = 10_000;
    /// RONファイルのバイト数。
    pub const RON_BYTES: u64 = 4 * 1024 * 1024;
    /// キャラクターの木の深さ。
    pub const DEPTH: usize = 32;
    /// 1つのポーズのフレーム数。
    pub const FRAMES: u32 = 1024;
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum ImageError {
    #[error("画像のパス `{0}` がパッケージの外を指しているか、`/` 区切りの相対パスではありません")]
    Outside(String),
    #[error("画像 `{0}` を読めません: {1}")]
    Read(String, String),
}

/// パッケージの中のファイルを、外に出ないことを確かめて開く。
fn locate(package: &Path, path: &str) -> Result<PathBuf, ImageError> {
    let outside = || ImageError::Outside(path.to_owned());
    let relative = Path::new(path);
    let plain = relative
        .components()
        .all(|c| matches!(c, Component::Normal(_)));
    if path.is_empty() || path.contains(['\\', ':']) || !plain {
        return Err(outside());
    }
    let read = |e: std::io::Error| ImageError::Read(path.to_owned(), e.to_string());
    let full = package.join(relative).canonicalize().map_err(read)?;
    // リンクをたどった先も確かめる
    if !full.starts_with(package.canonicalize().map_err(read)?) {
        return Err(outside());
    }
    Ok(full)
}

/// 読んだ画像を覚えておく。
#[derive(Debug, Default)]
pub(crate) struct ImageCache(Mutex<HashMap<PathBuf, Arc<RgbaImage>>>);

impl ImageCache {
    pub fn load(&self, package: &Path, path: &str) -> Result<Arc<RgbaImage>, ImageError> {
        let key = package.join(path);
        if let Some(image) = self.lock().get(&key) {
            return Ok(image.clone());
        }
        let full = locate(package, path)?;
        let read = |e: String| ImageError::Read(path.to_owned(), e);
        let mut reader = ImageReader::open(full)
            .and_then(ImageReader::with_guessed_format)
            .map_err(|e| read(e.to_string()))?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(limits::IMAGE_SIZE);
        limits.max_image_height = Some(limits::IMAGE_SIZE);
        reader.limits(limits);
        let image = Arc::new(reader.decode().map_err(|e| read(e.to_string()))?.to_rgba8());
        self.lock().insert(key, image.clone());
        Ok(image)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, Arc<RgbaImage>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// 画像の中の1コマ。
pub(crate) struct Cell {
    pub image: Arc<RgbaImage>,
    pub normal: Option<Arc<RgbaImage>>,
    /// 画像の中での左上。
    pub origin: (u32, u32),
    pub size: (u32, u32),
    pub at: Point,
}

/// 指定されたフレームのコマを取り出す。`Hidden` なら `None`。
/// コマが画像に収まらないときは、理由を返す。
pub(crate) fn cell(
    cache: &ImageCache,
    package: &Path,
    canvas: (u32, u32),
    picture: &Picture,
    frame: u32,
) -> Result<Option<Cell>, String> {
    let (path, at, normal) = match picture {
        Picture::Hidden => return Ok(None),
        Picture::Image {
            path, at, normal, ..
        }
        | Picture::Sheet {
            path, at, normal, ..
        } => (path, *at, normal),
    };
    let load = |path: &str| cache.load(package, path).map_err(|e| e.to_string());
    let image = load(path)?;
    let normal = normal.as_deref().map(load).transpose()?;
    if let Some(normal) = &normal
        && normal.dimensions() != image.dimensions()
    {
        return Err(format!("`{path}` と法線マップの大きさが違います"));
    }
    let (origin, size) = match picture {
        Picture::Sheet {
            row, frame: size, ..
        } => {
            let size = size.unwrap_or(canvas);
            let end = |n: u32, len: u32| (u64::from(n) + 1) * u64::from(len);
            if size.0 == 0
                || size.1 == 0
                || end(frame, size.0) > u64::from(image.width())
                || end(*row, size.1) > u64::from(image.height())
            {
                return Err(format!(
                    "`{path}` の{row}行目に、{}枚目のコマがありません",
                    frame + 1
                ));
            }
            ((frame * size.0, row * size.1), size)
        }
        _ => ((0, 0), image.dimensions()),
    };
    Ok(Some(Cell {
        image,
        normal,
        origin,
        size,
        at,
    }))
}
