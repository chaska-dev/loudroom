//! Custom images and cached Discord avatars.

use std::{
    collections::HashSet,
    fs, io,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use image::{DynamicImage, ImageFormat, ImageReader, Limits};

use crate::i18n::tr;

pub const BASE_IMAGE: &[u8] = include_bytes!("../base.png");
/// Extensions offered by the file dialog. The content decides the real format.
pub const EXTENSIONS: [&str; 3] = ["png", "gif", "webp"];

const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_SIDE_PIXELS: u32 = 4096;
const MAX_DECODE_BYTES: u64 = 128 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ImageRef {
    Base,
    Custom(String),
    Avatar(String),
}

impl ImageRef {
    pub fn url(&self) -> String {
        match self {
            Self::Base => "/images/base.png".into(),
            Self::Custom(file) => format!("/images/custom/{file}"),
            Self::Avatar(file) => format!("/images/avatars/{file}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ImageStore {
    custom: PathBuf,
    avatars: PathBuf,
}

impl ImageStore {
    pub fn new(directory: &Path) -> Self {
        Self {
            custom: directory.join("images"),
            avatars: directory.join("avatars"),
        }
    }

    pub fn read(&self, image: &ImageRef) -> io::Result<Vec<u8>> {
        match self.path(image) {
            Some(path) => fs::read(path),
            None => Ok(BASE_IMAGE.to_vec()),
        }
    }

    /// Resolves the last part of an image URL. Rejects anything but our own file names.
    pub fn resolve(&self, kind: &str, file: &str) -> Option<(PathBuf, &'static str)> {
        let (stem, extension) = file.split_once('.')?;
        let content_type = match extension {
            "png" => "image/png",
            "gif" => "image/gif",
            "webp" => "image/webp",
            _ => return None,
        };
        let directory = match kind {
            "custom" => &self.custom,
            "avatars" => &self.avatars,
            _ => return None,
        };
        is_safe_name(stem).then(|| (directory.join(file), content_type))
    }

    /// Validates an image chosen by the user and copies it. Returns the new file name.
    pub fn import(&self, source: &Path) -> Result<String, String> {
        let file = fs::File::open(source).map_err(|error| {
            tr!(
                "No se pudo abrir: {error}",
                "Could not open it: {error}",
                "Não foi possível abrir: {error}"
            )
        })?;
        let mut bytes = Vec::new();
        // One extra byte is enough to notice a file over the limit.
        file.take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| {
                tr!(
                    "No se pudo leer: {error}",
                    "Could not read it: {error}",
                    "Não foi possível ler: {error}"
                )
            })?;
        let extension = validate(&bytes)?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let name = format!("{nanos:x}.{extension}");
        write_file(&self.custom, &name, &bytes)?;
        Ok(name)
    }

    pub fn delete_custom(&self, file: &str) {
        if let Some((path, _)) = self.resolve("custom", file) {
            // A leftover file is harmless.
            let _ = fs::remove_file(path);
        }
    }

    pub fn delete_avatar(&self, file: &str) {
        if let Some((path, _)) = self.resolve("avatars", file) {
            let _ = fs::remove_file(path);
        }
    }

    pub fn cached_avatars(&self) -> HashSet<String> {
        fs::read_dir(&self.avatars)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect()
    }

    /// Downloads an avatar and removes the older ones of the same user.
    pub async fn download_avatar(
        &self,
        http: &reqwest::Client,
        avatar: &Avatar,
    ) -> Result<(), String> {
        let network = |error: reqwest::Error| {
            tr!(
                "No se pudo descargar el avatar: {error}",
                "Could not download the avatar: {error}",
                "Não foi possível baixar o avatar: {error}"
            )
        };
        let mut response = http
            .get(&avatar.url)
            .timeout(DOWNLOAD_TIMEOUT)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(network)?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network)? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() as u64 > MAX_FILE_BYTES {
                return Err(tr!(
                    "El avatar es demasiado grande",
                    "The avatar is too large",
                    "O avatar é grande demais"
                ));
            }
        }
        validate(&bytes)?;
        write_file(&self.avatars, &avatar.file, &bytes)?;
        for file in self.cached_avatars() {
            if file != avatar.file && file.starts_with(&avatar.user_prefix) {
                let _ = fs::remove_file(self.avatars.join(file));
            }
        }
        Ok(())
    }

    fn path(&self, image: &ImageRef) -> Option<PathBuf> {
        match image {
            ImageRef::Base => None,
            ImageRef::Custom(file) => Some(self.custom.join(file)),
            ImageRef::Avatar(file) => Some(self.avatars.join(file)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Avatar {
    pub file: String,
    url: String,
    user_prefix: String,
}

impl Avatar {
    /// Returns `None` for IDs that do not belong to Discord, such as simulated people.
    pub fn new(user_id: &str, hash: Option<&str>) -> Option<Self> {
        let number: u64 = user_id.parse().ok()?;
        let user_prefix = format!("{number}_");
        Some(match hash.filter(|hash| is_safe_name(hash)) {
            Some(hash) => {
                let extension = if hash.starts_with("a_") { "gif" } else { "png" };
                Self {
                    file: format!("{number}_{hash}.{extension}"),
                    url: format!(
                        "https://cdn.discordapp.com/avatars/{number}/{hash}.{extension}?size=256"
                    ),
                    user_prefix,
                }
            }
            None => Self {
                file: format!("{number}_default.png"),
                url: format!(
                    "https://cdn.discordapp.com/embed/avatars/{}.png",
                    (number >> 22) % 6
                ),
                user_prefix,
            },
        })
    }
}

fn is_safe_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn write_file(directory: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    fs::create_dir_all(directory)
        .and_then(|()| fs::write(directory.join(name), bytes))
        .map_err(|error| {
            tr!(
                "No se pudo guardar la imagen: {error}",
                "Could not save the image: {error}",
                "Não foi possível salvar a imagem: {error}"
            )
        })
}

/// Checks size and content. Returns the extension that matches the real format.
fn validate(bytes: &[u8]) -> Result<&'static str, String> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(tr!(
            "La imagen supera los 10 MB",
            "The image is over 10 MB",
            "A imagem passa de 10 MB"
        ));
    }
    let extension = match image::guess_format(bytes) {
        Ok(ImageFormat::Png) => "png",
        Ok(ImageFormat::Gif) => "gif",
        Ok(ImageFormat::WebP) => "webp",
        _ => {
            return Err(tr!(
                "El archivo no es PNG, GIF ni WebP",
                "The file is not PNG, GIF or WebP",
                "O arquivo não é PNG, GIF nem WebP"
            ));
        }
    };
    decode(bytes)?;
    Ok(extension)
}

/// Decodes the first frame, with limits against decompression bombs.
pub fn decode(bytes: &[u8]) -> Result<DynamicImage, String> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE_PIXELS);
    limits.max_image_height = Some(MAX_SIDE_PIXELS);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    let mut reader = ImageReader::new(io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    reader.limits(limits);
    reader.decode().map_err(|error| match error {
        image::ImageError::Limits(_) => {
            tr!(
                "La imagen supera los {MAX_SIDE_PIXELS} píxeles por lado",
                "The image is over {MAX_SIDE_PIXELS} pixels per side",
                "A imagem passa de {MAX_SIDE_PIXELS} pixels por lado"
            )
        }
        _ => tr!(
            "La imagen está dañada",
            "The image is damaged",
            "A imagem está danificada"
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let mut bytes = io::Cursor::new(Vec::new());
        DynamicImage::new_rgba8(width, height)
            .write_to(&mut bytes, format)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn validates_content_and_size() {
        assert_eq!(validate(&encode(4, 4, ImageFormat::Png)), Ok("png"));
        assert_eq!(validate(&encode(4, 4, ImageFormat::Gif)), Ok("gif"));
        assert_eq!(validate(&encode(4, 4, ImageFormat::WebP)), Ok("webp"));
        assert!(validate(b"<svg onload=alert(1)>").is_err());
        assert!(validate(&encode(4, 4, ImageFormat::Png)[..30]).is_err());
        let wide = validate(&encode(MAX_SIDE_PIXELS + 1, 1, ImageFormat::Png));
        assert!(wide.unwrap_err().contains("píxeles"));
        let heavy = vec![0; MAX_FILE_BYTES as usize + 1];
        assert!(validate(&heavy).unwrap_err().contains("10 MB"));
    }

    #[test]
    fn imports_by_content_and_resolves_only_safe_names() {
        let directory = std::env::temp_dir().join(format!("loudroom-img-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("wrong.png");
        fs::write(&source, encode(4, 4, ImageFormat::Gif)).unwrap();
        let store = ImageStore::new(&directory);
        let name = store.import(&source).unwrap();
        let (path, content_type) = store.resolve("custom", &name).unwrap();
        assert!(path.exists() && content_type == "image/gif");
        for file in [
            "../config.json",
            "..\\x.png",
            "a.b.png",
            ".png",
            "a.html",
            "c:x.png",
        ] {
            assert!(store.resolve("custom", file).is_none(), "{file}");
        }
        assert!(store.resolve("other", &name).is_none());
        store.delete_custom(&name);
        assert!(!path.exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn builds_avatar_urls() {
        let animated = Avatar::new("80351110224678912", Some("a_1f")).unwrap();
        assert_eq!(animated.file, "80351110224678912_a_1f.gif");
        assert!(Avatar::new("sim-1", None).is_none());
        let unsafe_hash = Avatar::new("80351110224678912", Some("../x")).unwrap();
        assert_eq!(unsafe_hash.file, "80351110224678912_default.png");
    }
}
