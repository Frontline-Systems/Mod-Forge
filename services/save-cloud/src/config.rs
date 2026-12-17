use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub db_path: PathBuf,
    pub blob_dir: PathBuf,
    /// HMAC key for access tokens.
    pub token_secret: Vec<u8>,
    /// Shared secret workers present. Empty disables the worker API entirely.
    pub worker_token: String,
    /// Secret for the admin endpoints. Empty disables them.
    pub admin_token: String,
    pub max_upload_bytes: usize,
    pub retention_secs: i64,
    pub lease_secs: i64,
    pub max_attempts: i64,
    pub rate_per_minute: u32,
    pub auth_rate_per_minute: u32,
    pub max_active_jobs_per_client: i64,
    pub token_ttl_secs: i64,
    pub nonce_ttl_secs: i64,
    pub worker_online_secs: i64,
    /// Enables the harmless `echo` operation used to test the pipeline. Never a real capability.
    pub enable_test_ops: bool,
    pub version: &'static str,
}

impl Config {
    pub fn for_dir(dir: &std::path::Path) -> Self {
        Self {
            db_path: dir.join("save-cloud.sqlite"),
            blob_dir: dir.join("blobs"),
            token_secret: crate::security::random_bytes(32),
            worker_token: String::new(),
            admin_token: String::new(),
            max_upload_bytes: 8 * 1024 * 1024,
            retention_secs: 24 * 3600,
            lease_secs: 120,
            max_attempts: 3,
            rate_per_minute: 120,
            auth_rate_per_minute: 20,
            max_active_jobs_per_client: 10,
            token_ttl_secs: 15 * 60,
            nonce_ttl_secs: 60,
            worker_online_secs: 30,
            enable_test_ops: false,
            version: env!("CARGO_PKG_VERSION"),
        }
    }

    /// Read configuration from the environment. Secrets are never defaulted to anything guessable.
    pub fn from_env() -> Result<Self, String> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let dir = PathBuf::from(get("SAVECLOUD_DATA_DIR").unwrap_or_else(|| "./data".into()));
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create data dir: {e}"))?;
        let mut c = Self::for_dir(&dir);
        match get("SAVECLOUD_TOKEN_SECRET") {
            Some(s) if s.len() >= 32 => c.token_secret = s.into_bytes(),
            Some(_) => return Err("SAVECLOUD_TOKEN_SECRET must be at least 32 characters".into()),
            None => tracing::warn!("SAVECLOUD_TOKEN_SECRET not set: using a random key; tokens will not survive a restart"),
        }
        for (k, dst) in [("SAVECLOUD_WORKER_TOKEN", &mut c.worker_token), ("SAVECLOUD_ADMIN_TOKEN", &mut c.admin_token)] {
            if let Some(v) = get(k) {
                if v.len() < 24 { return Err(format!("{k} must be at least 24 characters")); }
                *dst = v;
            }
        }
        let num = |k: &str, d: i64| get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        c.max_upload_bytes = num("SAVECLOUD_MAX_UPLOAD_BYTES", c.max_upload_bytes as i64) as usize;
        c.retention_secs = num("SAVECLOUD_RETENTION_SECS", c.retention_secs);
        c.rate_per_minute = num("SAVECLOUD_RATE_PER_MINUTE", c.rate_per_minute as i64) as u32;
        c.enable_test_ops = get("SAVECLOUD_ENABLE_TEST_OPS").as_deref() == Some("1");
        Ok(c)
    }
}
