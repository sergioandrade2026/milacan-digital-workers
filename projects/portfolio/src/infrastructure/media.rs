use super::database::{error, id, Repository};
use super::optimization::optimize;
use crate::catalog::domain::{valid_id, Photo};
use base64::{engine::general_purpose::STANDARD, Engine};
use numamatsu_storage::params;
use std::io::Write;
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
        let optimized = optimize(&bytes)?;
        let image = id();
        let folder = self.root.join("images").join(account);
        std::fs::create_dir_all(&folder).map_err(error)?;
        let relative = format!("images/{account}/{image}.webp");
        let target = self.root.join(&relative);
        let thumbnail = folder.join(format!("{image}.preview.webp"));
        atomic_write(&target, &optimized.main)?;
        if let Err(error) = atomic_write(&thumbnail, &optimized.preview) {
            let _ = std::fs::remove_file(&target);
            return Err(error);
        }
        if let Err(e) = self.connection.execute(
            "INSERT INTO images(account,id,path,mime) VALUES($1,$2,$3,'image/webp')",
            params![account, image, relative],
        ) {
            let _ = std::fs::remove_file(&target);
            let _ = std::fs::remove_file(thumbnail);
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
    let legacy = format!("images/{account}/{id}.png");
    let optimized = format!("images/{account}/{id}.webp");
    if path != legacy && path != optimized {
        return Err("Imagem inválida.".into());
    }
    let main = repo.root.join(&optimized);
    let thumbnail = repo
        .root
        .join(format!("images/{account}/{id}.preview.webp"));
    if !main.exists() || !thumbnail.exists() {
        let source = checked_read(repo, &repo.root.join(&path), 80 * 1024 * 1024)
            .or_else(|_| checked_read(repo, &main, MAX_IMAGE_BYTES))?;
        let encoded = optimize(&source)?;
        if path == legacy || !main.exists() {
            atomic_write(&main, &encoded.main)?;
        }
        atomic_write(&thumbnail, &encoded.preview)?;
    }
    if path == legacy {
        let changed=repo.connection.execute("UPDATE images SET path=$3,mime='image/webp' WHERE account=$1 AND id=$2 AND path=$4",params![account,id,optimized,legacy]).map_err(error)?;
        if changed == 1 {
            let _ = std::fs::remove_file(repo.root.join(legacy));
        }
    }
    let bytes = checked_read(repo, &thumbnail, MAX_IMAGE_BYTES)?;
    Ok(Photo {
        id: id.into(),
        preview: format!("data:image/webp;base64,{}", STANDARD.encode(bytes)),
    })
}
fn checked_read(
    repo: &Repository,
    path: &std::path::Path,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let root = repo.root.canonicalize().map_err(error)?;
    let path = path.canonicalize().map_err(error)?;
    if !path.starts_with(root) || std::fs::metadata(&path).map_err(error)?.len() > limit as u64 {
        return Err("Imagem inválida.".into());
    }
    std::fs::read(path).map_err(error)
}
fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let temporary = path.with_extension(format!("{}.tmp", id()));
    let result = (|| -> Result<(), String> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(error)?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(error)?;
        std::fs::rename(&temporary, path).map_err(error)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}
impl Repository {
    /// One pass in bounded batches; failures are retried on the next startup/read.
    pub fn optimize_existing_images(&self) -> Result<(usize, usize), String> {
        let mut after = (String::new(), String::new());
        let mut optimized = 0;
        let mut failures = 0;
        loop {
            let batch=self.connection.prepare("SELECT account,id FROM images WHERE mime<>'image/webp' AND (account,id)>($1,$2) ORDER BY account,id LIMIT 16").map_err(error)?.query_map(params![after.0,after.1],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(error)?.collect::<Result<Vec<_>,_>>().map_err(error)?;
            if batch.is_empty() {
                break;
            }
            for (account, image) in batch {
                after = (account.clone(), image.clone());
                match photo(self, &account, &image) {
                    Ok(_) => optimized += 1,
                    Err(_) => failures += 1,
                }
            }
        }
        Ok((optimized, failures))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_images_are_cached_and_isolated_and_new_uploads_use_webp() {
        let mut connection = numamatsu_storage::test_connection("optimized_media").unwrap();
        super::super::database::migrate(&mut connection).unwrap();
        let root = std::env::temp_dir().join(format!("numamatsu-media-{}", id()));
        let account = "a".repeat(32);
        let image = id();
        let folder = root.join("images").join(&account);
        std::fs::create_dir_all(&folder).unwrap();
        let legacy = format!("images/{account}/{image}.png");
        image::DynamicImage::new_rgba8(32, 16)
            .save(root.join(&legacy))
            .unwrap();
        connection
            .execute(
                "INSERT INTO images(account,id,path,mime) VALUES($1,$2,$3,'image/png')",
                params![account, image, legacy],
            )
            .unwrap();
        let mut repo = Repository {
            connection,
            root: root.clone(),
        };
        let first = repo.photo(&account, &image).unwrap();
        assert!(first.preview.starts_with("data:image/webp;base64,"));
        assert!(!root.join(&legacy).exists());
        assert!(repo.photo(&"b".repeat(32), &image).is_err());
        let thumbnail = folder.join(format!("{image}.preview.webp"));
        let modified = std::fs::metadata(&thumbnail).unwrap().modified().unwrap();
        assert_eq!(repo.photo(&account, &image).unwrap().preview, first.preview);
        assert_eq!(
            std::fs::metadata(thumbnail).unwrap().modified().unwrap(),
            modified
        );
        let mime: String = repo
            .connection
            .query_row(
                "SELECT mime FROM images WHERE account=$1 AND id=$2",
                params![account, image],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(mime, "image/webp");
        let mut input = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(20, 10)
            .write_to(&mut input, image::ImageFormat::Png)
            .unwrap();
        let uploaded = repo
            .upload(&account, None, input.into_inner(), true)
            .unwrap();
        assert!(folder.join(format!("{uploaded}.webp")).exists());
        assert!(repo
            .photo(&account, &uploaded)
            .unwrap()
            .preview
            .starts_with("data:image/webp;base64,"));
        assert_eq!(repo.optimize_existing_images().unwrap(), (0, 0));
        std::fs::remove_dir_all(root).unwrap();
    }
}
