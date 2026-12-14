use crate::database::{Error, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{ImageFormat, ImageReader, Limits};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
};

pub(crate) struct FruitArt {
    pub name: &'static str,
    pub reference: &'static str,
    pub original: &'static [u8],
}

pub(crate) static FRUIT_ART: &[FruitArt] = include!(concat!(env!("OUT_DIR"), "/fruit_art.rs"));

pub(crate) struct CatalogArt {
    pub id: i64,
    pub reference: &'static str,
    pub legacy_reference: Option<&'static str>,
    pub thumbnail: &'static [u8],
}
// Share one copy of the embedded thumbnails across lookup and migration code.
pub(crate) static CATALOG_ART: &[CatalogArt] =
    include!(concat!(env!("OUT_DIR"), "/catalog_art.rs"));

pub const MAX_IMAGE: usize = 20 * 1024 * 1024;
fn invalid() -> Error {
    Error::Business(
        "invalid_image",
        "图片无效：请选择不超过 20 MB 的 PNG、JPEG、GIF、BMP 或 WebP 图片".into(),
    )
}

pub fn valid_reference(value: &str) -> bool {
    let Some(name) = value.strip_prefix("images/") else {
        return false;
    };
    let Some((hash, ext)) = name.split_once('.') else {
        return false;
    };
    hash.len() == 64
        && hash.bytes().all(|c| c.is_ascii_hexdigit())
        && matches!(ext, "png" | "jpg" | "gif" | "bmp" | "webp")
}

pub fn store(root: &Path, value: Option<&str>) -> Result<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    if valid_reference(value) {
        return Ok(Some(value.to_owned()));
    }
    if !value.starts_with("data:image/") || value.len() > MAX_IMAGE * 4 / 3 + 128 {
        return Err(invalid());
    }
    let (header, payload) = value.split_once(',').ok_or_else(invalid)?;
    if !header.ends_with(";base64") {
        return Err(invalid());
    }
    let bytes = STANDARD.decode(payload).map_err(|_| invalid())?;
    Ok(Some(store_bytes(root, &bytes)?))
}

pub fn store_bytes(root: &Path, bytes: &[u8]) -> Result<String> {
    if bytes.len() > MAX_IMAGE {
        return Err(invalid());
    }
    let format = image::guess_format(bytes).map_err(|_| invalid())?;
    let ext = match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Gif => "gif",
        ImageFormat::Bmp => "bmp",
        ImageFormat::WebP => "webp",
        _ => return Err(invalid()),
    };
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|_| invalid())?;
    let hash = format!("{:x}", Sha256::digest(bytes));
    let reference = format!("images/{hash}.{ext}");
    let path = root.join(&reference);
    if path.exists() {
        if fs::read(&path)? != bytes {
            return Err(Error::Integrity("图片摘要与内容不符".into()));
        }
    } else {
        // Publish the digest filename only after the entire image is durable.
        // A failed/interrupted write cannot leave a partial file at that name.
        let mut file = tempfile::NamedTempFile::new_in(root.join("images"))?;
        file.write_all(bytes)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(&path)
            .map_err(|e| Error::Io(e.error))?;
    }
    Ok(reference)
}

pub fn read(root: &Path, reference: &str) -> Result<String> {
    if !valid_reference(reference) {
        return Err(invalid());
    }
    let path = root.join(reference);
    if fs::metadata(&path)?.len() > MAX_IMAGE as u64 {
        return Err(invalid());
    }
    let bytes = fs::read(path)?;
    let ext = reference.rsplit('.').next().ok_or_else(invalid)?;
    let mime = if ext == "jpg" { "jpeg" } else { ext };
    Ok(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(bytes)
    ))
}

// Disposable derived cache: originals remain the only backup/database references.
pub fn thumbnail(root: &Path, reference: &str) -> Result<String> {
    if !valid_reference(reference) {
        return Err(invalid());
    }
    let embedded = CATALOG_ART
        .iter()
        .find(|art| art.reference == reference)
        .map(|art| art.thumbnail);
    if let Some(bytes) = embedded {
        return Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)));
    }
    let hash = reference
        .strip_prefix("images/")
        .unwrap()
        .split('.')
        .next()
        .unwrap();
    let directory = root.join("thumbnails-v1");
    let path = directory.join(format!("{hash}.jpg"));
    let cached = fs::read(&path)
        .ok()
        .filter(|b| !b.is_empty() && b.len() <= MAX_IMAGE && b.starts_with(&[0xff, 0xd8]));
    let bytes = if let Some(bytes) = cached {
        bytes
    } else {
        let original = root.join(reference);
        if fs::metadata(&original)?.len() > MAX_IMAGE as u64 {
            return Err(invalid());
        }
        let mut reader = ImageReader::open(original)?.with_guessed_format()?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        let picture = reader
            .decode()
            .map_err(|_| invalid())?
            .thumbnail(640, 426)
            .to_rgb8();
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 82)
            .encode_image(&picture)
            .map_err(|_| invalid())?;
        fs::create_dir_all(&directory)?;
        let mut file = tempfile::NamedTempFile::new_in(&directory)?;
        file.write_all(&bytes)?;
        file.persist(&path).map_err(|e| Error::Io(e.error))?;
        bytes
    };
    Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)))
}
