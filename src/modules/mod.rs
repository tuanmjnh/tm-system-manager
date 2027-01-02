//! Module registry for TM System Manager.
//!
//! Defines stable module identifiers, metadata, categories, and health states
//! without depending on GPUI or any desktop view code.

pub mod app_manager;
pub mod data_manager;
pub mod download_manager;
pub mod license_center;
pub mod telegram_drive;
pub mod windows_care;
pub mod ytdlp;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModuleId {
    Overview,
    AppManager,
    DataManager,
    WindowsCare,
    LicenseCenter,
    TelegramDrive,
    Downloads,
    YtDlp,
    Updates,
    Resources,
    Settings,
    Components,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleCategory {
    Primary,
    Shared,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleHealth {
    /// Fully wired in the current shell.
    Ready,
    /// Registered in the shell; domain integration is scheduled for the named phase.
    Planned { phase: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleMeta {
    pub id: ModuleId,
    pub key: &'static str,
    pub nav_i18n_key: &'static str,
    pub description_i18n_key: &'static str,
    pub category: ModuleCategory,
    pub origin: &'static str,
    pub default_enabled: bool,
    pub health: ModuleHealth,
}

pub const REGISTERED_MODULES: [ModuleMeta; 12] = [
    ModuleMeta {
        id: ModuleId::Overview,
        key: "overview",
        nav_i18n_key: "nav.overview",
        description_i18n_key: "module.overview.desc",
        category: ModuleCategory::Primary,
        origin: "shell",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::AppManager,
        key: "app-manager",
        nav_i18n_key: "nav.app_manager",
        description_i18n_key: "module.app_manager.desc",
        category: ModuleCategory::Primary,
        origin: "tm-app-manager",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::DataManager,
        key: "data-manager",
        nav_i18n_key: "nav.data_manager",
        description_i18n_key: "module.data_manager.desc",
        category: ModuleCategory::Primary,
        origin: "tm-data-manager",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::LicenseCenter,
        key: "license-center",
        nav_i18n_key: "nav.license_center",
        description_i18n_key: "module.license_center.desc",
        category: ModuleCategory::Primary,
        origin: "license-inventory",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::WindowsCare,
        key: "windows-care",
        nav_i18n_key: "nav.windows_care",
        description_i18n_key: "module.windows_care.desc",
        category: ModuleCategory::Primary,
        origin: "tm-win-care",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::TelegramDrive,
        key: "telegram-drive",
        nav_i18n_key: "nav.telegram_drive",
        description_i18n_key: "module.telegram_drive.desc",
        category: ModuleCategory::Primary,
        origin: "telegram-drive",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::Downloads,
        key: "downloads",
        nav_i18n_key: "nav.downloads",
        description_i18n_key: "module.downloads.desc",
        category: ModuleCategory::Shared,
        origin: "shared-template",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::YtDlp,
        key: "yt-dlp",
        nav_i18n_key: "nav.ytdlp",
        description_i18n_key: "module.ytdlp.desc",
        category: ModuleCategory::Shared,
        origin: "yt-dlp",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::Updates,
        key: "updates",
        nav_i18n_key: "nav.updates",
        description_i18n_key: "module.updates.desc",
        category: ModuleCategory::Shared,
        origin: "shared-template",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::Resources,
        key: "resources",
        nav_i18n_key: "nav.resources",
        description_i18n_key: "module.resources.desc",
        category: ModuleCategory::Shared,
        origin: "shared-template",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::Settings,
        key: "settings",
        nav_i18n_key: "nav.settings",
        description_i18n_key: "module.settings.desc",
        category: ModuleCategory::System,
        origin: "shell",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
    ModuleMeta {
        id: ModuleId::Components,
        key: "components",
        nav_i18n_key: "nav.components",
        description_i18n_key: "module.components.desc",
        category: ModuleCategory::System,
        origin: "tm-ui-kit",
        default_enabled: true,
        health: ModuleHealth::Ready,
    },
];

pub fn module_meta(id: ModuleId) -> &'static ModuleMeta {
    REGISTERED_MODULES
        .iter()
        .find(|meta| meta.id == id)
        .expect("every ModuleId is registered in REGISTERED_MODULES")
}

pub fn find_by_key(key: &str) -> Option<&'static ModuleMeta> {
    REGISTERED_MODULES.iter().find(|meta| meta.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn module_keys_and_ids_are_unique() {
        let mut keys = HashSet::new();
        let mut ids = HashSet::new();
        for meta in REGISTERED_MODULES {
            assert!(keys.insert(meta.key), "duplicate module key: {}", meta.key);
            assert!(ids.insert(meta.id), "duplicate module id: {:?}", meta.id);
            assert!(!meta.nav_i18n_key.is_empty());
            assert!(!meta.origin.is_empty());
        }
    }

    #[test]
    fn lookup_by_id_and_key_match() {
        for meta in REGISTERED_MODULES {
            assert_eq!(module_meta(meta.id).key, meta.key);
            assert_eq!(find_by_key(meta.key).map(|m| m.id), Some(meta.id));
        }
        assert!(find_by_key("nonexistent").is_none());
    }
}
