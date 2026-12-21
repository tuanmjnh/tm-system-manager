//! Local account store for the header Account panel.
//!
//! One account per device, stored in `<data>/account.json`. Passwords are
//! never stored in plain text: each account keeps a random salt and the
//! SHA-256 hash of `salt:password`.

use crate::services::storage::AppPaths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub username: String,
    pub display_name: String,
    pub email: String,
    pub salt: String,
    pub password_hash: String,
}

#[derive(Debug, Clone)]
pub struct AccountStore {
    path: PathBuf,
    account: Option<Account>,
    signed_in: bool,
}

fn hash_password(salt: &str, password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(password.as_bytes());
    hex::encode(hasher.finalize())
}

fn new_salt() -> Result<String, &'static str> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| "account.err.random")?;
    Ok(hex::encode(bytes))
}

fn valid_username(username: &str) -> bool {
    let length = username.chars().count();
    (3..=32).contains(&length)
        && username
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

fn valid_email(email: &str) -> bool {
    if email.is_empty() || email.contains(char::is_whitespace) {
        return false;
    }
    match email.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        }
        None => false,
    }
}

impl AccountStore {
    pub fn load(paths: &AppPaths) -> Self {
        let path = paths.data.join("account.json");
        let account = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Account>(&raw).ok());
        Self {
            path,
            account,
            signed_in: false,
        }
    }

    /// Store with no backing file, used when app directories are unavailable.
    pub fn unavailable() -> Self {
        Self {
            path: PathBuf::new(),
            account: None,
            signed_in: false,
        }
    }

    pub fn account(&self) -> Option<&Account> {
        self.account.as_ref()
    }

    pub fn is_signed_in(&self) -> bool {
        self.signed_in && self.account.is_some()
    }

    fn persist(&self) -> Result<(), &'static str> {
        let Some(account) = &self.account else {
            return Ok(());
        };
        if self.path.as_os_str().is_empty() {
            return Err("account.err.io");
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|_| "account.err.io")?;
        }
        let temp = self.path.with_extension("json.tmp");
        let mut bytes = serde_json::to_vec_pretty(account).map_err(|_| "account.err.io")?;
        bytes.push(b'\n');
        fs::write(&temp, bytes).map_err(|_| "account.err.io")?;
        fs::rename(&temp, &self.path).map_err(|_| "account.err.io")?;
        Ok(())
    }

    /// Create the local account and sign in. Returns an i18n error key on failure.
    pub fn register(
        &mut self,
        username: &str,
        display_name: &str,
        email: &str,
        password: &str,
    ) -> Result<(), &'static str> {
        if self.account.is_some() {
            return Err("account.err.exists");
        }
        let username = username.trim().to_ascii_lowercase();
        let display_name = display_name.trim();
        let email = email.trim();
        if username.is_empty() || email.is_empty() || password.is_empty() {
            return Err("account.err.required");
        }
        if !valid_username(&username) {
            return Err("account.err.username");
        }
        if !valid_email(email) {
            return Err("account.err.email");
        }
        if password.chars().count() < 8 {
            return Err("account.err.password");
        }
        let salt = new_salt()?;
        let password_hash = hash_password(&salt, password);
        let display_name = if display_name.is_empty() {
            username.clone()
        } else {
            display_name.to_string()
        };
        let candidate = Account {
            username,
            display_name,
            email: email.to_string(),
            salt,
            password_hash,
        };
        let previous = self.account.replace(candidate);
        if let Err(err) = self.persist() {
            self.account = previous;
            return Err(err);
        }
        self.signed_in = true;
        Ok(())
    }

    pub fn login(&mut self, username: &str, password: &str) -> Result<(), &'static str> {
        let username = username.trim().to_ascii_lowercase();
        if username.is_empty() || password.is_empty() {
            return Err("account.err.required");
        }
        let Some(account) = self.account.as_ref() else {
            return Err("account.err.no_account");
        };
        if account.username != username
            || hash_password(&account.salt, password) != account.password_hash
        {
            return Err("account.err.credentials");
        }
        self.signed_in = true;
        Ok(())
    }

    pub fn logout(&mut self) {
        self.signed_in = false;
    }

    pub fn update_profile(&mut self, display_name: &str, email: &str) -> Result<(), &'static str> {
        if !self.is_signed_in() {
            return Err("account.err.credentials");
        }
        let display_name = display_name.trim();
        let email = email.trim();
        if display_name.is_empty() || email.is_empty() {
            return Err("account.err.required");
        }
        if !valid_email(email) {
            return Err("account.err.email");
        }
        let Some(account) = self.account.as_mut() else {
            return Err("account.err.no_account");
        };
        account.display_name = display_name.to_string();
        account.email = email.to_string();
        self.persist()
    }

    pub fn change_password(
        &mut self,
        current: &str,
        new_password: &str,
    ) -> Result<(), &'static str> {
        if !self.is_signed_in() {
            return Err("account.err.credentials");
        }
        if current.is_empty() || new_password.is_empty() {
            return Err("account.err.required");
        }
        if new_password.chars().count() < 8 {
            return Err("account.err.password");
        }
        let Some(account) = self.account.as_mut() else {
            return Err("account.err.no_account");
        };
        if hash_password(&account.salt, current) != account.password_hash {
            return Err("account.err.credentials");
        }
        let salt = new_salt()?;
        account.salt = salt.clone();
        account.password_hash = hash_password(&salt, new_password);
        self.persist()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_paths(name: &str) -> AppPaths {
        let root: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("test-tmp-account-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        AppPaths {
            root: root.clone(),
            config: root.clone(),
            data: root.clone(),
            database: root.clone(),
            cache: root.clone(),
            temp: root.clone(),
            logs: root.clone(),
            downloads: root.clone(),
            webview_data: root.clone(),
        }
    }

    #[test]
    fn register_login_profile_and_password() {
        let paths = temp_paths("flow");
        let mut store = AccountStore::load(&paths);
        assert!(store.register("ab", "", "a@b.co", "12345678").is_err());
        assert!(store
            .register("tuan", "Tuan", "not-an-email", "12345678")
            .is_err());
        assert!(store
            .register("tuan", "Tuan", "tuan@example.com", "short")
            .is_err());
        store
            .register("Tuan", "Tuan Nguyen", "tuan@example.com", "matkhau123")
            .expect("register");
        assert!(store.is_signed_in());
        assert!(!store
            .account()
            .unwrap()
            .password_hash
            .contains("matkhau123"));

        store.logout();
        assert!(!store.is_signed_in());
        assert_eq!(
            store.login("tuan", "wrong-pass"),
            Err("account.err.credentials")
        );
        assert!(store.login(" TUAN ", "matkhau123").is_ok());

        store
            .update_profile("New Name", "new@example.com")
            .expect("profile");
        assert_eq!(
            store.change_password("bad", "newpass123"),
            Err("account.err.credentials")
        );
        assert_eq!(
            store.change_password("matkhau123", "short"),
            Err("account.err.password")
        );
        store
            .change_password("matkhau123", "newpass123")
            .expect("change password");

        let reloaded = AccountStore::load(&paths);
        let account = reloaded.account().expect("persisted account");
        assert_eq!(account.username, "tuan");
        assert_eq!(account.display_name, "New Name");
        let mut reloaded = reloaded;
        assert!(reloaded.login("tuan", "matkhau123").is_err());
        assert!(reloaded.login("tuan", "newpass123").is_ok());
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn unavailable_store_reports_io_error_without_state_change() {
        let mut store = AccountStore::unavailable();
        assert_eq!(
            store.register("tuan", "Tuan", "tuan@example.com", "matkhau123"),
            Err("account.err.io")
        );
        assert!(store.account().is_none());
        assert!(!store.is_signed_in());
    }
}
