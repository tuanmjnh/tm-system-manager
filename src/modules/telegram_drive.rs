//! Native Telegram Drive module (Phase 1 — pure Rust MTProto via `grammers-client`).
//!
//! Performance & security boundaries:
//! - **Lazy-loaded:** zero tokio runtime, keyring lookup, or network activity at app startup.
//!   The worker starts only when the user explicitly clicks Connect / Send OTP.
//! - **Secrets:** `api_hash` is stored in the OS Credential Manager (`keyring`), never in JSON.
//!   The MTProto session lives in `<app_data_dir>/telegram-drive/session.bin`.
//! - **No ads, no WebView, no third-party relay.**

use std::path::{Path, PathBuf};

use grammers_client::types::LoginToken;
use grammers_client::{Client, Config, SignInError};
use grammers_session::Session;
use serde::{Deserialize, Serialize};

const KEYRING_SERVICE: &str = "tm-system-manager";
const KEYRING_API_HASH_USER: &str = "telegram-api-hash";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TelegramDriveConfig {
    pub api_id: String,
    pub phone: String,
}

impl TelegramDriveConfig {
    pub fn dir(app_data_dir: &Path) -> PathBuf {
        app_data_dir.join("telegram-drive")
    }

    pub fn config_path(app_data_dir: &Path) -> PathBuf {
        Self::dir(app_data_dir).join("config.json")
    }

    pub fn session_path(app_data_dir: &Path) -> PathBuf {
        Self::dir(app_data_dir).join("session.bin")
    }

    pub fn load_or_default(app_data_dir: Option<&Path>) -> Self {
        let Some(dir) = app_data_dir else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(Self::config_path(dir)) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, app_data_dir: &Path) -> Result<(), String> {
        let d = Self::dir(app_data_dir);
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(Self::config_path(app_data_dir), json).map_err(|e| e.to_string())
    }

    pub fn has_saved_session(app_data_dir: Option<&Path>) -> bool {
        app_data_dir.is_some_and(|d| Self::session_path(d).is_file())
    }
}

pub fn save_api_hash_keyring(api_hash: &str) -> Result<(), String> {
    let trimmed = api_hash.trim();
    if trimmed.is_empty() {
        return Err("API Hash đang trống.".into());
    }
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_API_HASH_USER)
        .map_err(|e| format!("Lỗi mở Credential Manager: {e}"))?;
    entry
        .set_password(trimmed)
        .map_err(|e| format!("Không lưu được API Hash vào Credential Manager: {e}"))
}

pub fn load_api_hash_keyring() -> Option<String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_API_HASH_USER).ok()?;
    entry.get_password().ok().filter(|s| !s.trim().is_empty())
}

pub fn delete_api_hash_keyring() {
    if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, KEYRING_API_HASH_USER) {
        let _ = entry.delete_credential();
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TdAuthState {
    #[default]
    Disconnected,
    AwaitingCode {
        phone: String,
    },
    AwaitingPassword {
        hint: String,
    },
    SignedIn {
        user_display: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TdFolder {
    pub id: i64,
    pub name: String,
    pub is_saved_messages: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TdFile {
    pub id: i32,
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TdSnapshot {
    pub auth_state: TdAuthState,
    pub folders: Vec<TdFolder>,
    pub selected_folder_id: Option<i64>,
    pub files: Vec<TdFile>,
    pub last_error: Option<String>,
}

/// Commands sent from GPUI UI thread to the lazy MTProto worker thread.
pub enum TdCmd {
    ConnectExisting {
        api_id: i32,
        api_hash: String,
        session_path: PathBuf,
    },
    RequestCode {
        api_id: i32,
        api_hash: String,
        phone: String,
        session_path: PathBuf,
    },
    SubmitCode {
        code: String,
    },
    SubmitPassword {
        password: String,
    },
    LoadFolders,
    LoadFiles {
        folder_id: Option<i64>,
        limit: usize,
    },
    CreateFolder {
        title: String,
    },
    UploadFiles {
        folder_id: Option<i64>,
        paths: Vec<PathBuf>,
    },
    DownloadFile {
        folder_id: Option<i64>,
        message_id: i32,
        dest_path: PathBuf,
    },
    DeleteFile {
        folder_id: Option<i64>,
        message_id: i32,
    },
    SignOut {
        session_path: PathBuf,
        clear_keyring: bool,
    },
}

/// Events sent back from the MTProto worker thread to GPUI UI.
#[derive(Clone, Debug)]
pub enum TdEvent {
    AuthChanged(TdAuthState),
    FoldersLoaded(Vec<TdFolder>),
    FilesLoaded {
        folder_id: Option<i64>,
        files: Vec<TdFile>,
    },
    TransferStatus(Option<String>),
    Error(String),
    Info(String),
}

/// Handle to the lazily-started MTProto worker thread.
pub struct TdWorkerHandle {
    tx: crossbeam::channel::Sender<TdCmd>,
    pub rx: crossbeam::channel::Receiver<TdEvent>,
}

impl TdWorkerHandle {
    /// Spawns a single dedicated thread + current-thread tokio runtime ONLY when invoked.
    pub fn spawn_lazy() -> Self {
        let (cmd_tx, cmd_rx) = crossbeam::channel::unbounded::<TdCmd>();
        let (ev_tx, ev_rx) = crossbeam::channel::unbounded::<TdEvent>();

        std::thread::Builder::new()
            .name("tm-telegram-mtproto".into())
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    let _ = ev_tx.send(TdEvent::Error("Không khởi tạo được tokio runtime.".into()));
                    return;
                };
                rt.block_on(worker_loop(cmd_rx, ev_tx));
            })
            .expect("spawn telegram mtproto worker");

        Self {
            tx: cmd_tx,
            rx: ev_rx,
        }
    }

    pub fn send(&self, cmd: TdCmd) -> Result<(), String> {
        self.tx
            .send(cmd)
            .map_err(|_| "Worker Telegram đã dừng.".to_string())
    }
}

async fn connect_client(
    api_id: i32,
    api_hash: &str,
    session_path: &Path,
) -> Result<Client, String> {
    if let Some(parent) = session_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let session = Session::load_file_or_create(session_path)
        .map_err(|e| format!("Không mở được session Telegram: {e}"))?;
    Client::connect(Config {
        session,
        api_id,
        api_hash: api_hash.to_string(),
        params: Default::default(),
    })
    .await
    .map_err(|e| format!("Lỗi kết nối Telegram MTProto: {e}"))
}

async fn resolve_target_chat(
    client: &Client,
    folder_id: Option<i64>,
) -> Result<grammers_client::types::Chat, String> {
    if let Some(fid) = folder_id.filter(|&id| id != 0) {
        let mut dialogs = client.iter_dialogs();
        while let Ok(Some(d)) = dialogs.next().await {
            if d.chat().id() == fid {
                return Ok(d.chat().clone());
            }
        }
        Err("Không tìm thấy channel.".into())
    } else {
        client
            .get_me()
            .await
            .map(grammers_client::types::Chat::User)
            .map_err(|e| format!("Không mở được Saved Messages: {e}"))
    }
}

async fn worker_loop(
    cmd_rx: crossbeam::channel::Receiver<TdCmd>,
    ev_tx: crossbeam::channel::Sender<TdEvent>,
) {
    let mut client: Option<Client> = None;
    let mut session_path_opt: Option<PathBuf> = None;
    let mut login_token: Option<LoginToken> = None;
    let mut password_token: Option<grammers_client::types::PasswordToken> = None;

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            TdCmd::ConnectExisting {
                api_id,
                api_hash,
                session_path,
            } => {
                match connect_client(api_id, &api_hash, &session_path).await {
                    Ok(c) => {
                        match c.is_authorized().await {
                            Ok(true) => {
                                let user_display = c
                                    .get_me()
                                    .await
                                    .map(|u| {
                                        u.username()
                                            .map(|un| format!("@{un}"))
                                            .unwrap_or_else(|| u.first_name().to_string())
                                    })
                                    .unwrap_or_else(|_| "Telegram User".to_string());
                                let _ = c.session().save_to_file(&session_path);
                                session_path_opt = Some(session_path);
                                client = Some(c);
                                let _ = ev_tx.send(TdEvent::AuthChanged(TdAuthState::SignedIn {
                                    user_display,
                                }));
                            }
                            Ok(false) => {
                                session_path_opt = Some(session_path);
                                client = Some(c);
                                let _ = ev_tx.send(TdEvent::AuthChanged(TdAuthState::Disconnected));
                                let _ = ev_tx.send(TdEvent::Info(
                                    "Session chưa đăng nhập. Hãy nhập SĐT và nhấn 'Gửi mã OTP'.".into(),
                                ));
                            }
                            Err(e) => {
                                let _ = ev_tx.send(TdEvent::Error(format!(
                                    "Không kiểm tra được trạng thái đăng nhập: {e}"
                                )));
                            }
                        }
                    }
                    Err(err) => {
                        let _ = ev_tx.send(TdEvent::Error(err));
                    }
                }
            }
            TdCmd::RequestCode {
                api_id,
                api_hash,
                phone,
                session_path,
            } => {
                let c = match connect_client(api_id, &api_hash, &session_path).await {
                    Ok(c) => c,
                    Err(err) => {
                        let _ = ev_tx.send(TdEvent::Error(err));
                        continue;
                    }
                };
                match c.request_login_code(&phone).await {
                    Ok(tok) => {
                        login_token = Some(tok);
                        session_path_opt = Some(session_path);
                        client = Some(c);
                        let _ = ev_tx.send(TdEvent::AuthChanged(TdAuthState::AwaitingCode {
                            phone,
                        }));
                        let _ = ev_tx.send(TdEvent::Info("Đã gửi mã OTP qua Telegram.".into()));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(TdEvent::Error(format!("Không gửi được mã OTP: {e}")));
                    }
                }
            }
            TdCmd::SubmitCode { code } => {
                let (Some(c), Some(tok)) = (client.as_ref(), login_token.take()) else {
                    let _ = ev_tx.send(TdEvent::Error("Chưa có phiên gửi mã OTP.".into()));
                    continue;
                };
                match c.sign_in(&tok, code.trim()).await {
                    Ok(user) => {
                        if let Some(sp) = &session_path_opt {
                            let _ = c.session().save_to_file(sp);
                        }
                        let user_display = user
                            .username()
                            .map(|un| format!("@{un}"))
                            .unwrap_or_else(|| user.first_name().to_string());
                        let _ = ev_tx.send(TdEvent::AuthChanged(TdAuthState::SignedIn {
                            user_display,
                        }));
                    }
                    Err(SignInError::PasswordRequired(pw_tok)) => {
                        let hint = pw_tok.hint().unwrap_or("").to_string();
                        password_token = Some(pw_tok);
                        let _ = ev_tx
                            .send(TdEvent::AuthChanged(TdAuthState::AwaitingPassword { hint }));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(TdEvent::Error(format!("Đăng nhập thất bại: {e}")));
                    }
                }
            }
            TdCmd::SubmitPassword { password } => {
                let (Some(c), Some(pw_tok)) = (client.as_ref(), password_token.take()) else {
                    let _ = ev_tx.send(TdEvent::Error("Không ở bước nhập mật khẩu 2FA.".into()));
                    continue;
                };
                match c.check_password(pw_tok, password.trim()).await {
                    Ok(user) => {
                        if let Some(sp) = &session_path_opt {
                            let _ = c.session().save_to_file(sp);
                        }
                        let user_display = user
                            .username()
                            .map(|un| format!("@{un}"))
                            .unwrap_or_else(|| user.first_name().to_string());
                        let _ = ev_tx.send(TdEvent::AuthChanged(TdAuthState::SignedIn {
                            user_display,
                        }));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(TdEvent::Error(format!("Sai mật khẩu 2FA: {e}")));
                    }
                }
            }
            TdCmd::LoadFolders => {
                let Some(c) = client.as_ref() else {
                    let _ = ev_tx.send(TdEvent::Error("Chưa kết nối Telegram.".into()));
                    continue;
                };
                let mut folders = vec![TdFolder {
                    id: 0,
                    name: "Saved Messages".to_string(),
                    is_saved_messages: true,
                }];
                let mut dialogs = c.iter_dialogs();
                let mut count = 0usize;
                while let Ok(Some(dialog)) = dialogs.next().await {
                    let chat = dialog.chat();
                    if matches!(chat, grammers_client::types::Chat::Channel(_)) {
                        folders.push(TdFolder {
                            id: chat.id(),
                            name: chat.name().to_string(),
                            is_saved_messages: false,
                        });
                        count += 1;
                        if count >= 50 {
                            break;
                        }
                    }
                }
                let _ = ev_tx.send(TdEvent::FoldersLoaded(folders));
            }
            TdCmd::LoadFiles { folder_id, limit } => {
                let Some(c) = client.as_ref() else {
                    let _ = ev_tx.send(TdEvent::Error("Chưa kết nối Telegram.".into()));
                    continue;
                };
                let target_chat = match resolve_target_chat(c, folder_id).await {
                    Ok(ch) => ch,
                    Err(err) => {
                        let _ = ev_tx.send(TdEvent::Error(err));
                        continue;
                    }
                };
                let mut files = Vec::new();
                let mut msgs = c.iter_messages(&target_chat).limit(limit.clamp(1, 100));
                while let Ok(Some(msg)) = msgs.next().await {
                    if let Some(media) = msg.media() {
                        let (name, size_bytes) = match media {
                            grammers_client::types::Media::Document(doc) => (
                                if doc.name().is_empty() {
                                    format!("document_{}", msg.id())
                                } else {
                                    doc.name().to_string()
                                },
                                doc.size().max(0) as u64,
                            ),
                            grammers_client::types::Media::Photo(photo) => (
                                format!("photo_{}.jpg", msg.id()),
                                photo.size().max(0) as u64,
                            ),
                            _ => continue,
                        };
                        files.push(TdFile {
                            id: msg.id(),
                            name,
                            size_bytes,
                        });
                    }
                }
                let _ = ev_tx.send(TdEvent::FilesLoaded { folder_id, files });
            }
            TdCmd::CreateFolder { title } => {
                let Some(c) = client.as_ref() else {
                    let _ = ev_tx.send(TdEvent::Error("Chưa kết nối Telegram.".into()));
                    continue;
                };
                let t = title.trim().to_string();
                if t.is_empty() {
                    continue;
                }
                let req = grammers_tl_types::functions::channels::CreateChannel {
                    broadcast: true,
                    megagroup: false,
                    for_import: false,
                    forum: false,
                    title: t.clone(),
                    about: "Telegram Drive Folder (TM System Manager)".to_string(),
                    geo_point: None,
                    address: None,
                    ttl_period: None,
                };
                match c.invoke(&req).await {
                    Ok(_) => {
                        let _ = ev_tx.send(TdEvent::Info(format!("Đã tạo folder '{t}'.")));
                        let mut folders = vec![TdFolder {
                            id: 0,
                            name: "Saved Messages".to_string(),
                            is_saved_messages: true,
                        }];
                        let mut dialogs = c.iter_dialogs();
                        let mut count = 0usize;
                        while let Ok(Some(dialog)) = dialogs.next().await {
                            let chat = dialog.chat();
                            if matches!(chat, grammers_client::types::Chat::Channel(_)) {
                                folders.push(TdFolder {
                                    id: chat.id(),
                                    name: chat.name().to_string(),
                                    is_saved_messages: false,
                                });
                                count += 1;
                                if count >= 50 {
                                    break;
                                }
                            }
                        }
                        let _ = ev_tx.send(TdEvent::FoldersLoaded(folders));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(TdEvent::Error(format!("Không tạo được folder: {e}")));
                    }
                }
            }
            TdCmd::UploadFiles { folder_id, paths } => {
                let Some(c) = client.as_ref() else {
                    let _ = ev_tx.send(TdEvent::Error("Chưa kết nối Telegram.".into()));
                    continue;
                };
                let target_chat = match resolve_target_chat(c, folder_id).await {
                    Ok(ch) => ch,
                    Err(err) => {
                        let _ = ev_tx.send(TdEvent::Error(err));
                        continue;
                    }
                };
                let total = paths.len();
                let mut ok = 0usize;
                let mut fail = 0usize;
                for (idx, path) in paths.into_iter().enumerate() {
                    let name = path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let meta = match std::fs::metadata(&path) {
                        Ok(m) if m.is_file() => m,
                        _ => {
                            fail += 1;
                            continue;
                        }
                    };
                    if meta.len() > 2_000_000_000 {
                        let _ = ev_tx.send(TdEvent::Error(format!(
                            "'{name}' vượt quá giới hạn 2 GB của Telegram."
                        )));
                        fail += 1;
                        continue;
                    }
                    let _ = ev_tx.send(TdEvent::TransferStatus(Some(format!(
                        "Upload {}/{total}: {name} ({})",
                        idx + 1,
                        crate::modules::windows_care::format_bytes(meta.len(), false)
                    ))));
                    match c.upload_file(&path).await {
                        Ok(uploaded) => {
                            let msg = grammers_client::InputMessage::text("").file(uploaded);
                            if c.send_message(&target_chat, msg).await.is_ok() {
                                ok += 1;
                            } else {
                                fail += 1;
                            }
                        }
                        Err(_) => {
                            fail += 1;
                        }
                    }
                }
                let _ = ev_tx.send(TdEvent::TransferStatus(None));
                let _ = ev_tx.send(TdEvent::Info(format!(
                    "Upload xong: {ok} thành công, {fail} lỗi."
                )));
                // Auto-refresh file list after uploads finish.
                let mut files = Vec::new();
                let mut msgs = c.iter_messages(&target_chat).limit(50);
                while let Ok(Some(msg)) = msgs.next().await {
                    if let Some(media) = msg.media() {
                        let (name, size_bytes) = match media {
                            grammers_client::types::Media::Document(doc) => (
                                if doc.name().is_empty() {
                                    format!("document_{}", msg.id())
                                } else {
                                    doc.name().to_string()
                                },
                                doc.size().max(0) as u64,
                            ),
                            grammers_client::types::Media::Photo(photo) => (
                                format!("photo_{}.jpg", msg.id()),
                                photo.size().max(0) as u64,
                            ),
                            _ => continue,
                        };
                        files.push(TdFile {
                            id: msg.id(),
                            name,
                            size_bytes,
                        });
                    }
                }
                let _ = ev_tx.send(TdEvent::FilesLoaded { folder_id, files });
            }
            TdCmd::DownloadFile {
                folder_id,
                message_id,
                dest_path,
            } => {
                let Some(c) = client.as_ref() else {
                    let _ = ev_tx.send(TdEvent::Error("Chưa kết nối Telegram.".into()));
                    continue;
                };
                let target_chat = match resolve_target_chat(c, folder_id).await {
                    Ok(ch) => ch,
                    Err(err) => {
                        let _ = ev_tx.send(TdEvent::Error(err));
                        continue;
                    }
                };
                let msg_opt = c
                    .get_messages_by_id(&target_chat, &[message_id])
                    .await
                    .ok()
                    .and_then(|v| v.into_iter().flatten().next());
                let Some(msg) = msg_opt else {
                    let _ = ev_tx.send(TdEvent::Error("Không tìm thấy tin nhắn tệp.".into()));
                    continue;
                };
                let Some(media) = msg.media() else {
                    let _ = ev_tx.send(TdEvent::Error("Tin nhắn không chứa media.".into()));
                    continue;
                };
                let _ = ev_tx.send(TdEvent::TransferStatus(Some(format!(
                    "Đang tải Message ID {message_id}..."
                ))));
                match c
                    .download_media(&grammers_client::types::Downloadable::Media(media), &dest_path)
                    .await
                {
                    Ok(()) => {
                        let _ = ev_tx.send(TdEvent::TransferStatus(None));
                        let _ = ev_tx.send(TdEvent::Info(format!(
                            "Đã tải xong về: {}",
                            dest_path.display()
                        )));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(TdEvent::TransferStatus(None));
                        let _ = ev_tx.send(TdEvent::Error(format!("Lỗi tải tệp: {e}")));
                    }
                }
            }
            TdCmd::DeleteFile {
                folder_id,
                message_id,
            } => {
                let Some(c) = client.as_ref() else {
                    let _ = ev_tx.send(TdEvent::Error("Chưa kết nối Telegram.".into()));
                    continue;
                };
                let target_chat = match resolve_target_chat(c, folder_id).await {
                    Ok(ch) => ch,
                    Err(err) => {
                        let _ = ev_tx.send(TdEvent::Error(err));
                        continue;
                    }
                };
                match c.delete_messages(&target_chat, &[message_id]).await {
                    Ok(_) => {
                        let _ = ev_tx.send(TdEvent::Info(format!(
                            "Đã xóa Message ID {message_id} trên Telegram."
                        )));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(TdEvent::Error(format!("Không xóa được tệp: {e}")));
                    }
                }
            }
            TdCmd::SignOut {
                session_path,
                clear_keyring,
            } => {
                if let Some(c) = client.take() {
                    let _ = c.sign_out().await;
                }
                let _ = std::fs::remove_file(&session_path);
                if clear_keyring {
                    delete_api_hash_keyring();
                }
                login_token = None;
                password_token = None;
                session_path_opt = None;
                let _ = ev_tx.send(TdEvent::AuthChanged(TdAuthState::Disconnected));
                let _ = ev_tx.send(TdEvent::Info("Đã đăng xuất Telegram Drive.".into()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_never_stores_api_hash() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cfg = TelegramDriveConfig {
            api_id: "123456".into(),
            phone: "+84901234567".into(),
        };
        cfg.save(dir.path()).expect("save");
        let raw = std::fs::read_to_string(TelegramDriveConfig::config_path(dir.path()))
            .expect("read");
        assert!(!raw.contains("api_hash"));
        assert_eq!(TelegramDriveConfig::load_or_default(Some(dir.path())), cfg);
    }
}
