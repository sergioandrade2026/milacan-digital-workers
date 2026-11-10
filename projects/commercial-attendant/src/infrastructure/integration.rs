//! Global admin configuration. Encryption keys never leave the server or enter PostgreSQL.
use super::{
    error,
    meta::{numeric_id, open, random, seal, unhex},
    now, Repository,
};
use crate::meta::IntegrationInput;
use numamatsu_storage::{params, OptionalExtension};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
const AAD: &str = "numamatsu:meta:configuration:v1";

pub fn validate(mut data: IntegrationInput) -> Result<IntegrationInput, String> {
    for field in [
        &mut data.app_id,
        &mut data.config_id,
        &mut data.version,
        &mut data.n8n_url,
        &mut data.app_secret,
        &mut data.verify_token,
        &mut data.n8n_key,
    ] {
        *field = field.trim().into();
    }
    if !numeric_id(&data.app_id) {
        return Err("Informe o ID do aplicativo Meta.".into());
    }
    if !numeric_id(&data.config_id) {
        return Err("Informe o ID da configuração de cadastro da Meta.".into());
    }
    if data.config_id == data.app_id {
        return Err("O ID da configuração de cadastro é diferente do ID do aplicativo. Copie o Configuration ID de WhatsApp Embedded Signup na Meta.".into());
    }
    let version = data
        .version
        .strip_prefix('v')
        .and_then(|s| s.split_once('.'));
    if !version.is_some_and(|(major, minor)| {
        !major.is_empty()
            && !minor.is_empty()
            && major.bytes().all(|b| b.is_ascii_digit())
            && minor.bytes().all(|b| b.is_ascii_digit())
    }) || data.version.len() > 16
    {
        return Err("Informe a versão da API no formato v23.0.".into());
    }
    let url = url::Url::parse(&data.n8n_url)
        .map_err(|_| "Informe a URL de produção do fluxo n8n.".to_owned())?;
    if data.n8n_url.len() > 2048
        || url.scheme() != "https"
        || url.host_str() != Some("n8n.numamatsu.site")
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.path().starts_with("/webhook/")
        || url.path().len() <= 9
    {
        return Err(
            "Use a URL HTTPS de produção em n8n.numamatsu.site/webhook/, sem senhas ou parâmetros."
                .into(),
        );
    }
    for (value, name, min) in [
        (&data.app_secret, "Segredo do aplicativo Meta", 16),
        (&data.verify_token, "Token de verificação da Meta", 32),
        (&data.n8n_key, "Chave de recebimento do n8n", 32),
    ] {
        if !(min..=4096).contains(&value.len()) || !value.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(format!(
                "{name}: preencha pelo menos {min} caracteres, sem espaços."
            ));
        }
    }
    Ok(data)
}
/// Existing environment configuration is a compatibility fallback until the first dashboard save.
pub fn legacy() -> IntegrationInput {
    fn env(name: &str) -> String {
        std::env::var(name).unwrap_or_default()
    }
    IntegrationInput {
        enabled: true,
        app_id: env("META_APP_ID"),
        config_id: env("META_SIGNUP_CONFIG_ID"),
        version: std::env::var("META_GRAPH_VERSION").unwrap_or("v23.0".into()),
        n8n_url: std::env::var("NUMAMATSU_N8N_WEBHOOK_URL")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| crate::meta::IntegrationInput::default().n8n_url),
        app_secret: env("META_APP_SECRET"),
        verify_token: env("META_VERIFY_TOKEN"),
        n8n_key: env("NUMAMATSU_N8N_WEBHOOK_KEY"),
    }
}
/// Atomic publication keeps concurrent saves from creating different keys or reading a partial key.
fn key_at(directory: &Path, create: bool) -> Result<String, String> {
    let path = directory.join("meta-encryption.key");
    if !path.exists() && create {
        fs::create_dir_all(directory)
            .map_err(|_| "Não foi possível preparar a proteção da integração.".to_owned())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(directory, fs::Permissions::from_mode(0o700))
                .map_err(|_| "Não foi possível proteger a integração.".to_owned())?;
        }
        let temp = directory.join(format!(".meta-{}.tmp", random()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let result = (|| -> Result<(), std::io::Error> {
            let mut file = options.open(&temp)?;
            file.write_all(random().as_bytes())?;
            file.sync_all()?;
            match fs::hard_link(&temp, &path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
                Err(e) => Err(e),
            }?;
            #[cfg(unix)]
            fs::File::open(directory)?.sync_all()?;
            Ok(())
        })();
        let _ = fs::remove_file(temp);
        result.map_err(|_| "Não foi possível salvar a proteção da integração.".to_owned())?;
    }
    let metadata=fs::symlink_metadata(&path).map_err(|_|"A chave de proteção da integração está indisponível. Restaure o armazenamento persistente.".to_owned())?;
    if !metadata.file_type().is_file() || metadata.len() != 64 {
        return Err("Arquivo de proteção da integração inválido.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err("O arquivo de proteção da integração precisa ser privado.".into());
        }
    }
    let key = fs::read_to_string(path)
        .map_err(|_| "Não foi possível ler a proteção da integração.".to_owned())?;
    if unhex(&key)?.len() != 32 {
        return Err("Chave de proteção inválida.".into());
    }
    Ok(key)
}
pub fn master_key(create: bool) -> Result<String, String> {
    if let Ok(key) = std::env::var("META_TOKEN_ENCRYPTION_KEY") {
        if !key.is_empty() {
            if unhex(&key)?.len() != 32 {
                return Err("Chave de proteção inválida.".into());
            }
            return Ok(key);
        }
    }
    let root = std::env::var_os("NUMAMATSU_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data"));
    key_at(&root.join("private-integrations"), create)
}
impl Repository {
    fn encrypted_integration(&self) -> Result<Option<String>, String> {
        self.connection
            .query_row(
                "SELECT ciphertext FROM attendant_integration_config WHERE id='meta'",
                params![],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)
    }
    pub fn integration_config(&self) -> Result<Option<IntegrationInput>, String> {
        self.encrypted_integration()?
            .map(|value| {
                let plaintext = open(&master_key(false)?, AAD, &value)?;
                serde_json::from_str(&plaintext)
                    .map_err(|_| "Configuração da integração inválida.".into())
            })
            .transpose()
    }
    pub fn integration_master_key(&self) -> Result<String, String> {
        let existing:bool=self.connection.query_row("SELECT EXISTS(SELECT 1 FROM attendant_meta_connections) OR EXISTS(SELECT 1 FROM attendant_integration_config)",params![],|r|r.get(0)).map_err(error)?;
        master_key(!existing)
    }
    #[cfg(test)]
    fn persist_integration(&mut self, data: &IntegrationInput, key: &str) -> Result<(), String> {
        let ciphertext = seal(
            key,
            AAD,
            &serde_json::to_string(data).map_err(|_| "Configuração inválida.".to_owned())?,
        )?;
        self.connection.execute("INSERT INTO attendant_integration_config VALUES('meta',$1,$2) ON CONFLICT(id) DO UPDATE SET ciphertext=excluded.ciphertext,updated=excluded.updated",params![ciphertext,now()]).map_err(error)?;
        Ok(())
    }
    pub fn save_integration_config(&mut self, mut data: IntegrationInput) -> Result<(), String> {
        let key = self.integration_master_key()?;
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute_batch("SELECT pg_advisory_xact_lock(hashtext(current_schema() || 'attendant_integration_config'))").map_err(error)?;
        let stored: Option<String> = tx
            .query_row(
                "SELECT ciphertext FROM attendant_integration_config WHERE id='meta'",
                params![],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        let previous = stored
            .map(|value| {
                open(&key, AAD, &value).and_then(|plain| {
                    serde_json::from_str::<IntegrationInput>(&plain)
                        .map_err(|_| "Configuração inválida.".into())
                })
            })
            .transpose()?
            .unwrap_or_else(legacy);
        if data.app_secret.trim().is_empty() {
            data.app_secret = previous.app_secret;
        }
        if data.verify_token.trim().is_empty() {
            data.verify_token = previous.verify_token;
        }
        if data.n8n_key.trim().is_empty() {
            data.n8n_key = previous.n8n_key; // gitleaks:allow -- variable assignment, no literal secret
        }
        let data = validate(data)?;
        if previous.app_id != data.app_id {
            let connected: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM attendant_meta_connections)",
                    params![],
                    |r| r.get(0),
                )
                .map_err(error)?;
            if connected {
                return Err(
                    "Desconecte os WhatsApps vinculados antes de trocar o aplicativo Meta.".into(),
                );
            }
        }
        let ciphertext = seal(
            &key,
            AAD,
            &serde_json::to_string(&data).map_err(|_| "Configuração inválida.".to_owned())?,
        )?;
        tx.execute("INSERT INTO attendant_integration_config VALUES('meta',$1,$2) ON CONFLICT(id) DO UPDATE SET ciphertext=excluded.ciphertext,updated=excluded.updated",params![ciphertext,now()]).map_err(error)?;
        tx.commit().map_err(error)
    }
}
#[cfg(test)]
mod tests {
    use super::super::meta::hex;
    use super::*;
    fn valid() -> IntegrationInput {
        IntegrationInput {
            enabled: true,
            app_id: "123".into(),
            config_id: "456".into(),
            version: "v23.0".into(),
            n8n_url: "https://n8n.numamatsu.site/webhook/fixture".into(),
            app_secret: "fixture-meta-secret".into(),
            verify_token: "v".repeat(64),
            n8n_key: "n".repeat(64),
        }
    }
    #[test]
    fn application_id_cannot_be_used_as_signup_configuration_id() {
        let mut data = valid();
        data.config_id = data.app_id.clone();
        assert!(validate(data).err().unwrap().contains("Configuration ID"));
    }
    #[test]
    fn configuration_is_encrypted_and_public_projection_never_contains_secrets() {
        let mut r =
            Repository::open(numamatsu_storage::test_connection("integration_config").unwrap())
                .unwrap();
        let data = validate(valid()).unwrap();
        let key = "ab".repeat(32);
        r.persist_integration(&data, &key).unwrap();
        let stored = r.encrypted_integration().unwrap().unwrap();
        assert!(!stored.contains(&data.app_secret));
        assert!(!stored.contains(&data.n8n_key));
        let decoded: IntegrationInput =
            serde_json::from_str(&open(&key, AAD, &stored).unwrap()).unwrap();
        assert_eq!(decoded.app_secret, data.app_secret);
        assert!(open(&"cd".repeat(32), AAD, &stored).is_err());
        let public = serde_json::to_string(&data.redacted(true)).unwrap();
        assert!(!public.contains(&data.app_secret));
        assert!(!public.contains(&data.verify_token));
        assert!(!public.contains(&data.n8n_key));
        assert!(data.redacted(true).app_secret_set);
        for url in [
            "http://n8n.numamatsu.site/webhook/a",
            "https://evil.test/webhook/a",
            "https://n8n.numamatsu.site:1234/webhook/a",
            "https://user:password@n8n.numamatsu.site/webhook/a",
            "https://n8n.numamatsu.site/webhook-test/a",
            "https://n8n.numamatsu.site/webhook/a?secret=x",
        ] {
            assert!(
                validate(IntegrationInput {
                    n8n_url: url.into(),
                    ..valid()
                })
                .is_err(),
                "{url}"
            );
        }
    }
    #[test]
    fn automatic_key_is_persistent_private_and_never_recreated_when_missing() {
        let directory = std::env::temp_dir().join(format!(
            "numamatsu-master-{}",
            hex(&rand::random::<[u8; 16]>())
        ));
        assert!(key_at(&directory, false).is_err());
        let keys = std::thread::scope(|scope| {
            let tasks: Vec<_> = (0..4)
                .map(|_| scope.spawn(|| key_at(&directory, true).unwrap()))
                .collect();
            tasks
                .into_iter()
                .map(|task| task.join().unwrap())
                .collect::<Vec<_>>()
        });
        let key = keys.first().unwrap();
        assert!(keys.iter().all(|value| value == key));
        assert_eq!(*key, key_at(&directory, true).unwrap());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(directory.join("meta-encryption.key"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        fs::remove_file(directory.join("meta-encryption.key")).unwrap();
        assert!(key_at(&directory, false).is_err());
        fs::remove_dir(directory).unwrap();
    }
}
