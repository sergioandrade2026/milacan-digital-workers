use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use rand::RngCore;
fn key(create: bool) -> Result<[u8; 32], String> {
    use std::{fs, io::Write};
    let root = std::env::var_os("NUMAMATSU_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "data".into())
        .join("private-integrations");
    let path = root.join("inter-encryption.key");
    let fail = || {
        "A chave de proteção do Inter não está disponível. Restaure o armazenamento persistente."
            .to_owned()
    };
    if !path.exists() && create {
        fs::create_dir_all(&root).map_err(|_| fail())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).map_err(|_| fail())?;
        }
        let temp = root.join(format!(".inter-{}", crate::infrastructure::id()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp).map_err(|_| fail())?;
        let mut bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| fail())?;
        let result = fs::hard_link(&temp, &path);
        let _ = fs::remove_file(&temp);
        if result.is_err() && !path.exists() {
            return Err(fail());
        }
    }
    let metadata = fs::symlink_metadata(&path).map_err(|_| fail())?;
    if !metadata.file_type().is_file() || metadata.len() != 32 {
        return Err(fail());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(fail());
        }
    }
    fs::read(path)
        .map_err(|_| fail())?
        .try_into()
        .map_err(|_| fail())
}
pub fn seal(aad: &str, value: &str, create: bool) -> Result<String, String> {
    let mut nonce = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let cipher = Aes256Gcm::new_from_slice(&key(create)?)
        .map_err(|_| "Proteção indisponível.".to_owned())?;
    let value = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: value.as_bytes(),
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "Não foi possível proteger a integração Inter.".to_owned())?;
    Ok(nonce
        .iter()
        .chain(value.iter())
        .map(|v| format!("{v:02x}"))
        .collect())
}
pub fn open(aad: &str, value: &str) -> Result<String, String> {
    let fail = || "Não foi possível ler a configuração protegida do Inter.".to_owned();
    if value.len() < 56
        || !value.len().is_multiple_of(2)
        || !value.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(fail());
    }
    let bytes = (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).map_err(|_| fail()))
        .collect::<Result<Vec<_>, _>>()?;
    let cipher = Aes256Gcm::new_from_slice(&key(false)?).map_err(|_| fail())?;
    let clear = cipher
        .decrypt(
            Nonce::from_slice(&bytes[..12]),
            Payload {
                msg: &bytes[12..],
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| fail())?;
    String::from_utf8(clear).map_err(|_| fail())
}
