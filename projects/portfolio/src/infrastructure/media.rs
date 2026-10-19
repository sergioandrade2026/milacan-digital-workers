use super::database::{error, id, Repository};
use crate::catalog::domain::{valid_id, Photo};
use base64::{engine::general_purpose::STANDARD, Engine};
use numamatsu_storage::params;
use std::io::{Cursor, Write};
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
impl Repository {
    // Small requests avoid imposing a 5 MB body limit on every endpoint.
    pub fn upload(
        &mut self,
        account: &str,
        upload: Option<String>,
        chunk: Vec<u8>,
        finish: bool,
    ) -> Result<String, String> {
        valid_id(account)?;
        if chunk.len() > 256 * 1024 {
            return Err("Bloco de upload maior que o limite.".into());
        }
        let uploads = self.root.join("uploads").join(account);
        std::fs::create_dir_all(&uploads).map_err(error)?;
        let new = upload.is_none();
        let upload = upload.unwrap_or_else(id);
        valid_id(&upload)?;
        let path = uploads.join(format!("{upload}.part"));
        let mut options = std::fs::OpenOptions::new();
        options.append(true);
        if new {
            options.create_new(true);
        }
        let mut file = options.open(&path).map_err(error)?;
        if file.metadata().map_err(error)?.len() + chunk.len() as u64 > MAX_IMAGE_BYTES as u64 {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err("Cada imagem deve ter até 5 MB.".into());
        }
        file.write_all(&chunk).map_err(error)?;
        drop(file);
        if !finish {
            return Ok(upload);
        }
        let bytes = std::fs::read(&path).map_err(error)?;
        let _ = std::fs::remove_file(&path);
        let mut reader = image::ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(error)?;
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
        let decoded = reader
            .decode()
            .map_err(|_| "Imagem inválida ou maior que 4096 × 4096 pixels.".to_owned())?;
        let mut encoded = Cursor::new(Vec::new());
        decoded
            .write_to(&mut encoded, image::ImageFormat::Png)
            .map_err(error)?;
        if encoded.get_ref().len() > 32 * 1024 * 1024 {
            return Err("Imagem muito grande após processamento.".into());
        }
        let image = id();
        let folder = self.root.join("images").join(account);
        std::fs::create_dir_all(&folder).map_err(error)?;
        let relative = format!("images/{account}/{image}.png");
        let target = self.root.join(&relative);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(error)?;
        file.write_all(encoded.get_ref())
            .and_then(|_| file.sync_all())
            .map_err(error)?;
        if let Err(e) = self.connection.execute(
            "INSERT INTO images(account,id,path,mime) VALUES($1,$2,$3,'image/png')",
            params![account, image, relative],
        ) {
            let _ = std::fs::remove_file(target);
            return Err(error(e));
        }
        Ok(image)
    }
}
pub fn photo(repo: &Repository, account: &str, id: &str) -> Result<Photo, String> {
    valid_id(account)?;
    valid_id(id)?;
    let path: String = repo
        .connection
        .query_row(
            "SELECT path FROM images WHERE account=$1 AND id=$2",
            params![account, id],
            |r| r.get(0),
        )
        .map_err(error)?;
    if path != format!("images/{account}/{id}.png") {
        return Err("Imagem inválida.".into());
    }
    let path = repo.root.join(path);
    let root = repo.root.canonicalize().map_err(error)?;
    let path = path.canonicalize().map_err(error)?;
    if !path.starts_with(&root) || std::fs::metadata(&path).map_err(error)?.len() > 32 * 1024 * 1024
    {
        return Err("Imagem inválida.".into());
    }
    let bytes = std::fs::read(path).map_err(error)?;
    let decoded = image::load_from_memory(&bytes)
        .map_err(error)?
        .thumbnail(800, 800)
        .to_rgb8();
    let decoded = image::DynamicImage::ImageRgb8(decoded);
    let mut preview = Cursor::new(Vec::new());
    decoded
        .write_to(&mut preview, image::ImageFormat::Jpeg)
        .map_err(error)?;
    Ok(Photo {
        id: id.into(),
        preview: format!(
            "data:image/jpeg;base64,{}",
            STANDARD.encode(preview.into_inner())
        ),
    })
}
