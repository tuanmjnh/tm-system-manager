use std::time::Duration;

use gpui::{
    actions, anchored, deferred, div, linear_color_stop, linear_gradient, point, prelude::*, px,
    relative, Anchor, AnyElement, ClickEvent, ClipboardItem, Context, Entity, FocusHandle,
    Focusable, FontWeight, Hsla, MouseButton, MouseDownEvent, PathPromptOptions, Pixels, Point,
    Render, Role, ScrollHandle, SharedString, Subscription, Window, WindowAppearance,
};

use crate::components::icons::{icon, Icon};
use crate::components::input::{self, TextInput};
use crate::components::textarea::TextArea;
use crate::components::theme::Theme;
use crate::components::{
    alert, base_page, bento_grid, breadcrumb, card, carousel, code_block, color_picker,
    date_picker, dialog, empty_state, file_preview, form, grid_list, kbd, markdown, modal, popover,
    progress_ring, row_actions, select, slideover, titlebar, tooltip, tree_menu, typography,
    view_mode_toggle, widgets,
};
use crate::services::account::AccountStore;
use crate::services::resources::ResourceMonitor;
use crate::services::settings::{
    AppStyle, Channel, Language, Settings, SidebarMode, ThemeMode, UpdateProvider, ACCENT_PRESETS,
    MAX_CONCURRENT_DOWNLOADS, MIN_CONCURRENT_DOWNLOADS,
};
use crate::services::storage::{AppPaths, CleanupReport, StorageUsage};
use crate::services::update::{UpdateCheckResult, UpdateInstallResult, UpdateService};
use crate::services::updates::{UpdateManager, UpdatePhase, Version};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Danger,
}

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const TICK_MS: u64 = 500;
/// Height shared by the page status bar and the sidebar footer.
const FOOTER_HEIGHT: f32 = 33.;

const DEMO_BATCH_TITLES: [&str; 3] = ["demo.task.index", "demo.task.thumbs", "demo.task.export"];

actions!(
    app,
    [
        ShowOverview,
        ShowUpdates,
        ShowResources,
        ShowSettings,
        ShowComponents,
        Refresh,
        DismissOverlay,
        OpenCommandPalette,
    ]
);

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum ComponentPage {
    Actions,
    Forms,
    Data,
    Feedback,
    Overlays,
}

impl ComponentPage {
    fn label_key(self) -> &'static str {
        match self {
            ComponentPage::Actions => "comp.page.actions",
            ComponentPage::Forms => "comp.page.forms",
            ComponentPage::Data => "comp.page.data",
            ComponentPage::Feedback => "comp.page.feedback",
            ComponentPage::Overlays => "comp.page.overlays",
        }
    }

    fn desc_key(self) -> &'static str {
        match self {
            ComponentPage::Actions => "comp.page.actions_desc",
            ComponentPage::Forms => "comp.page.forms_desc",
            ComponentPage::Data => "comp.page.data_desc",
            ComponentPage::Feedback => "comp.page.feedback_desc",
            ComponentPage::Overlays => "comp.page.overlays_desc",
        }
    }

    fn icon(self) -> Icon {
        match self {
            ComponentPage::Actions => Icon::Palette,
            ComponentPage::Forms => Icon::Wrench,
            ComponentPage::Data => Icon::LayoutGrid,
            ComponentPage::Feedback => Icon::Info,
            ComponentPage::Overlays => Icon::PanelLeft,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTarget {
    Screen(Screen),
    #[allow(dead_code)]
    Component(ComponentPage),
}

struct NavGroup {
    title_key: &'static str,
    icon: Icon,
    items: &'static [NavTarget],
}

const NAV_GROUPS: [NavGroup; 4] = [
    NavGroup {
        title_key: "nav.group.home",
        icon: Icon::House,
        items: &[NavTarget::Screen(Screen::Overview)],
    },
    NavGroup {
        title_key: "nav.group.modules",
        icon: Icon::Package,
        items: &[
            NavTarget::Screen(Screen::AppManager),
            NavTarget::Screen(Screen::DataManager),
            NavTarget::Screen(Screen::LicenseCenter),
            NavTarget::Screen(Screen::WindowsCare),
            NavTarget::Screen(Screen::TelegramDrive),
        ],
    },
    NavGroup {
        title_key: "nav.group.workspace",
        icon: Icon::Rocket,
        items: &[
            NavTarget::Screen(Screen::YtDlp),
            NavTarget::Screen(Screen::Updates),
            NavTarget::Screen(Screen::Resources),
        ],
    },
    NavGroup {
        title_key: "nav.group.system",
        icon: Icon::Settings,
        items: &[NavTarget::Screen(Screen::Settings)],
    },
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Overview,
    AppManager,
    DataManager,
    WindowsCare,
    LicenseCenter,
    TelegramDrive,
    YtDlp,
    Updates,
    Resources,
    Settings,
    #[allow(dead_code)]
    Components,
}

impl Screen {
    const ALL: [Screen; 11] = [
        Screen::Overview,
        Screen::AppManager,
        Screen::DataManager,
        Screen::WindowsCare,
        Screen::LicenseCenter,
        Screen::TelegramDrive,
        Screen::YtDlp,
        Screen::Updates,
        Screen::Resources,
        Screen::Settings,
        Screen::Components,
    ];

    fn module_id(self) -> crate::modules::ModuleId {
        use crate::modules::ModuleId;
        match self {
            Screen::Overview => ModuleId::Overview,
            Screen::AppManager => ModuleId::AppManager,
            Screen::DataManager => ModuleId::DataManager,
            Screen::WindowsCare => ModuleId::WindowsCare,
            Screen::LicenseCenter => ModuleId::LicenseCenter,
            Screen::TelegramDrive => ModuleId::TelegramDrive,
            Screen::YtDlp => ModuleId::YtDlp,
            Screen::Updates => ModuleId::Updates,
            Screen::Resources => ModuleId::Resources,
            Screen::Settings => ModuleId::Settings,
            Screen::Components => ModuleId::Components,
        }
    }

    fn shortcut(self) -> &'static str {
        #[cfg(target_os = "macos")]
        return match self {
            Screen::Overview => "Cmd+1",
            Screen::Updates => "Cmd+3",
            Screen::Resources => "Cmd+4",
            Screen::Settings => "Cmd+5",
            _ => "",
        };
        #[cfg(not(target_os = "macos"))]
        return match self {
            Screen::Overview => "Ctrl+1",
            Screen::Updates => "Ctrl+3",
            Screen::Resources => "Ctrl+4",
            Screen::Settings => "Ctrl+5",
            _ => "",
        };
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogKind {
    CleanupStorage,
    ClearBatchFinished,
    InstallUpdate,
    CancelTask(u64),
    CancelYtDlpJob(u64),
    CancelAllYtDlp,
    ClearYtDlpFinished,
    ClearYtDlpHistory,
    InstallYtDlpTools,
    DownloadFfmpeg,
    RunPowerShell {
        command: &'static str,
        as_admin: bool,
    },
    ConfirmMongoRestoreAtlas,
    ConfirmMongoRestoreLocal,
    ConfirmMongoSyncA2L,
    ConfirmRemoveDbProfile,
    ConfirmRemoveMongoProject,
    StopAllAppProcesses,
    ClearAppProcessHistory,
    CleanWindowsTarget {
        id: &'static str,
    },
    CleanWindowsSafe,
    CleanWindowsSelected,
    RunWindowsRepair {
        id: &'static str,
    },
    ChangeWindowsService {
        name: &'static str,
        start_type: &'static str,
    },
    RunWindowsTweak {
        id: &'static str,
        revert: bool,
    },
    RunWindowsTweakPreset {
        preset: crate::modules::windows_care::TweakPreset,
    },
    ApplyWindowsServicePreset {
        recommended: bool,
    },
    RunSelectedWindowsTweaks {
        revert: bool,
    },
    CreateRestorePoint,
    InstallSelectedWinget,
    RemoveWindowsStartup,
    DeleteTelegramFile {
        message_id: i32,
    },
    ClearNotifications,
    AccountLogout,
    Demo,
    About,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DocModalKind {
    Terms,
    Security,
}

#[derive(Clone)]
struct ActiveDocModal {
    kind: DocModalKind,
    fullscreen: bool,
    scroll: ScrollHandle,
}

#[derive(Clone)]
struct ActiveDialog {
    kind: DialogKind,
    spec: dialog::DialogSpec,
    busy: bool,
    error: Option<SharedString>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AccountTab {
    Login,
    Register,
    Profile,
    Password,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlideoverKind {
    Storage,
    Demo,
    Notifications,
    Account,
    Settings,
    YtDlpTools,
    YtDlpHistory,
    AppManagerConfig,
    AppManagerProcesses,
    AppManagerHistory,
    DataManagerConfig,
    WindowsCareConfig,
    WindowsCareHistory,
    LicenseCenterConfig,
}

#[derive(Clone)]
struct AppNotification {
    title: String,
    detail: String,
    read: bool,
}

pub struct AppView {
    focus_handle: FocusHandle,
    content_scroll: ScrollHandle,
    slideover_scroll: ScrollHandle,
    slideover_scroll_kind: Option<SlideoverKind>,
    screen: Screen,
    app_manager: crate::modules::app_manager::AppManagerSnapshot,
    app_mgr_refresh_busy: bool,
    app_mgr_doctor_busy: bool,
    app_mgr_discovery: Option<crate::modules::app_manager::AppDiscoveryReport>,
    app_mgr_projects: Vec<crate::modules::app_manager::WorkspaceProject>,
    app_mgr_projects_scroll: ScrollHandle,
    app_mgr_deploy_configs: std::collections::BTreeMap<String, crate::modules::app_manager::AppDeployConfig>,
    app_mgr_ws: crate::modules::app_manager::AppManagerWorkspaceConfig,
    app_mgr_open_menu: Option<String>,
    app_mgr_menu_pos: Option<Point<Pixels>>,
    app_mgr_port_modal: Option<(String, String, crate::modules::app_manager::AppDeployConfig)>,
    app_mgr_port_input: Entity<TextInput>,
    app_mgr_deploy_busy: Option<String>,
    app_mgr_runs: Vec<crate::modules::app_manager::ProcessRunRecord>,
    app_mgr_next_run_id: u64,
    app_mgr_discovery_busy: bool,
    app_mgr_discovery_error: Option<String>,
    data_manager: crate::modules::data_manager::DataManagerSnapshot,
    data_mgr_refresh_busy: bool,
    dm_add_modal_open: bool,
    dm_backup: crate::modules::data_manager::BackupScheduleConfig,
    dm_mongo_tools: crate::modules::data_manager::MongoToolsStatus,
    dm_mongo_projects: Vec<crate::modules::data_manager::MongoProjectPair>,
    dm_mongo_busy: Option<String>,
    dm_mongo_last_log: Option<(String, std::path::PathBuf)>,
    dm_restore_target: Option<(crate::modules::data_manager::MongoProjectPair, &'static str)>,
    dm_restore_source: &'static str,
    dm_pending_atlas_restore: Option<(crate::modules::data_manager::MongoProjectPair, std::path::PathBuf)>,
    dm_pending_local_restore: Option<(crate::modules::data_manager::MongoProjectPair, std::path::PathBuf)>,
    dm_pending_sync_a2l: Option<(crate::modules::data_manager::MongoProjectPair, std::path::PathBuf)>,
    dm_pending_delete_profile: Option<String>,
    dm_pending_delete_mongo: Option<String>,
    dm_edit_profile_id: Option<String>,
    dm_edit_mongo_id: Option<String>,
    dm_mongo_mode: crate::modules::data_manager::TargetMode,
    dm_check_all_busy: bool,
    dm_probe_status: std::collections::HashMap<String, crate::modules::data_manager::ProbeStatus>,
    dm_open_menu: Option<String>,
    dm_menu_pos: Option<Point<Pixels>>,
    dm_mongo_name_input: Entity<TextInput>,
    dm_mongo_local_uri_input: Entity<TextInput>,
    dm_mongo_local_db_input: Entity<TextInput>,
    dm_mongo_atlas_uri_input: Entity<TextInput>,
    dm_mongo_atlas_db_input: Entity<TextInput>,
    dm_new_provider: crate::modules::data_manager::ProviderId,
    dm_new_env: crate::modules::data_manager::Environment,
    dm_name_input: Entity<TextInput>,
    dm_endpoint_input: Entity<TextInput>,
    dm_secret_input: Entity<TextInput>,
    windows_care: crate::modules::windows_care::WindowsCareSnapshot,
    win_care_refresh_busy: bool,
    win_care_clean_busy: bool,
    wc_open_menu: Option<&'static str>,
    wc_menu_pos: Option<Point<Pixels>>,
    wc_tab: crate::modules::windows_care::WindowsCareTab,
    wc_cleanup_group: Option<crate::modules::windows_care::CleanupGroup>,
    wc_selected_cleanup: std::collections::HashSet<&'static str>,
    wc_security: Option<crate::modules::windows_care::SecurityAuditReport>,
    wc_security_busy: bool,
    wc_repair_busy: Option<&'static str>,
    wc_repair_last_log: Option<(String, std::path::PathBuf)>,
    wc_services: Vec<crate::modules::windows_care::ServiceStatusRow>,
    wc_services_busy: bool,
    wc_tweak_busy: Option<&'static str>,
    wc_tweak_states: std::collections::HashMap<&'static str, bool>,
    wc_tweak_states_busy: bool,
    wc_pagefile: Option<Vec<crate::modules::windows_care::PagefileInfo>>,
    wc_pagefile_busy: bool,
    wc_history: Vec<crate::modules::windows_care::WcActionLog>,
    wc_selected_tweaks: std::collections::HashSet<&'static str>,
    wc_selected_winget: std::collections::HashSet<&'static str>,
    wc_restore_point_busy: bool,
    wc_winget_busy: bool,
    wc_startup: Vec<crate::modules::windows_care::StartupEntry>,
    wc_startup_busy: bool,
    wc_pending_startup_toggle: Option<(String, String, bool)>,
    wc_suspicious: Option<Vec<crate::modules::windows_care::SuspiciousItem>>,
    wc_suspicious_busy: bool,
    quick_launch_as_admin: bool,
    license_center: crate::modules::license_center::LicenseSnapshot,
    license_refresh_busy: bool,
    lic_open_menu: Option<usize>,
    lic_menu_pos: Option<Point<Pixels>>,
    license_config: crate::modules::license_center::LicenseCenterConfig,
    license_webhook_input: Entity<TextInput>,
    license_pin_input: Entity<TextInput>,
    license_sync_busy: bool,
    license_sync_status: Option<String>,
    td_config: crate::modules::telegram_drive::TelegramDriveConfig,
    td_snapshot: crate::modules::telegram_drive::TdSnapshot,
    td_worker: Option<crate::modules::telegram_drive::TdWorkerHandle>,
    td_api_id_input: Entity<TextInput>,
    td_api_hash_input: Entity<TextInput>,
    td_phone_input: Entity<TextInput>,
    td_code_input: Entity<TextInput>,
    td_password_input: Entity<TextInput>,
    td_search_input: Entity<TextInput>,
    td_new_folder_input: Entity<TextInput>,
    td_transfer_status: Option<String>,
    td_open_menu: Option<i32>,
    td_menu_pos: Option<Point<Pixels>>,
    td_busy: bool,
    paths: Option<AppPaths>,
    settings: Settings,
    detected_shells: Vec<crate::services::shell::ShellProfile>,
    settings_error: Option<String>,
    system_dark: bool,
    resources: ResourceMonitor,
    tick_count: u32,
    downloads: crate::services::download::DownloadQueue,
    tasks: std::sync::Arc<crate::services::task::TaskManager>,
    task_concurrency: usize,
    updates: crate::services::updates::UpdateManager,
    ytdlp_input: Entity<TextArea>,
    ytdlp_preview_scroll: ScrollHandle,
    ytdlp_queue_scroll: ScrollHandle,
    ytdlp_format_menu_scroll: ScrollHandle,
    ytdlp_format_menu_open: bool,
    ytdlp: crate::modules::ytdlp::YtDlpManager,
    showcase_input: Entity<TextInput>,
    showcase_email_input: Entity<TextInput>,
    showcase_accordion: Option<usize>,
    showcase_check: bool,
    showcase_radio: usize,
    showcase_page: u32,
    showcase_step: usize,
    showcase_rating: u8,
    showcase_picked_file: Option<String>,
    showcase_picked_folder: Option<String>,
    showcase_picked_files: Vec<String>,
    showcase_saved_path: Option<String>,
    update_repo_input: Entity<TextInput>,
    update_manifest_input: Entity<TextInput>,
    update_public_key_input: Entity<TextInput>,
    account: AccountStore,
    account_tab: AccountTab,
    account_error: Option<String>,
    account_login_username: Entity<TextInput>,
    account_login_password: Entity<TextInput>,
    account_reg_username: Entity<TextInput>,
    account_reg_display_name: Entity<TextInput>,
    account_reg_email: Entity<TextInput>,
    account_reg_password: Entity<TextInput>,
    account_reg_confirm: Entity<TextInput>,
    account_profile_name: Entity<TextInput>,
    account_profile_email: Entity<TextInput>,
    account_current_password: Entity<TextInput>,
    account_new_password: Entity<TextInput>,
    account_confirm_password: Entity<TextInput>,
    showcase_toggle: bool,
    showcase_tab: usize,
    storage_usage: Vec<StorageUsage>,
    cleanup_preview: Option<CleanupReport>,
    cleanup_report: Option<CleanupReport>,
    pending_notifications: Vec<(ToastKind, SharedString)>,
    notifications: Vec<AppNotification>,
    palette_open: bool,
    palette_input: Entity<TextInput>,
    context_menu: Option<Point<Pixels>>,
    title_menu: Option<Point<Pixels>>,
    window_maximized: bool,
    viewport_width: f32,
    viewport_height: f32,
    pub(crate) close_hovered: bool,
    notified_downloads: std::collections::HashSet<u64>,
    dialog: Option<ActiveDialog>,
    doc_modal: Option<ActiveDocModal>,
    slideover: Option<SlideoverKind>,
    settings_snapshot: Option<Settings>,
    popover_open: bool,
    task_menu_pos: Option<Point<Pixels>>,
    grid_demo_mode: view_mode_toggle::ViewMode,
    grid_demo_sort: Option<(&'static str, grid_list::SortDirection)>,
    grid_demo_selected: std::collections::HashSet<String>,
    grid_demo_order: Vec<&'static str>,
    tree_demo_nodes: Vec<tree_menu::TreeNode>,
    tree_demo_expanded: std::collections::HashSet<String>,
    tree_demo_selected: Option<String>,
    showcase_select_open: bool,
    showcase_select_index: usize,
    showcase_date_year: i32,
    showcase_date_month: u32,
    showcase_date_day: Option<u32>,
    showcase_color_index: usize,
    showcase_carousel_index: usize,
    showcase_file_index: usize,
    component_page: ComponentPage,
    open_rail_group: Option<usize>,
    sidebar_scroll: ScrollHandle,
    subscriptions: Vec<Subscription>,
    update_service: std::sync::Arc<UpdateService>,
    update_check_rx: Option<crossbeam::channel::Receiver<UpdateCheckResult>>,
    update_install_rx: Option<crossbeam::channel::Receiver<UpdateInstallResult>>,
    update_pending_download: Option<u64>,
    update_package_path: Option<std::path::PathBuf>,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let system_dark = is_dark(window.appearance());
        let focus_handle = cx.focus_handle();

        let (paths, paths_error) = match AppPaths::resolve() {
            Ok(paths) => (Some(paths), None),
            Err(err) => (None, Some(err)),
        };

        let lang_en = crate::services::settings::Language::default();
        let mut startup_warning = paths_error.as_ref().map(|err| {
            format!(
                "{}: {err}. {}",
                crate::i18n::t(lang_en, "app.dirs_unavailable"),
                crate::i18n::t(lang_en, "app.dirs_unavailable_hint")
            )
        });

        let mut settings = Settings::default();
        if let Some(paths) = &paths {
            let prepare_error = [
                paths.ensure_config(),
                paths.ensure_data(),
                paths.ensure_cache(),
                paths.ensure_logs(),
                paths.ensure_temp(),
            ]
            .into_iter()
            .find_map(Result::err);
            if let Some(err) = prepare_error {
                startup_warning.get_or_insert_with(|| {
                    format!(
                        "{}: {err}",
                        crate::i18n::t(lang_en, "app.dirs_prepare_failed")
                    )
                });
            }
            let (loaded, warning) = Settings::load_or_default(&paths.settings_file());
            settings = loaded;
            if let Some(warning) = warning {
                startup_warning.get_or_insert(warning);
            }
        }

        let theme = Theme::for_mode(settings.theme, system_dark);
        let showcase_input = cx.new(|cx| TextInput::new("Type here to test the input", theme, cx));
        let showcase_email_input = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "account.placeholder.email"),
                theme,
                cx,
            )
        });
        let ytdlp_placeholder = crate::i18n::t(settings.language, "ytdlp.placeholder");
        let ytdlp_input = cx.new(|cx| TextArea::new(ytdlp_placeholder, theme, 68., 160., cx));
        let ytdlp_out = paths
            .as_ref()
            .map(|p| p.downloads.join("yt-dlp"))
            .unwrap_or_else(|| std::path::PathBuf::from("downloads/yt-dlp"));
        let ytdlp_data_dir = paths.as_ref().map(|p| p.data.clone());
        let ytdlp = crate::modules::ytdlp::YtDlpManager::new(ytdlp_out, ytdlp_data_dir);
        let palette_placeholder = crate::i18n::t(settings.language, "search.placeholder");
        let palette_input = cx.new(|cx| TextInput::new(palette_placeholder, theme, cx));
        let repo_placeholder = crate::i18n::t(settings.language, "updates.repo_placeholder");
        let manifest_placeholder =
            crate::i18n::t(settings.language, "updates.manifest_url_placeholder");
        let key_placeholder = crate::i18n::t(settings.language, "updates.trusted_key_placeholder");
        let update_repo_input = cx.new(|cx| TextInput::new(repo_placeholder, theme, cx));
        update_repo_input.update(cx, |input, cx| {
            input.set_content(&settings.github_repo, window, cx);
        });
        let update_manifest_input = cx.new(|cx| TextInput::new(manifest_placeholder, theme, cx));
        update_manifest_input.update(cx, |input, cx| {
            input.set_content(&settings.manifest_url, window, cx);
        });
        let update_public_key_input = cx.new(|cx| TextInput::new(key_placeholder, theme, cx));
        update_public_key_input.update(cx, |input, cx| {
            input.set_content(&settings.trusted_public_key, window, cx);
        });
        let account = match &paths {
            Some(paths) => AccountStore::load(paths),
            None => AccountStore::unavailable(),
        };
        let account_tab = if account.account().is_none() {
            AccountTab::Register
        } else {
            AccountTab::Login
        };
        let account_login_username = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "account.placeholder.username"),
                theme,
                cx,
            )
        });
        let account_login_password = cx.new(|cx| {
            let mut input = TextInput::new("", theme, cx);
            input.set_masked(true, cx);
            input
        });
        let account_reg_username = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "account.placeholder.username"),
                theme,
                cx,
            )
        });
        let account_reg_display_name = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "account.placeholder.name"),
                theme,
                cx,
            )
        });
        let account_reg_email = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "account.placeholder.email"),
                theme,
                cx,
            )
        });
        let account_reg_password = cx.new(|cx| {
            let mut input = TextInput::new("", theme, cx);
            input.set_masked(true, cx);
            input
        });
        let account_reg_confirm = cx.new(|cx| {
            let mut input = TextInput::new("", theme, cx);
            input.set_masked(true, cx);
            input
        });
        let account_profile_name = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "account.placeholder.name"),
                theme,
                cx,
            )
        });
        let account_profile_email = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "account.placeholder.email"),
                theme,
                cx,
            )
        });
        let account_current_password = cx.new(|cx| {
            let mut input = TextInput::new("", theme, cx);
            input.set_masked(true, cx);
            input
        });
        let account_new_password = cx.new(|cx| {
            let mut input = TextInput::new("", theme, cx);
            input.set_masked(true, cx);
            input
        });
        let account_confirm_password = cx.new(|cx| {
            let mut input = TextInput::new("", theme, cx);
            input.set_masked(true, cx);
            input
        });
        let (profile_name_value, profile_email_value) = account
            .account()
            .map(|a| (a.display_name.clone(), a.email.clone()))
            .unwrap_or_default();
        account_profile_name.update(cx, |input, cx| {
            input.set_content(&profile_name_value, window, cx);
        });
        account_profile_email.update(cx, |input, cx| {
            input.set_content(&profile_email_value, window, cx);
        });
        let storage_usage = paths
            .as_ref()
            .map(AppPaths::storage_usage)
            .unwrap_or_default();

        let mut resources = ResourceMonitor::with_default_capacity();
        resources.collect_sample();

        let update_service = UpdateService::new();
        let update_check_rx = Some(update_service.subscribe());
        let license_config = crate::modules::license_center::LicenseCenterConfig::load(
            paths.as_ref().map(|p| p.data.as_path()),
        );
        let license_webhook_input = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "license.sync.placeholder"),
                theme,
                cx,
            )
        });
        license_webhook_input.update(cx, |input, cx| {
            input.set_content(&license_config.webhook_url, window, cx);
        });
        let license_pin_input = cx.new(|cx| {
            let mut input = TextInput::new("Apps Script PIN (TM_PIN)", theme, cx);
            input.set_masked(true, cx);
            input
        });
        let td_config = crate::modules::telegram_drive::TelegramDriveConfig::load_or_default(
            paths.as_ref().map(|p| p.data.as_path()),
        );
        let td_snapshot = crate::modules::telegram_drive::TdSnapshot::default();
        let td_api_id_input = cx.new(|cx| TextInput::new("API ID (từ my.telegram.org)", theme, cx));
        td_api_id_input.update(cx, |input, cx| {
            input.set_content(&td_config.api_id, window, cx);
        });
        let td_api_hash_input = cx.new(|cx| {
            let mut input = TextInput::new("API Hash (lưu trong Windows Credential Manager)", theme, cx);
            input.set_masked(true, cx);
            input
        });
        let td_phone_input = cx.new(|cx| TextInput::new("Số điện thoại (+84...)", theme, cx));
        td_phone_input.update(cx, |input, cx| {
            input.set_content(&td_config.phone, window, cx);
        });
        let td_code_input = cx.new(|cx| TextInput::new("Mã OTP Telegram", theme, cx));
        let td_password_input = cx.new(|cx| {
            let mut input = TextInput::new("Mật khẩu 2FA (nếu có)", theme, cx);
            input.set_masked(true, cx);
            input
        });
        let td_search_input = cx.new(|cx| {
            TextInput::new("Lọc nhanh tên tệp trong thư mục...", theme, cx)
        });
        let td_new_folder_input = cx.new(|cx| {
            TextInput::new("Tên folder (channel riêng tư) mới...", theme, cx)
        });

        let dm_name_input = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "data_mgr.profile_name"),
                theme,
                cx,
            )
        });
        let dm_endpoint_input = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "data_mgr.profile_endpoint"),
                theme,
                cx,
            )
        });
        let dm_secret_input = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "data_mgr.profile_secret_ref"),
                theme,
                cx,
            )
        });
        let dm_mongo_name_input = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "data_mgr.mongo_project_name"),
                theme,
                cx,
            )
        });
        let dm_mongo_local_uri_input = cx.new(|cx| {
            let mut i = TextInput::new(
                crate::i18n::t(settings.language, "data_mgr.mongo_local_uri"),
                theme,
                cx,
            );
            i.set_content("mongodb://127.0.0.1:27017", window, cx);
            i
        });
        let dm_mongo_local_db_input = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "data_mgr.mongo_local_db"),
                theme,
                cx,
            )
        });
        let dm_mongo_atlas_uri_input = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "data_mgr.mongo_atlas_uri"),
                theme,
                cx,
            )
        });
        let dm_mongo_atlas_db_input = cx.new(|cx| {
            TextInput::new(
                crate::i18n::t(settings.language, "data_mgr.mongo_atlas_db"),
                theme,
                cx,
            )
        });
        let initial_dm_profiles = crate::modules::data_manager::load_profiles(
            paths.as_ref().map(|p| p.data.as_path()),
        );
        let dm_backup = crate::modules::data_manager::BackupScheduleConfig::load(
            paths.as_ref().map(|p| p.data.as_path()),
        );
        let dm_mongo_projects = crate::modules::data_manager::load_mongo_projects(
            paths.as_ref().map(|p| p.data.as_path()),
        );
        let app_mgr_deploy_configs = crate::modules::app_manager::load_deploy_configs(
            paths.as_ref().map(|p| p.data.as_path()),
        );
        let app_mgr_ws = crate::modules::app_manager::AppManagerWorkspaceConfig::load(
            paths.as_ref().map(|p| p.data.as_path()),
        );
        let app_mgr_port_input = cx.new(|cx| TextInput::new("3000", theme, cx));

        let update_install_rx = Some(update_service.subscribe_install());

        let window_maximized = window.is_maximized();
        let viewport_width = window.viewport_size().width.as_f32();
        let viewport_height = window.viewport_size().height.as_f32();
        let mut view = Self {
            focus_handle: focus_handle.clone(),
            content_scroll: ScrollHandle::new(),
            slideover_scroll: ScrollHandle::new(),
            slideover_scroll_kind: None,
            screen: Screen::Overview,
            app_manager: crate::modules::app_manager::AppManagerSnapshot::default(),
            app_mgr_refresh_busy: false,
            app_mgr_doctor_busy: false,
            app_mgr_discovery: None,
            app_mgr_projects: Vec::new(),
            app_mgr_projects_scroll: ScrollHandle::new(),
            app_mgr_deploy_configs,
            app_mgr_ws,
            app_mgr_open_menu: None,
            app_mgr_menu_pos: None,
            app_mgr_port_modal: None,
            app_mgr_port_input,
            app_mgr_deploy_busy: None,
            app_mgr_runs: Vec::new(),
            app_mgr_next_run_id: 1,
            app_mgr_discovery_busy: false,
            app_mgr_discovery_error: None,
            data_manager: crate::modules::data_manager::DataManagerSnapshot {
                profiles: initial_dm_profiles,
                ..Default::default()
            },
            data_mgr_refresh_busy: false,
            dm_add_modal_open: false,
            dm_backup,
            dm_mongo_tools: crate::modules::data_manager::MongoToolsStatus::default(),
            dm_mongo_projects,
            dm_mongo_busy: None,
            dm_mongo_last_log: None,
            dm_restore_target: None,
            dm_restore_source: "Atlas",
            dm_pending_atlas_restore: None,
            dm_pending_local_restore: None,
            dm_pending_sync_a2l: None,
            dm_pending_delete_profile: None,
            dm_pending_delete_mongo: None,
            dm_edit_profile_id: None,
            dm_edit_mongo_id: None,
            dm_mongo_mode: crate::modules::data_manager::TargetMode::Both,
            dm_check_all_busy: false,
            dm_probe_status: std::collections::HashMap::new(),
            dm_open_menu: None,
            dm_menu_pos: None,
            dm_mongo_name_input,
            dm_mongo_local_uri_input,
            dm_mongo_local_db_input,
            dm_mongo_atlas_uri_input,
            dm_mongo_atlas_db_input,
            dm_new_provider: crate::modules::data_manager::ProviderId::Postgresql,
            dm_new_env: crate::modules::data_manager::Environment::Local,
            dm_name_input,
            dm_endpoint_input,
            dm_secret_input,
            windows_care: crate::modules::windows_care::WindowsCareSnapshot::default(),
            win_care_refresh_busy: false,
            win_care_clean_busy: false,
            wc_open_menu: None,
            wc_menu_pos: None,
            wc_tab: crate::modules::windows_care::WindowsCareTab::Cleanup,
            wc_cleanup_group: None,
            wc_selected_cleanup: std::collections::HashSet::new(),
            wc_security: None,
            wc_security_busy: false,
            wc_repair_busy: None,
            wc_repair_last_log: None,
            wc_services: Vec::new(),
            wc_services_busy: false,
            wc_tweak_busy: None,
            wc_tweak_states: std::collections::HashMap::new(),
            wc_tweak_states_busy: false,
            wc_pagefile: None,
            wc_pagefile_busy: false,
            wc_history: Vec::new(),
            wc_selected_tweaks: std::collections::HashSet::new(),
            wc_selected_winget: std::collections::HashSet::new(),
            wc_restore_point_busy: false,
            wc_winget_busy: false,
            wc_startup: Vec::new(),
            wc_startup_busy: false,
            wc_pending_startup_toggle: None,
            wc_suspicious: None,
            wc_suspicious_busy: false,
            quick_launch_as_admin: settings.quick_launch_as_admin,
            license_center: crate::modules::license_center::LicenseSnapshot::default(),
            license_refresh_busy: false,
            lic_open_menu: None,
            lic_menu_pos: None,
            license_config,
            license_webhook_input,
            license_pin_input,
            license_sync_busy: false,
            license_sync_status: None,
            td_config,
            td_snapshot,
            td_worker: None,
            td_api_id_input,
            td_api_hash_input,
            td_phone_input,
            td_code_input,
            td_password_input,
            td_search_input,
            td_new_folder_input,
            td_transfer_status: None,
            td_open_menu: None,
            td_menu_pos: None,
            td_busy: false,
            paths,
            settings: settings.clone(),
            detected_shells: Vec::new(),
            settings_error: None,
            system_dark,
            resources,
            tick_count: 0,
            downloads: crate::services::download::DownloadQueue::default(),
            task_concurrency: settings.max_concurrent_downloads as usize,
            tasks: crate::services::task::TaskManager::new(
                settings.max_concurrent_downloads as usize,
            ),
            updates: crate::services::updates::UpdateManager::new(
                crate::services::updates::Version::parse(APP_VERSION).unwrap_or(
                    crate::services::updates::Version {
                        major: 0,
                        minor: 1,
                        patch: 0,
                        prerelease: None,
                    },
                ),
                settings.channel.clone(),
            ),
            ytdlp_input: ytdlp_input.clone(),
            ytdlp_preview_scroll: ScrollHandle::new(),
            ytdlp_queue_scroll: ScrollHandle::new(),
            ytdlp_format_menu_scroll: ScrollHandle::new(),
            ytdlp_format_menu_open: false,
            ytdlp,
            showcase_input: showcase_input.clone(),
            showcase_email_input: showcase_email_input.clone(),
            showcase_accordion: Some(0),
            showcase_check: false,
            showcase_radio: 0,
            showcase_page: 1,
            showcase_step: 0,
            showcase_rating: 3,
            showcase_picked_file: None,
            showcase_picked_folder: None,
            showcase_picked_files: Vec::new(),
            showcase_saved_path: None,
            update_repo_input: update_repo_input.clone(),
            update_manifest_input: update_manifest_input.clone(),
            update_public_key_input: update_public_key_input.clone(),
            account,
            account_tab,
            account_error: None,
            account_login_username,
            account_login_password,
            account_reg_username,
            account_reg_display_name,
            account_reg_email,
            account_reg_password,
            account_reg_confirm,
            account_profile_name,
            account_profile_email,
            account_current_password,
            account_new_password,
            account_confirm_password,
            showcase_toggle: false,
            showcase_tab: 0,
            storage_usage,
            cleanup_preview: None,
            cleanup_report: None,
            pending_notifications: Vec::new(),
            notifications: vec![
                AppNotification {
                    title: crate::i18n::t(lang_en, "notif.update_available").to_string(),
                    detail: crate::i18n::t(lang_en, "notif.update_available_detail").to_string(),
                    read: false,
                },
                AppNotification {
                    title: crate::i18n::t(lang_en, "notif.download_completed").to_string(),
                    detail: crate::i18n::t(lang_en, "notif.download_completed_detail")
                        .replace("{name}", "example.zip"),
                    read: false,
                },
                AppNotification {
                    title: crate::i18n::t(lang_en, "notif.settings_saved").to_string(),
                    detail: crate::i18n::t(lang_en, "toast.settings_saved_detail").to_string(),
                    read: false,
                },
            ],
            notified_downloads: std::collections::HashSet::new(),
            palette_open: false,
            palette_input: palette_input.clone(),
            context_menu: None,
            title_menu: None,
            window_maximized,
            viewport_width,
            viewport_height,
            close_hovered: false,
            dialog: None,
            doc_modal: None,
            slideover: None,
            settings_snapshot: None,
            popover_open: false,
            task_menu_pos: None,
            grid_demo_mode: view_mode_toggle::ViewMode::List,
            grid_demo_sort: None,
            grid_demo_selected: std::collections::HashSet::new(),
            grid_demo_order: vec!["doc-1", "doc-2", "pkg-1", "pkg-2", "log-1"],
            tree_demo_nodes: vec![
                tree_menu::TreeNode::new("src", "src")
                    .icon(Icon::FolderOpen)
                    .children(vec![
                        tree_menu::TreeNode::new("components", "components")
                            .icon(Icon::Blocks)
                            .children(vec![
                                tree_menu::TreeNode::new("grid-list", "grid_list.rs")
                                    .icon(Icon::FileText),
                                tree_menu::TreeNode::new("tree-menu", "tree_menu.rs")
                                    .icon(Icon::FileText),
                                tree_menu::TreeNode::new("modal", "modal.rs").icon(Icon::FileText),
                            ]),
                        tree_menu::TreeNode::new("app", "app.rs").icon(Icon::FileText),
                    ]),
                tree_menu::TreeNode::new("docs", "docs")
                    .icon(Icon::Book)
                    .children(vec![
                        tree_menu::TreeNode::new("terms", "TERMS.md").icon(Icon::FileText),
                        tree_menu::TreeNode::new("security", "SECURITY.md").icon(Icon::Shield),
                    ]),
            ],
            tree_demo_expanded: ["src", "components", "docs"]
                .into_iter()
                .map(String::from)
                .collect(),
            tree_demo_selected: Some("grid-list".to_string()),
            showcase_select_open: false,
            showcase_select_index: 0,
            showcase_date_year: 2026,
            showcase_date_month: 12,
            showcase_date_day: Some(22),
            showcase_color_index: 0,
            showcase_carousel_index: 0,
            showcase_file_index: 0,
            component_page: ComponentPage::Data,
            open_rail_group: None,
            sidebar_scroll: ScrollHandle::new(),
            subscriptions: Vec::new(),
            update_service,
            update_check_rx,
            update_install_rx,
            update_pending_download: None,
            update_package_path: None,
        };

        view.subscriptions
            .push(cx.observe(&showcase_input, |_this, _input, cx| cx.notify()));
        view.subscriptions
            .push(cx.observe(&showcase_email_input, |_this, _input, cx| cx.notify()));
        view.subscriptions
            .push(cx.observe(&palette_input, |_this, _input, cx| cx.notify()));
        view.subscriptions
            .push(cx.observe(&update_repo_input, |this, input, cx| {
                let value = input.read(cx).content().to_string();
                if this.settings.github_repo != value {
                    this.settings.github_repo = value;
                    this.persist_settings();
                    cx.notify();
                }
            }));
        view.subscriptions
            .push(cx.observe(&update_manifest_input, |this, input, cx| {
                let value = input.read(cx).content().to_string();
                if this.settings.manifest_url != value {
                    this.settings.manifest_url = value;
                    this.persist_settings();
                    cx.notify();
                }
            }));
        view.subscriptions
            .push(cx.observe(&update_public_key_input, |this, input, cx| {
                let value = input.read(cx).content().to_string();
                if this.settings.trusted_public_key != value {
                    this.settings.trusted_public_key = value;
                    this.persist_settings();
                    cx.notify();
                }
            }));
        let state_paths = view.paths.clone();
        view.subscriptions
            .push(cx.observe_window_bounds(window, move |this, window, cx| {
                if let Some(paths) = &state_paths {
                    crate::services::window_state::WindowState::save_for_window(window, paths);
                }
                let maximized = window.is_maximized();
                let width = window.viewport_size().width.as_f32();
                let height = window.viewport_size().height.as_f32();
                let mut changed = false;
                if (this.viewport_height - height).abs() > 0.5 {
                    this.viewport_height = height;
                    changed = true;
                }
                if (this.viewport_width - width).abs() > 0.5 {
                    let was_compact = this.is_compact();
                    this.viewport_width = width;
                    if was_compact != this.is_compact() {
                        this.open_rail_group = None;
                    }
                    changed = true;
                }
                if this.window_maximized != maximized {
                    this.window_maximized = maximized;
                    changed = true;
                }
                if changed {
                    cx.notify();
                }
            }));
        if let Some(close_paths) = view.paths.clone() {
            window.on_window_should_close(cx, move |window, _cx| {
                crate::services::window_state::WindowState::save_for_window(window, &close_paths);
                true
            });
        }
        view.subscriptions
            .push(cx.observe_window_appearance(window, |this, window, cx| {
                let system_dark = is_dark(window.appearance());
                if this.system_dark != system_dark {
                    this.system_dark = system_dark;
                    this.sync_input_theme(cx);
                    cx.notify();
                }
            }));

        // Mirror the saved app theme into the gpui-kit global theme before the
        // first frame so kit controls (ghost icons, buttons, switches) match it.
        view.sync_input_theme(cx);

        if let Some(warning) = startup_warning {
            view.push_toast(ToastKind::Warning, warning);
        }

        window.focus(&focus_handle, cx);
        let ws_root_scan = view.app_mgr_ws.workspace_root.clone();
        let data_dir_procs = view.paths.as_ref().map(|p| p.data.clone());
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    let projects = if !ws_root_scan.trim().is_empty() {
                        crate::modules::app_manager::discover_workspace(std::path::Path::new(
                            &ws_root_scan,
                        ))
                        .unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let alive_procs =
                        crate::modules::app_manager::load_alive_procs(data_dir_procs.as_deref());
                    (
                        crate::modules::app_manager::AppManagerSnapshot::load_native(),
                        crate::modules::data_manager::DataManagerSnapshot::load_native(),
                        crate::modules::windows_care::WindowsCareSnapshot::load_native(),
                        crate::modules::license_center::LicenseSnapshot::load_native(),
                        projects,
                        crate::modules::data_manager::detect_mongo_tools(),
                        crate::services::shell::detect_shells(),
                        alive_procs,
                    )
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.app_manager = loaded.0;
                let prev_profiles = view.data_manager.profiles.clone();
                view.data_manager = loaded.1;
                if view.data_manager.profiles.is_empty() && !prev_profiles.is_empty() {
                    view.data_manager.profiles = prev_profiles;
                }
                view.windows_care = loaded.2;
                view.license_center = loaded.3;
                if !loaded.4.is_empty() {
                    view.app_mgr_projects = loaded.4;
                }
                view.dm_mongo_tools = loaded.5;
                view.detected_shells = loaded.6;
                if !loaded.7.is_empty() {
                    let max_id = loaded.7.iter().map(|r| r.id).max().unwrap_or(0);
                    view.app_mgr_next_run_id = view.app_mgr_next_run_id.max(max_id + 1);
                    view.app_mgr_runs = loaded.7;
                }
                cx.notify();
            });
        })
        .detach();

        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(TICK_MS))
                .await;
            if this
                .update(cx, |view, cx| {
                    view.on_tick();
                    cx.notify();
                })
                .is_err()
            {
                break;
            }
        })
        .detach();

        view
    }

    fn on_tick(&mut self) {
        let lang = self.settings.language;
        let tick = |key: &'static str| crate::i18n::t(lang, key);
        self.tick_count = self.tick_count.wrapping_add(1);
        let _ = self.tasks.drain_events();
        self.downloads.tick();
        self.updates.tick();
        if let Some(worker) = &self.td_worker {
            let mut events = Vec::new();
            while let Ok(ev) = worker.rx.try_recv() {
                events.push(ev);
            }
            for ev in events {
                match ev {
                    crate::modules::telegram_drive::TdEvent::AuthChanged(st) => {
                        self.td_busy = false;
                        self.td_snapshot.last_error = None;
                        let signed_in = matches!(
                            st,
                            crate::modules::telegram_drive::TdAuthState::SignedIn { .. }
                        );
                        self.td_snapshot.auth_state = st;
                        if signed_in {
                            let _ = worker.send(crate::modules::telegram_drive::TdCmd::LoadFolders);
                        } else {
                            self.td_snapshot.folders.clear();
                            self.td_snapshot.files.clear();
                            self.td_snapshot.selected_folder_id = None;
                        }
                    }
                    crate::modules::telegram_drive::TdEvent::FoldersLoaded(folders) => {
                        self.td_busy = false;
                        self.td_snapshot.folders = folders;
                        if self.td_snapshot.selected_folder_id.is_none() {
                            self.td_snapshot.selected_folder_id = Some(0);
                            let _ = worker.send(crate::modules::telegram_drive::TdCmd::LoadFiles {
                                folder_id: Some(0),
                                limit: 50,
                            });
                        }
                    }
                    crate::modules::telegram_drive::TdEvent::FilesLoaded { folder_id, files } => {
                        self.td_busy = false;
                        self.td_snapshot.selected_folder_id = folder_id;
                        self.td_snapshot.files = files;
                    }
                    crate::modules::telegram_drive::TdEvent::TransferStatus(status) => {
                        self.td_transfer_status = status;
                    }
                    crate::modules::telegram_drive::TdEvent::Error(err) => {
                        self.td_busy = false;
                        self.td_snapshot.last_error = Some(err);
                    }
                    crate::modules::telegram_drive::TdEvent::Info(msg) => {
                        self.td_busy = false;
                        self.td_snapshot.last_error = Some(msg);
                    }
                }
            }
        }
        let check_results: Vec<_> = if let Some(rx) = &self.update_check_rx {
            let mut out = Vec::new();
            while let Ok(result) = rx.try_recv() {
                out.push(result);
            }
            out
        } else {
            Vec::new()
        };
        for result in check_results {
            match &result.outcome {
                Ok(decision) => match decision {
                    crate::services::update::UpdateDecision::Available { .. } => {
                        self.push_notification(
                            tick("notif.update_available"),
                            tick("notif.update_available_detail"),
                        );
                    }
                    crate::services::update::UpdateDecision::UpToDate { .. } => {}
                },
                Err(err) => {
                    self.push_notification(tick("notif.update_check_failed"), err.clone());
                }
            }
            self.updates.apply_check_result(result.outcome);
        }

        let install_results: Vec<_> = if let Some(rx) = &self.update_install_rx {
            let mut out = Vec::new();
            while let Ok(result) = rx.try_recv() {
                out.push(result);
            }
            out
        } else {
            Vec::new()
        };
        for result in install_results {
            match &result.outcome {
                Ok(()) => self.push_notification(
                    tick("notif.update_installed"),
                    tick("notif.update_installed_detail"),
                ),
                Err(err) => self.push_notification(tick("notif.update_failed"), err.clone()),
            }
            self.updates.apply_install_result(result.outcome);
        }
        use crate::services::download::DownloadStatus;
        let terminal_jobs: Vec<_> = self
            .downloads
            .jobs()
            .into_iter()
            .filter(|job| {
                job.status == DownloadStatus::Completed || job.status == DownloadStatus::Failed
            })
            .collect();
        for job in terminal_jobs {
            if self.notified_downloads.contains(&job.id) {
                continue;
            }
            self.notified_downloads.insert(job.id);
            if job.status == DownloadStatus::Completed {
                self.push_notification(
                    tick("notif.download_done"),
                    tick("notif.download_completed_detail").replace("{name}", &job.filename),
                );
            } else {
                self.push_notification(
                    tick("notif.download_failed"),
                    job.error.clone().unwrap_or_else(|| job.filename.clone()),
                );
            }
        }

        if let Some(id) = self.update_pending_download {
            let records = self.downloads.manager().snapshot();
            if let Some(record) = records.iter().find(|r| r.id == id) {
                use crate::services::download_backend::DownloadState;
                match record.state {
                    DownloadState::Completed => {
                        self.update_package_path = Some(record.final_path());
                        self.update_pending_download = None;
                        self.updates.finish_download();
                        self.push_toast(
                            ToastKind::Info,
                            tick("notif.update_package_downloaded").to_string(),
                        );
                    }
                    DownloadState::Failed => {
                        self.update_pending_download = None;
                        self.updates
                            .fail_download(record.error.clone().unwrap_or_default());
                    }
                    _ => {
                        if let Some(progress) = record.progress_fraction() {
                            self.updates.set_progress(progress);
                        }
                    }
                }
            }
        }
        if self.settings.auto_download_updates
            && self.updates.phase() == UpdatePhase::UpdateAvailable
        {
            let _ = self.updates.start_download();
        }
        if self.tick_count.is_multiple_of(2) {
            self.resources.collect_sample();
        }
    }

    fn theme(&self) -> Theme {
        Theme::for_mode(self.settings.theme, self.system_dark)
            .with_style(self.settings.style)
            .with_accent(&self.settings.accent_color)
            .with_radius(self.settings.border_radius as f32)
            .with_opacity(self.settings.ui_opacity as f32 / 100.)
    }

    /// Narrower than this, the expanded sidebar collapses to its icon rail.
    const COMPACT_WIDTH: f32 = 1120.;

    fn is_compact(&self) -> bool {
        self.viewport_width > 0. && self.viewport_width < Self::COMPACT_WIDTH
    }

    fn content_padding(&self) -> f32 {
        if self.viewport_width > 0. && self.viewport_width < 900. {
            14.
        } else if self.is_compact() {
            18.
        } else {
            24.
        }
    }

    /// Sidebar mode actually drawn at the current window width. An Expanded
    /// sidebar falls back to the icon rail on compact windows.
    fn visible_sidebar_mode(&self) -> SidebarMode {
        match self.settings.sidebar_mode {
            SidebarMode::Expanded if self.is_compact() => SidebarMode::Rail,
            mode => mode,
        }
    }

    fn sync_input_theme(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme();
        crate::components::theme::sync_kit(&theme, cx);
        let placeholder = crate::i18n::t(self.settings.language, "search.placeholder");
        self.showcase_input
            .update(cx, |input, cx| input.set_theme(theme, cx));
        self.showcase_email_input
            .update(cx, |input, cx| input.set_theme(theme, cx));
        self.palette_input.update(cx, |input, cx| {
            input.set_theme(theme, cx);
            input.set_placeholder(placeholder, cx);
        });
        let lang = self.settings.language;
        let repo_placeholder = crate::i18n::t(lang, "updates.repo_placeholder");
        let manifest_placeholder = crate::i18n::t(lang, "updates.manifest_url_placeholder");
        let key_placeholder = crate::i18n::t(lang, "updates.trusted_key_placeholder");
        self.update_repo_input.update(cx, |input, cx| {
            input.set_theme(theme, cx);
            input.set_placeholder(repo_placeholder, cx);
        });
        self.update_manifest_input.update(cx, |input, cx| {
            input.set_theme(theme, cx);
            input.set_placeholder(manifest_placeholder, cx);
        });
        self.update_public_key_input.update(cx, |input, cx| {
            input.set_theme(theme, cx);
            input.set_placeholder(key_placeholder, cx);
        });
        for input in [
            &self.account_login_username,
            &self.account_login_password,
            &self.account_reg_username,
            &self.account_reg_display_name,
            &self.account_reg_email,
            &self.account_reg_password,
            &self.account_reg_confirm,
            &self.account_profile_name,
            &self.account_profile_email,
            &self.account_current_password,
            &self.account_new_password,
            &self.account_confirm_password,
        ] {
            input.update(cx, |input, cx| input.set_theme(theme, cx));
        }
    }

    fn push_toast(&mut self, kind: ToastKind, message: impl Into<SharedString>) {
        self.pending_notifications.push((kind, message.into()));
    }

    fn push_notification(&mut self, title: impl Into<String>, detail: impl Into<String>) {
        self.notifications.insert(
            0,
            AppNotification {
                title: title.into(),
                detail: detail.into(),
                read: false,
            },
        );
    }

    fn clear_notifications(&mut self) {
        self.notifications.clear();
    }

    fn unread_notification_count(&self) -> usize {
        self.notifications.iter().filter(|n| !n.read).count()
    }

    fn mark_all_notifications_read(&mut self) {
        for notification in &mut self.notifications {
            notification.read = true;
        }
    }

    fn persist_settings(&mut self) {
        let lang = self.settings.language;
        let settings_path = self.paths.as_ref().map(|paths| paths.settings_file());
        let Some(settings_path) = settings_path else {
            self.settings_error =
                Some(crate::i18n::t(lang, "toast.settings_cannot_save").to_string());
            return;
        };
        match self.settings.save(&settings_path) {
            Ok(()) => {
                self.settings_error = None;
                self.push_notification(
                    crate::i18n::t(lang, "notif.settings_saved"),
                    crate::i18n::t(lang, "toast.settings_saved_detail"),
                );
            }
            Err(err) => {
                self.settings_error = Some(format!(
                    "{}: {err}",
                    crate::i18n::t(lang, "toast.settings_save_failed")
                ))
            }
        }
    }

    fn rescan_storage(&mut self) {
        self.storage_usage = self
            .paths
            .as_ref()
            .map(AppPaths::storage_usage)
            .unwrap_or_default();
    }

    fn go_to(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        self.popover_open = false;
        self.task_menu_pos = None;
        cx.notify();
    }

    fn close_top_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.title_menu.is_some() {
            self.title_menu = None;
            cx.notify();
            return;
        }
        if self.open_rail_group.is_some() {
            self.open_rail_group = None;
            cx.notify();
            return;
        }
        if self.context_menu.is_some() {
            self.context_menu = None;
            cx.notify();
            return;
        }
        if self.palette_open {
            self.close_command_palette(window, cx);
            return;
        }
        if self.app_mgr_open_menu.is_some() {
            self.app_mgr_open_menu = None;
            self.app_mgr_menu_pos = None;
        } else if self.app_mgr_port_modal.is_some() {
            self.app_mgr_port_modal = None;
        } else if self.dm_open_menu.is_some() {
            self.dm_open_menu = None;
            self.dm_menu_pos = None;
        } else if self.wc_open_menu.is_some() {
            self.wc_open_menu = None;
            self.wc_menu_pos = None;
        } else if self.lic_open_menu.is_some() {
            self.lic_open_menu = None;
            self.lic_menu_pos = None;
        } else if self.td_open_menu.is_some() {
            self.td_open_menu = None;
            self.td_menu_pos = None;
        } else if self.dm_restore_target.is_some() {
            self.dm_restore_target = None;
        } else if self.dm_add_modal_open {
            self.dm_add_modal_open = false;
            self.dm_edit_profile_id = None;
            self.dm_edit_mongo_id = None;
        } else if self.doc_modal.is_some() {
            self.doc_modal = None;
        } else if let Some(dialog) = &self.dialog {
            if dialog.busy {
                return;
            }
            self.dialog = None;
        } else if self.slideover.is_some() {
            self.slideover = None;
            self.settings_snapshot = None;
        } else if self.task_menu_pos.is_some() {
            self.task_menu_pos = None;
        } else if self.popover_open {
            self.popover_open = false;
        } else {
            return;
        }
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.rescan_storage();
        self.app_manager = crate::modules::app_manager::AppManagerSnapshot::load_native();
        self.data_manager =
            crate::modules::data_manager::DataManagerSnapshot::load_native_with_profiles(
                self.paths.as_ref().map(|p| p.data.as_path()),
            );
        self.windows_care = crate::modules::windows_care::WindowsCareSnapshot::load_native();
        self.license_center = crate::modules::license_center::LicenseSnapshot::load_native();
        self.push_toast(
            ToastKind::Info,
            crate::i18n::t(self.settings.language, "toast.refreshed_storage"),
        );
        cx.notify();
    }

    // ----- Batch -----

    fn queue_demo_tasks(&mut self, cx: &mut Context<Self>) {
        let base = self.tasks.snapshot().len();
        let mut queued = 0;
        let lang = self.settings.language;
        for (offset, key) in DEMO_BATCH_TITLES.iter().enumerate() {
            let title = format!("{} ({})", crate::i18n::t(lang, key), base + offset + 1);
            let work = move |_token: &crate::services::task::CancellationToken,
                             progress: &mut dyn FnMut(f32)| {
                for step in 1..=20 {
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    progress(step as f32 / 20.0);
                }
            };
            if self.tasks.enqueue(title, work).is_ok() {
                queued += 1;
            }
        }
        self.push_toast(
            ToastKind::Info,
            format!(
                "{}: {queued}.",
                crate::i18n::t(self.settings.language, "toast.queued_tasks")
            ),
        );
        cx.notify();
    }

    fn task_cancel(&mut self, id: u64, cx: &mut Context<Self>) {
        self.tasks.cancel(id);
        self.push_toast(
            ToastKind::Info,
            crate::i18n::t(self.settings.language, "toast.task_canceled").to_string(),
        );
        cx.notify();
    }

    fn task_running_count(&self) -> usize {
        self.tasks
            .snapshot()
            .iter()
            .filter(|j| matches!(j.state, crate::services::task::TaskState::Running { .. }))
            .count()
    }

    fn task_completed_count(&self) -> usize {
        self.tasks
            .snapshot()
            .iter()
            .filter(|j| matches!(j.state, crate::services::task::TaskState::Completed))
            .count()
    }

    fn task_overall_progress(&self) -> f32 {
        let jobs = self.tasks.snapshot();
        if jobs.is_empty() {
            return 0.0;
        }
        let sum: f32 = jobs.iter().map(|j| task_progress(&j.state)).sum();
        sum / jobs.len() as f32
    }

    fn open_clear_tasks_dialog(&mut self, cx: &mut Context<Self>) {
        let finished = self
            .tasks
            .snapshot()
            .iter()
            .filter(|job| {
                matches!(
                    job.state,
                    crate::services::task::TaskState::Completed
                        | crate::services::task::TaskState::Cancelled
                        | crate::services::task::TaskState::Failed(_)
                )
            })
            .count();
        let lang = self.settings.language;
        if finished == 0 {
            self.push_toast(
                ToastKind::Info,
                crate::i18n::t(lang, "toast.no_finished_tasks"),
            );
            cx.notify();
            return;
        }
        self.dialog = Some(ActiveDialog {
            kind: DialogKind::ClearBatchFinished,
            spec: dialog::DialogSpec {
                title: crate::i18n::t(lang, "dialog.clear_tasks.title").into(),
                body: crate::i18n::t(lang, "dialog.clear_tasks.body")
                    .replace("{count}", &finished.to_string())
                    .into(),
                confirm_label: crate::i18n::t(lang, "common.clear").into(),
                cancel_label: crate::i18n::t(lang, "common.cancel").into(),
                destructive: false,
            },
            busy: false,
            error: None,
        });
        cx.notify();
    }

    // ----- Updates -----

    fn start_update_check(&mut self, cx: &mut Context<Self>) {
        self.updates.begin_check();
        let settings = crate::services::settings::UpdateSettings {
            provider: self.settings.update_provider.clone(),
            channel: self.settings.channel.clone(),
            github_repo: self.settings.github_repo.clone(),
            manifest_url: self.settings.manifest_url.clone(),
            trusted_public_key: self.settings.trusted_public_key.clone(),
        };
        self.update_service
            .check_in_background(&settings, APP_VERSION, "gpui-template");
        self.push_toast(
            ToastKind::Info,
            format!(
                "{} {}.",
                crate::i18n::t(self.settings.language, "toast.checking_channel"),
                self.updates.channel().label()
            ),
        );
        cx.notify();
    }

    fn start_update_download(&mut self, cx: &mut Context<Self>) {
        if let (Some(_manifest), Some(asset)) = (
            self.updates.pending_manifest(),
            self.updates.pending_asset(),
        ) {
            if !asset.url.is_empty() {
                match self.downloads.manager().enqueue(
                    &asset.url,
                    Some(asset.sha256.clone()),
                    Some(self.downloads.manager().default_destination()),
                ) {
                    Ok(id) => {
                        self.update_pending_download = Some(id);
                        let _ = self.updates.start_download();
                        self.push_toast(
                            ToastKind::Info,
                            crate::i18n::t(self.settings.language, "toast.downloading_update"),
                        );
                        cx.notify();
                        return;
                    }
                    Err(err) => {
                        self.push_toast(ToastKind::Warning, err);
                        cx.notify();
                        return;
                    }
                }
            }
        }
        match self.updates.start_download() {
            Ok(()) => self.push_toast(
                ToastKind::Info,
                crate::i18n::t(self.settings.language, "toast.downloading_update"),
            ),
            Err(err) => self.push_toast(ToastKind::Warning, err),
        }
        cx.notify();
    }

    fn defer_update(&mut self, cx: &mut Context<Self>) {
        match self.updates.defer() {
            Ok(()) => {
                self.push_toast(
                    ToastKind::Info,
                    crate::i18n::t(self.settings.language, "toast.update_deferred"),
                );
            }
            Err(err) => self.push_toast(ToastKind::Warning, err),
        }
        cx.notify();
    }

    fn set_update_provider(&mut self, provider: UpdateProvider, cx: &mut Context<Self>) {
        if self.settings.update_provider == provider {
            return;
        }
        self.settings.update_provider = provider;
        self.persist_settings();
        cx.notify();
    }

    fn set_update_channel(&mut self, channel: Channel, cx: &mut Context<Self>) {
        match self.updates.set_channel(channel.clone()) {
            Ok(()) => {
                if self.settings.channel != channel {
                    self.settings.channel = channel.clone();
                    self.persist_settings();
                    self.push_toast(
                        ToastKind::Info,
                        format!(
                            "{} {}.",
                            crate::i18n::t(self.settings.language, "toast.channel_set"),
                            channel.label()
                        ),
                    );
                }
            }
            Err(err) => self.push_toast(ToastKind::Warning, err),
        }
        cx.notify();
    }

    fn open_install_dialog(&mut self, cx: &mut Context<Self>) {
        let lang = self.settings.language;
        let version = self
            .updates
            .release()
            .map(|release| release.version.to_string())
            .unwrap_or_else(|| crate::i18n::t(lang, "updates.package").to_string());
        self.dialog = Some(ActiveDialog {
            kind: DialogKind::InstallUpdate,
            spec: dialog::DialogSpec {
                title: crate::i18n::t(lang, "dialog.install.title").into(),
                body: crate::i18n::t(lang, "dialog.install.body")
                    .replace("{version}", &version)
                    .into(),
                confirm_label: crate::i18n::t(lang, "dialog.install.confirm").into(),
                cancel_label: crate::i18n::t(lang, "common.cancel").into(),
                destructive: false,
            },
            busy: false,
            error: None,
        });
        cx.notify();
    }

    fn begin_install(&mut self, cx: &mut Context<Self>) {
        match self.updates.begin_install() {
            Ok(()) => {
                if let (Some(manifest), Some(asset), Some(package_path)) = (
                    self.updates.pending_manifest(),
                    self.updates.pending_asset(),
                    self.update_package_path.clone(),
                ) {
                    self.update_service.install_in_background(
                        package_path,
                        manifest,
                        asset,
                        self.settings.trusted_public_key.clone(),
                    );
                    self.push_toast(
                        ToastKind::Info,
                        crate::i18n::t(self.settings.language, "toast.installing_update"),
                    );
                } else {
                    self.push_toast(
                        ToastKind::Info,
                        crate::i18n::t(self.settings.language, "toast.installing_update"),
                    );
                }
            }
            Err(err) => self.push_toast(ToastKind::Warning, err),
        }
        cx.notify();
    }

    fn reset_update_demo(&mut self, cx: &mut Context<Self>) {
        self.updates = UpdateManager::new(current_version(), self.settings.channel.clone());
        self.update_pending_download = None;
        self.update_package_path = None;
        self.push_toast(
            ToastKind::Info,
            crate::i18n::t(self.settings.language, "toast.update_reset"),
        );
        cx.notify();
    }

    // ----- Settings -----

    fn set_theme_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        if self.settings.theme == mode {
            return;
        }
        self.settings.theme = mode;
        self.sync_input_theme(cx);
        self.persist_settings();
        cx.notify();
    }

    fn set_language(&mut self, language: Language, cx: &mut Context<Self>) {
        if self.settings.language == language {
            return;
        }
        self.settings.language = language;
        self.sync_input_theme(cx);
        self.persist_settings();
        cx.notify();
    }

    fn apply_max_downloads(&mut self, value: u8, cx: &mut Context<Self>) {
        let value = value.clamp(MIN_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS);
        if self.settings.max_concurrent_downloads == value {
            return;
        }
        self.settings.max_concurrent_downloads = value;
        let max = value as usize;
        self.downloads.set_max_concurrent(max);
        self.task_concurrency = max;
        self.tasks = crate::services::task::TaskManager::new(max);
        self.persist_settings();
        cx.notify();
    }

    // ----- Storage & cleanup -----

    fn open_storage_slideover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.paths.is_none() {
            self.push_toast(
                ToastKind::Warning,
                crate::i18n::t(self.settings.language, "toast.storage_unavailable"),
            );
            cx.notify();
            return;
        }
        self.popover_open = false;
        self.cleanup_preview = None;
        self.cleanup_report = None;
        self.rescan_storage();
        self.slideover = Some(SlideoverKind::Storage);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn rescan_storage_action(&mut self, cx: &mut Context<Self>) {
        self.rescan_storage();
        let total: u64 = self.storage_usage.iter().map(|usage| usage.bytes).sum();
        self.push_toast(
            ToastKind::Info,
            format!(
                "{}: {}.",
                crate::i18n::t(self.settings.language, "toast.storage_refreshed"),
                widgets::format_bytes(total)
            ),
        );
        cx.notify();
    }

    fn preview_cleanup(&mut self, cx: &mut Context<Self>) {
        let Some(paths) = self.paths.clone() else {
            self.push_toast(
                ToastKind::Warning,
                crate::i18n::t(self.settings.language, "toast.storage_unavailable"),
            );
            cx.notify();
            return;
        };
        let preview = paths.cleanup_preview();
        let summary = format!(
            "{}: {} · {} · {}.",
            crate::i18n::t(self.settings.language, "toast.cleanup_preview"),
            preview.entries.len(),
            widgets::format_bytes(preview.total_bytes),
            preview.total_files
        );
        self.cleanup_preview = Some(preview);
        self.cleanup_report = None;
        self.push_toast(ToastKind::Info, summary);
        cx.notify();
    }

    fn request_cleanup(&mut self, cx: &mut Context<Self>) {
        let lang = self.settings.language;
        let Some(paths) = self.paths.clone() else {
            self.push_toast(
                ToastKind::Warning,
                crate::i18n::t(lang, "toast.storage_unavailable"),
            );
            cx.notify();
            return;
        };
        let preview = paths.cleanup_preview();
        if preview.entries.is_empty() {
            self.cleanup_preview = None;
            self.push_toast(
                ToastKind::Info,
                crate::i18n::t(lang, "toast.nothing_to_clean"),
            );
            cx.notify();
            return;
        }
        let names: Vec<String> = preview
            .entries
            .iter()
            .take(3)
            .map(|entry| format!("{} ({})", entry.name, widgets::format_bytes(entry.bytes)))
            .collect();
        let more = preview.entries.len().saturating_sub(names.len());
        let targets = if more > 0 {
            format!(
                "{} {}",
                names.join(", "),
                crate::i18n::t(lang, "toast.cleanup_more_items")
                    .replace("{count}", &more.to_string())
            )
        } else {
            names.join(", ")
        };
        let body = crate::i18n::t(lang, "dialog.cleanup.body")
            .replace("{items}", &preview.entries.len().to_string())
            .replace("{bytes}", &widgets::format_bytes(preview.total_bytes))
            .replace("{files}", &preview.total_files.to_string())
            .replace("{targets}", &targets);
        self.dialog = Some(ActiveDialog {
            kind: DialogKind::CleanupStorage,
            spec: dialog::DialogSpec {
                title: crate::i18n::t(lang, "dialog.cleanup.title").into(),
                body: body.into(),
                confirm_label: crate::i18n::t(lang, "dialog.cleanup.confirm").into(),
                cancel_label: crate::i18n::t(lang, "common.cancel").into(),
                destructive: true,
            },
            busy: false,
            error: None,
        });
        cx.notify();
    }

    fn open_confirm_dialog(
        &mut self,
        kind: DialogKind,
        title_key: &'static str,
        body: String,
        confirm_key: &'static str,
        destructive: bool,
        cx: &mut Context<Self>,
    ) {
        let lang = self.settings.language;
        self.dialog = Some(ActiveDialog {
            kind,
            spec: dialog::DialogSpec {
                title: crate::i18n::t(lang, title_key).into(),
                body: body.into(),
                confirm_label: crate::i18n::t(lang, confirm_key).into(),
                cancel_label: crate::i18n::t(lang, "common.cancel").into(),
                destructive,
            },
            busy: false,
            error: None,
        });
        cx.notify();
    }

    fn open_cancel_task_dialog(&mut self, id: u64, cx: &mut Context<Self>) {
        let lang = self.settings.language;
        self.open_confirm_dialog(
            DialogKind::CancelTask(id),
            "dialog.cancel_task.title",
            crate::i18n::t(lang, "dialog.cancel_task.body").to_string(),
            "dialog.cancel_task.confirm",
            true,
            cx,
        );
    }

    fn confirm_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        if dialog.busy {
            return;
        }
        match dialog.kind {
            DialogKind::CleanupStorage => {
                let lang = self.settings.language;
                let Some(paths) = self.paths.clone() else {
                    self.dialog = None;
                    self.push_toast(
                        ToastKind::Warning,
                        crate::i18n::t(lang, "toast.storage_unavailable"),
                    );
                    cx.notify();
                    return;
                };
                let report = paths.cleanup_execute();
                let message = crate::i18n::t(lang, "toast.cleanup_removed")
                    .replace("{items}", &report.removed.to_string())
                    .replace("{bytes}", &widgets::format_bytes(report.total_bytes));
                let had_errors = !report.errors.is_empty();
                self.cleanup_report = Some(report);
                self.cleanup_preview = None;
                self.rescan_storage();
                self.dialog = None;
                self.slideover = Some(SlideoverKind::Storage);
                if had_errors {
                    self.push_toast(
                        ToastKind::Warning,
                        format!(
                            "{message} {}",
                            crate::i18n::t(lang, "toast.cleanup_some_failed")
                        ),
                    );
                } else {
                    self.push_toast(ToastKind::Success, message);
                }
            }
            DialogKind::ClearBatchFinished => {
                let lang = self.settings.language;
                let removed = self.tasks.clear_finished();
                self.dialog = None;
                self.push_toast(
                    ToastKind::Info,
                    crate::i18n::t(lang, "toast.cleared_tasks")
                        .replace("{count}", &removed.to_string()),
                );
            }
            DialogKind::InstallUpdate => match self.updates.confirm_install() {
                Ok(()) => {
                    self.dialog = None;
                    self.push_toast(
                        ToastKind::Info,
                        crate::i18n::t(self.settings.language, "toast.update_prepared"),
                    );
                }
                Err(err) => {
                    if let Some(active) = &mut self.dialog {
                        active.error = Some(err.into());
                    }
                }
            },
            DialogKind::CancelTask(id) => {
                self.dialog = None;
                self.task_cancel(id, cx);
            }
            DialogKind::CancelYtDlpJob(id) => {
                self.dialog = None;
                self.ytdlp.cancel_job(id);
                cx.notify();
            }
            DialogKind::CancelAllYtDlp => {
                self.dialog = None;
                self.ytdlp.cancel_all();
                cx.notify();
            }
            DialogKind::ClearYtDlpFinished => {
                self.dialog = None;
                self.ytdlp.clear_finished();
                cx.notify();
            }
            DialogKind::ClearYtDlpHistory => {
                self.dialog = None;
                self.ytdlp.clear_history();
                cx.notify();
            }
            DialogKind::InstallYtDlpTools => {
                self.dialog = None;
                self.ytdlp.trigger_self_update();
                cx.notify();
            }
            DialogKind::DownloadFfmpeg => {
                self.dialog = None;
                self.ytdlp.trigger_ffmpeg_download();
                cx.notify();
            }
            DialogKind::RunPowerShell { command, as_admin } => {
                self.dialog = None;
                let shell = crate::services::shell::resolve_shell(
                    &self.settings.preferred_shell,
                    &self.detected_shells,
                );
                crate::services::shell::open_powershell_script(shell.as_ref(), command, as_admin);
                self.showcase_toast(
                    ToastKind::Info,
                    crate::i18n::t(self.settings.language, "quick_launch.launched"),
                    cx,
                );
            }
            DialogKind::ConfirmMongoRestoreAtlas => {
                self.dialog = None;
                if let Some((mp, backup_folder)) = self.dm_pending_atlas_restore.take() {
                    if let Some(bin) = self.dm_mongo_tools.mongorestore.clone() {
                        let id = mp.id.clone();
                        let pname = mp.project_name.clone();
                        let uri = mp.atlas_uri.clone();
                        let db = mp.atlas_db.clone();
                        let log_path = crate::modules::data_manager::mongo_log_path(
                            self.paths.as_ref().map(|p| p.data.as_path()),
                            &pname,
                            "restore-atlas",
                        );
                        self.dm_mongo_busy = Some(id);
                        self.dm_mongo_last_log =
                            Some((format!("{pname} Restore Atlas"), log_path.clone()));
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            let res = cx
                                .background_executor()
                                .spawn(async move {
                                    crate::modules::data_manager::run_mongorestore_hidden(
                                        &bin,
                                        &uri,
                                        &db,
                                        &backup_folder,
                                        &log_path,
                                    )
                                })
                                .await;
                            let _ = this.update(cx, |view, cx| {
                                view.dm_mongo_busy = None;
                                match res {
                                    Ok(()) => view.showcase_toast(
                                        ToastKind::Success,
                                        crate::i18n::t(
                                            view.settings.language,
                                            "data_mgr.mongo_restore_ok",
                                        ),
                                        cx,
                                    ),
                                    Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    }
                }
            }
            DialogKind::ConfirmMongoRestoreLocal => {
                self.dialog = None;
                if let Some((mp, backup_folder)) = self.dm_pending_local_restore.take() {
                    if let Some(bin) = self.dm_mongo_tools.mongorestore.clone() {
                        let id = mp.id.clone();
                        let pname = mp.project_name.clone();
                        let uri = mp.local_uri.clone();
                        let db = mp.local_db.clone();
                        let log_path = crate::modules::data_manager::mongo_log_path(
                            self.paths.as_ref().map(|p| p.data.as_path()),
                            &pname,
                            "restore-local",
                        );
                        self.dm_mongo_busy = Some(id);
                        self.dm_mongo_last_log =
                            Some((format!("{pname} Restore Local"), log_path.clone()));
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            let res = cx
                                .background_executor()
                                .spawn(async move {
                                    crate::modules::data_manager::run_mongorestore_hidden(
                                        &bin,
                                        &uri,
                                        &db,
                                        &backup_folder,
                                        &log_path,
                                    )
                                })
                                .await;
                            let _ = this.update(cx, |view, cx| {
                                view.dm_mongo_busy = None;
                                match res {
                                    Ok(()) => view.showcase_toast(
                                        ToastKind::Success,
                                        crate::i18n::t(
                                            view.settings.language,
                                            "data_mgr.mongo_restore_ok",
                                        ),
                                        cx,
                                    ),
                                    Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    }
                }
            }
            DialogKind::ConfirmMongoSyncA2L => {
                self.dialog = None;
                if let Some((mp, backup_root)) = self.dm_pending_sync_a2l.take() {
                    let (Some(dbin), Some(rbin)) = (
                        self.dm_mongo_tools.mongodump.clone(),
                        self.dm_mongo_tools.mongorestore.clone(),
                    ) else {
                        self.showcase_toast(
                            ToastKind::Danger,
                            crate::i18n::t(self.settings.language, "data_mgr.mongo_tools_missing"),
                            cx,
                        );
                        cx.notify();
                        return;
                    };
                    if self.dm_mongo_busy.is_some() {
                        cx.notify();
                        return;
                    }
                    let id = mp.id.clone();
                    let pname = mp.project_name.clone();
                    let a_uri = mp.atlas_uri.clone();
                    let a_db = mp.atlas_db.clone();
                    let l_uri = mp.local_uri.clone();
                    let l_db = mp.local_db.clone();
                    let out_dir = crate::modules::data_manager::mongo_backup_dir(
                        &backup_root,
                        &pname,
                        "Atlas",
                    )
                    .join(crate::modules::data_manager::backup_timestamp_folder());
                    let log_path = crate::modules::data_manager::mongo_log_path(
                        self.paths.as_ref().map(|p| p.data.as_path()),
                        &pname,
                        "sync",
                    );
                    self.dm_mongo_busy = Some(id);
                    self.dm_mongo_last_log = Some((format!("{pname} Sync"), log_path.clone()));
                    cx.notify();
                    cx.spawn(async move |this, cx| {
                        let res = cx
                            .background_executor()
                            .spawn(async move {
                                crate::modules::data_manager::run_mongodump_hidden(
                                    &dbin, &a_uri, &a_db, &out_dir, &log_path,
                                )?;
                                let db_folder = out_dir.join(&a_db);
                                crate::modules::data_manager::run_mongorestore_hidden(
                                    &rbin, &l_uri, &l_db, &db_folder, &log_path,
                                )
                            })
                            .await;
                        let _ = this.update(cx, |view, cx| {
                            view.dm_mongo_busy = None;
                            match res {
                                Ok(()) => view.showcase_toast(
                                    ToastKind::Success,
                                    crate::i18n::t(view.settings.language, "data_mgr.mongo_sync_ok"),
                                    cx,
                                ),
                                Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                            }
                            cx.notify();
                        });
                    })
                    .detach();
                }
            }
            DialogKind::ConfirmRemoveDbProfile => {
                self.dialog = None;
                if let Some(id) = self.dm_pending_delete_profile.take() {
                    if crate::modules::data_manager::remove_profile(
                        &mut self.data_manager.profiles,
                        &id,
                    ) {
                        if let Some(paths) = &self.paths {
                            let _ = crate::modules::data_manager::save_profiles(
                                &paths.data,
                                &self.data_manager.profiles,
                            );
                        }
                        self.showcase_toast(
                            ToastKind::Info,
                            crate::i18n::t(self.settings.language, "data_mgr.removed"),
                            cx,
                        );
                    }
                }
                cx.notify();
            }
            DialogKind::ConfirmRemoveMongoProject => {
                self.dialog = None;
                if let Some(id) = self.dm_pending_delete_mongo.take() {
                    self.dm_mongo_projects.retain(|p| p.id != id);
                    if let Some(paths) = &self.paths {
                        let _ = crate::modules::data_manager::save_mongo_projects(
                            &paths.data,
                            &self.dm_mongo_projects,
                        );
                    }
                    self.showcase_toast(
                        ToastKind::Info,
                        crate::i18n::t(self.settings.language, "data_mgr.mongo_deleted"),
                        cx,
                    );
                }
                cx.notify();
            }
            DialogKind::StopAllAppProcesses => {
                self.dialog = None;
                let now = crate::modules::license_center::utc_now_iso8601();
                let mut stopped = 0usize;
                let mut failed = 0usize;
                for rec in &mut self.app_mgr_runs {
                    if matches!(
                        rec.status,
                        crate::modules::app_manager::ProcessRunStatus::Running
                    ) {
                        if let Some(pid) = rec.pid {
                            match crate::modules::app_manager::kill_process_tree(pid) {
                                Ok(()) => stopped += 1,
                                Err(_) => failed += 1,
                            }
                        } else {
                            stopped += 1;
                        }
                        rec.finished_at = Some(now.clone());
                        rec.pid = None;
                        rec.status = crate::modules::app_manager::ProcessRunStatus::Success;
                    }
                }
                if let Some(p) = &self.paths {
                    crate::modules::app_manager::save_running_procs(&p.data, &self.app_mgr_runs);
                }
                if failed == 0 {
                    self.showcase_toast(
                        ToastKind::Info,
                        format!("Đã đóng {stopped} tiến trình."),
                        cx,
                    );
                } else {
                    self.showcase_toast(
                        ToastKind::Warning,
                        format!("Đã đóng {stopped} tiến trình ({failed} lỗi)."),
                        cx,
                    );
                }
                cx.notify();
            }
            DialogKind::ClearAppProcessHistory => {
                self.dialog = None;
                self.app_mgr_runs.retain(|r| {
                    matches!(
                        r.status,
                        crate::modules::app_manager::ProcessRunStatus::Running
                    )
                });
                if let Some(p) = &self.paths {
                    crate::modules::app_manager::save_running_procs(&p.data, &self.app_mgr_runs);
                }
                self.showcase_toast(ToastKind::Info, "Đã xóa lịch sử tiến trình.", cx);
                cx.notify();
            }
            DialogKind::CleanWindowsTarget { id } => {
                self.dialog = None;
                let row = self
                    .windows_care
                    .cleanup_preview
                    .iter()
                    .find(|r| r.spec.id == id);
                let Some(row) = row else {
                    self.showcase_toast(ToastKind::Danger, "Không tìm thấy mục cần dọn.", cx);
                    return;
                };
                let target_name = row.spec.name;
                let target_path = row.resolved_path.clone();
                if self.win_care_clean_busy {
                    return;
                }
                self.win_care_clean_busy = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let (res, snap) = cx
                        .background_executor()
                        .spawn(async move {
                            let r = crate::modules::windows_care::clean_target(
                                id,
                                target_path.as_deref(),
                            );
                            let s = crate::modules::windows_care::WindowsCareSnapshot::load_native();
                            (r, s)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.windows_care = snap;
                        view.win_care_clean_busy = false;
                        match res {
                            Ok(stats) => {
                                let freed = crate::modules::windows_care::format_bytes(
                                    stats.freed_bytes,
                                    false,
                                );
                                let msg = if stats.skipped > 0 {
                                    format!(
                                        "Đã dọn {target_name}: giải phóng {freed} (bỏ qua {} mục đang dùng).",
                                        stats.skipped
                                    )
                                } else {
                                    format!("Đã dọn {target_name}: giải phóng {freed}.")
                                };
                                view.showcase_toast(ToastKind::Success, msg, cx);
                            }
                            Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::CleanWindowsSafe => {
                self.dialog = None;
                if self.win_care_clean_busy {
                    return;
                }
                let targets: Vec<(&'static str, Option<std::path::PathBuf>)> = self
                    .windows_care
                    .cleanup_preview
                    .iter()
                    .filter(|r| {
                        !r.spec.requires_admin
                            && r.spec.risk == crate::modules::windows_care::RiskLevel::Low
                    })
                    .map(|r| (r.spec.id, r.resolved_path.clone()))
                    .collect();
                self.win_care_clean_busy = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let (total, errors, snap) = cx
                        .background_executor()
                        .spawn(async move {
                            let mut total = crate::modules::windows_care::CleanResult::default();
                            let mut errors = 0usize;
                            for (id, path) in targets {
                                match crate::modules::windows_care::clean_target(
                                    id,
                                    path.as_deref(),
                                ) {
                                    Ok(r) => {
                                        total.removed += r.removed;
                                        total.freed_bytes =
                                            total.freed_bytes.saturating_add(r.freed_bytes);
                                        total.skipped += r.skipped;
                                    }
                                    Err(_) => errors += 1,
                                }
                            }
                            let s = crate::modules::windows_care::WindowsCareSnapshot::load_native();
                            (total, errors, s)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.windows_care = snap;
                        view.win_care_clean_busy = false;
                        let freed =
                            crate::modules::windows_care::format_bytes(total.freed_bytes, false);
                        let msg = if errors > 0 || total.skipped > 0 {
                            format!(
                                "Đã dọn mục an toàn: giải phóng {freed} (bỏ qua {}, lỗi {}).",
                                total.skipped, errors
                            )
                        } else {
                            format!("Đã dọn mục an toàn: giải phóng {freed}.")
                        };
                        view.showcase_toast(ToastKind::Success, msg, cx);
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::CleanWindowsSelected => {
                self.dialog = None;
                if self.win_care_clean_busy {
                    return;
                }
                let targets: Vec<(&'static str, Option<std::path::PathBuf>)> = self
                    .windows_care
                    .cleanup_preview
                    .iter()
                    .filter(|r| self.wc_selected_cleanup.contains(r.spec.id))
                    .map(|r| (r.spec.id, r.resolved_path.clone()))
                    .collect();
                if targets.is_empty() {
                    self.showcase_toast(ToastKind::Info, "Chưa chọn mục nào để dọn.", cx);
                    return;
                }
                self.win_care_clean_busy = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let (total, errors, snap) = cx
                        .background_executor()
                        .spawn(async move {
                            let mut total = crate::modules::windows_care::CleanResult::default();
                            let mut errors = 0usize;
                            for (id, path) in targets {
                                match crate::modules::windows_care::clean_target(
                                    id,
                                    path.as_deref(),
                                ) {
                                    Ok(r) => {
                                        total.removed += r.removed;
                                        total.freed_bytes =
                                            total.freed_bytes.saturating_add(r.freed_bytes);
                                        total.skipped += r.skipped;
                                    }
                                    Err(_) => errors += 1,
                                }
                            }
                            let s = crate::modules::windows_care::WindowsCareSnapshot::load_native();
                            (total, errors, s)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.windows_care = snap;
                        view.win_care_clean_busy = false;
                        view.wc_selected_cleanup.clear();
                        let freed =
                            crate::modules::windows_care::format_bytes(total.freed_bytes, false);
                        let msg = if errors > 0 || total.skipped > 0 {
                            format!(
                                "Đã dọn mục đã chọn: giải phóng {freed} (bỏ qua {}, lỗi {}).",
                                total.skipped, errors
                            )
                        } else {
                            format!("Đã dọn mục đã chọn: giải phóng {freed}.")
                        };
                        view.showcase_toast(ToastKind::Success, msg, cx);
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::RunWindowsRepair { id } => {
                self.dialog = None;
                if self.wc_repair_busy.is_some() {
                    return;
                }
                let log_path = crate::modules::windows_care::repair_log_path(
                    self.paths.as_ref().map(|p| p.data.as_path()),
                    id,
                );
                let title = crate::modules::windows_care::REPAIR_CATALOG
                    .iter()
                    .find(|x| x.id == id)
                    .map(|x| x.title)
                    .unwrap_or(id);
                self.wc_repair_busy = Some(id);
                self.wc_repair_last_log = Some((title.to_string(), log_path.clone()));
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let res = cx
                        .background_executor()
                        .spawn(async move {
                            crate::modules::windows_care::run_repair_action(id, &log_path)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.wc_repair_busy = None;
                        match res {
                            Ok(()) => view.showcase_toast(
                                ToastKind::Success,
                                format!("Đã chạy xong: {title}."),
                                cx,
                            ),
                            Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::ChangeWindowsService { name, start_type } => {
                self.dialog = None;
                if self.wc_services_busy {
                    return;
                }
                self.wc_services_busy = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let (res, list) = cx
                        .background_executor()
                        .spawn(async move {
                            let r = crate::modules::windows_care::set_service_start_type(
                                name, start_type,
                            );
                            let l = crate::modules::windows_care::load_services_status();
                            (r, l)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.wc_services_busy = false;
                        view.wc_services = list;
                        match res {
                            Ok(()) => view.showcase_toast(
                                ToastKind::Success,
                                format!("Đã chuyển {name} → {start_type}."),
                                cx,
                            ),
                            Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::RunWindowsTweak { id, revert } => {
                self.dialog = None;
                let Some(spec) = crate::modules::windows_care::TWEAK_CATALOG
                    .iter()
                    .find(|x| x.id == id)
                else {
                    return;
                };
                if self.wc_tweak_busy.is_some() {
                    return;
                }
                let cmd = if revert {
                    spec.revert_cmd
                } else {
                    spec.apply_cmd
                };
                let title = spec.title;
                self.wc_tweak_busy = Some(id);
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let res = cx
                        .background_executor()
                        .spawn(async move { crate::modules::windows_care::run_tweak_cmd(cmd) })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.wc_tweak_busy = None;
                        match res {
                            Ok(()) => view.showcase_toast(
                                ToastKind::Success,
                                format!(
                                    "Đã {}: {title}.",
                                    if revert { "hoàn tác" } else { "áp dụng" }
                                ),
                                cx,
                            ),
                            Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::RunWindowsTweakPreset { preset } => {
                self.dialog = None;
                if self.wc_tweak_busy.is_some() {
                    return;
                }
                let cmds = preset.commands();
                let label = preset.label();
                let data_dir = self.paths.as_ref().map(|p| p.data.clone());
                self.wc_tweak_busy = Some("PRESET");
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let (ok, fail, logs, states) = cx
                        .background_executor()
                        .spawn(async move {
                            let mut ok = 0usize;
                            let mut fail = 0usize;
                            let mut logs = Vec::new();
                            let ts = crate::modules::license_center::utc_now_iso8601();
                            for (title, cmd) in cmds {
                                let entry = match crate::modules::windows_care::run_tweak_cmd(cmd) {
                                    Ok(()) => {
                                        ok += 1;
                                        crate::modules::windows_care::WcActionLog {
                                            timestamp: ts.clone(),
                                            title: format!("[{label}] {title}"),
                                            ok: true,
                                            detail: "Thành công".to_string(),
                                        }
                                    }
                                    Err(err) => {
                                        fail += 1;
                                        crate::modules::windows_care::WcActionLog {
                                            timestamp: ts.clone(),
                                            title: format!("[{label}] {title}"),
                                            ok: false,
                                            detail: err,
                                        }
                                    }
                                };
                                crate::modules::windows_care::append_wc_history_log(
                                    data_dir.as_deref(),
                                    &entry,
                                );
                                logs.push(entry);
                            }
                            let states = crate::modules::windows_care::load_tweak_states();
                            (ok, fail, logs, states)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.wc_tweak_busy = None;
                        view.wc_tweak_states = states;
                        for entry in logs {
                            view.wc_history.insert(0, entry);
                        }
                        view.wc_history.truncate(60);
                        let kind = if fail == 0 {
                            ToastKind::Success
                        } else {
                            ToastKind::Warning
                        };
                        let msg = if fail == 0 {
                            format!("Profile '{label}': thành công {ok}.")
                        } else {
                            format!("Profile '{label}': thành công {ok}, lỗi {fail}. Xem mục Lịch sử & lỗi bên dưới.")
                        };
                        view.showcase_toast(kind, msg, cx);
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::ApplyWindowsServicePreset { recommended } => {
                self.dialog = None;
                if self.wc_services_busy {
                    return;
                }
                self.wc_services_busy = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let (ok, fail, list) = cx
                        .background_executor()
                        .spawn(async move {
                            let mut ok = 0usize;
                            let mut fail = 0usize;
                            for s in crate::modules::windows_care::MANAGED_SERVICES {
                                let target = if recommended {
                                    s.recommended_start
                                } else {
                                    s.default_start
                                };
                                match crate::modules::windows_care::set_service_start_type(
                                    s.name, target,
                                ) {
                                    Ok(()) => ok += 1,
                                    Err(_) => fail += 1,
                                }
                            }
                            let l = crate::modules::windows_care::load_services_status();
                            (ok, fail, l)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.wc_services_busy = false;
                        view.wc_services = list;
                        let kind = if fail == 0 {
                            ToastKind::Success
                        } else {
                            ToastKind::Warning
                        };
                        view.showcase_toast(
                            kind,
                            format!(
                                "Dịch vụ ({}): thành công {ok}, lỗi {fail}.",
                                if recommended { "Đề xuất" } else { "Mặc định" }
                            ),
                            cx,
                        );
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::RunSelectedWindowsTweaks { revert } => {
                self.dialog = None;
                if self.wc_tweak_busy.is_some() {
                    return;
                }
                let cmds: Vec<(&'static str, &'static str)> = crate::modules::windows_care::TWEAK_CATALOG
                    .iter()
                    .filter(|t| self.wc_selected_tweaks.contains(t.id))
                    .map(|t| (t.title, if revert { t.revert_cmd } else { t.apply_cmd }))
                    .collect();
                if cmds.is_empty() {
                    self.showcase_toast(ToastKind::Info, "Chưa tích chọn tweak nào.", cx);
                    return;
                }
                let data_dir = self.paths.as_ref().map(|p| p.data.clone());
                self.wc_tweak_busy = Some("BATCH");
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let (ok, fail, logs, states) = cx
                        .background_executor()
                        .spawn(async move {
                            let mut ok = 0usize;
                            let mut fail = 0usize;
                            let mut logs = Vec::new();
                            let ts = crate::modules::license_center::utc_now_iso8601();
                            for (title, cmd) in cmds {
                                let entry = match crate::modules::windows_care::run_tweak_cmd(cmd) {
                                    Ok(()) => {
                                        ok += 1;
                                        crate::modules::windows_care::WcActionLog {
                                            timestamp: ts.clone(),
                                            title: title.to_string(),
                                            ok: true,
                                            detail: if revert { "Đã hoàn tác" } else { "Đã áp dụng" }.to_string(),
                                        }
                                    }
                                    Err(err) => {
                                        fail += 1;
                                        crate::modules::windows_care::WcActionLog {
                                            timestamp: ts.clone(),
                                            title: title.to_string(),
                                            ok: false,
                                            detail: err,
                                        }
                                    }
                                };
                                crate::modules::windows_care::append_wc_history_log(
                                    data_dir.as_deref(),
                                    &entry,
                                );
                                logs.push(entry);
                            }
                            let states = crate::modules::windows_care::load_tweak_states();
                            (ok, fail, logs, states)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.wc_tweak_busy = None;
                        view.wc_tweak_states = states;
                        view.wc_selected_tweaks.clear();
                        for entry in logs {
                            view.wc_history.insert(0, entry);
                        }
                        view.wc_history.truncate(60);
                        let kind = if fail == 0 {
                            ToastKind::Success
                        } else {
                            ToastKind::Warning
                        };
                        view.showcase_toast(
                            kind,
                            format!(
                                "Đã {} tweak đã chọn: thành công {ok}, lỗi {fail}.",
                                if revert { "hoàn tác" } else { "áp dụng" }
                            ),
                            cx,
                        );
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::CreateRestorePoint => {
                self.dialog = None;
                if self.wc_restore_point_busy {
                    return;
                }
                self.wc_restore_point_busy = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let res = cx
                        .background_executor()
                        .spawn(async move {
                            crate::modules::windows_care::create_restore_point("TM-System-Manager")
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.wc_restore_point_busy = false;
                        match res {
                            Ok(()) => view.showcase_toast(
                                ToastKind::Success,
                                "Đã tạo System Restore Point thành công.",
                                cx,
                            ),
                            Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::InstallSelectedWinget => {
                self.dialog = None;
                if self.wc_winget_busy {
                    return;
                }
                let ids: Vec<&'static str> = self.wc_selected_winget.iter().copied().collect();
                if ids.is_empty() {
                    self.showcase_toast(ToastKind::Info, "Chưa chọn phần mềm nào.", cx);
                    return;
                }
                self.wc_winget_busy = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let (ok, fail) = cx
                        .background_executor()
                        .spawn(async move {
                            crate::modules::windows_care::install_winget_packages(&ids)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.wc_winget_busy = false;
                        view.wc_selected_winget.clear();
                        let kind = if fail == 0 {
                            ToastKind::Success
                        } else {
                            ToastKind::Warning
                        };
                        view.showcase_toast(
                            kind,
                            format!("Cài đặt winget xong: thành công {ok}, lỗi {fail}."),
                            cx,
                        );
                        cx.notify();
                    });
                })
                .detach();
            }
            DialogKind::RemoveWindowsStartup => {
                self.dialog = None;
                if let Some((hive, name, target_enabled)) = self.wc_pending_startup_toggle.take() {
                    let h = hive.clone();
                    let n = name.clone();
                    self.wc_startup_busy = true;
                    cx.notify();
                    cx.spawn(async move |this, cx| {
                        let (res, list) = cx
                            .background_executor()
                            .spawn(async move {
                                let r = crate::modules::windows_care::set_startup_enabled(
                                    &h,
                                    &n,
                                    target_enabled,
                                );
                                let l = crate::modules::windows_care::load_startup_entries();
                                (r, l)
                            })
                            .await;
                        let _ = this.update(cx, |view, cx| {
                            view.wc_startup_busy = false;
                            view.wc_startup = list;
                            match res {
                                Ok(()) => view.showcase_toast(
                                    ToastKind::Success,
                                    format!(
                                        "Đã {} khởi động: {name}.",
                                        if target_enabled { "bật" } else { "tắt" }
                                    ),
                                    cx,
                                ),
                                Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                            }
                            cx.notify();
                        });
                    })
                    .detach();
                }
            }
            DialogKind::DeleteTelegramFile { message_id } => {
                self.dialog = None;
                let fid = self.td_snapshot.selected_folder_id;
                if let Some(w) = &self.td_worker {
                    self.td_busy = true;
                    let _ = w.send(crate::modules::telegram_drive::TdCmd::DeleteFile {
                        folder_id: fid,
                        message_id,
                    });
                    self.td_snapshot.files.retain(|f| f.id != message_id);
                }
                cx.notify();
            }
            DialogKind::ClearNotifications => {
                self.dialog = None;
                self.clear_notifications();
                cx.notify();
            }
            DialogKind::AccountLogout => {
                self.dialog = None;
                self.account_logout(window, cx);
            }
            DialogKind::Demo | DialogKind::About => {
                self.dialog = None;
            }
        }
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn showcase_toast(
        &mut self,
        kind: ToastKind,
        message: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let msg: SharedString = message.into();
        let clamped = crate::modules::windows_care::short_error_line(&msg);
        let final_msg: SharedString = if msg.contains('\n') || msg.chars().count() > 180 {
            clamped.into()
        } else {
            msg
        };
        self.push_toast(kind, final_msg);
        cx.notify();
    }

    fn showcase_pick_paths(&mut self, kind: u8, cx: &mut Context<Self>) {
        let lang = self.settings.language;
        let options = match kind {
            0 => PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some(crate::i18n::t(lang, "showcase.open_image").into()),
            },
            1 => PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(crate::i18n::t(lang, "showcase.choose_folder").into()),
            },
            _ => PathPromptOptions {
                files: true,
                directories: false,
                multiple: true,
                prompt: Some(crate::i18n::t(lang, "showcase.open_files").into()),
            },
        };
        let rx = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let result = rx.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(Ok(Some(paths))) = result {
                    let paths: Vec<String> = paths
                        .into_iter()
                        .map(|path| path.display().to_string())
                        .collect();
                    match kind {
                        0 => this.showcase_picked_file = paths.into_iter().next(),
                        1 => this.showcase_picked_folder = paths.into_iter().next(),
                        _ => this.showcase_picked_files = paths,
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn showcase_save_path(&mut self, cx: &mut Context<Self>) {
        let directory = self
            .paths
            .as_ref()
            .map(|paths| paths.downloads.clone())
            .unwrap_or_else(std::env::temp_dir);
        let rx = cx.prompt_for_new_path(&directory, Some("notes.txt"));
        cx.spawn(async move |this, cx| {
            let result = rx.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(Ok(Some(path))) = result {
                    this.showcase_saved_path = Some(path.display().to_string());
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_terms_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        self.doc_modal = Some(ActiveDocModal {
            kind: DocModalKind::Terms,
            fullscreen: false,
            scroll: ScrollHandle::new(),
        });
        cx.notify();
    }

    fn open_security_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        self.doc_modal = Some(ActiveDocModal {
            kind: DocModalKind::Security,
            fullscreen: false,
            scroll: ScrollHandle::new(),
        });
        cx.notify();
    }

    fn toggle_doc_modal_fullscreen(&mut self, cx: &mut Context<Self>) {
        if let Some(active) = &mut self.doc_modal {
            active.fullscreen = !active.fullscreen;
            cx.notify();
        }
    }

    pub(crate) fn open_notifications_slideover(&mut self, cx: &mut Context<Self>) {
        self.slideover = Some(SlideoverKind::Notifications);
        cx.notify();
    }

    pub(crate) fn open_account_popover(&mut self, cx: &mut Context<Self>) {
        self.popover_open = false;
        self.slideover = Some(SlideoverKind::Account);
        self.account_error = None;
        self.account_tab = if self.account.is_signed_in() {
            AccountTab::Profile
        } else if self.account.account().is_none() {
            AccountTab::Register
        } else {
            AccountTab::Login
        };
        cx.notify();
    }

    fn account_error_text(&self, key: &'static str) -> String {
        crate::i18n::t(self.settings.language, key).to_string()
    }

    fn sync_account_profile_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (name, email) = self
            .account
            .account()
            .map(|a| (a.display_name.clone(), a.email.clone()))
            .unwrap_or_default();
        self.account_profile_name
            .update(cx, |input, cx| input.set_content(&name, window, cx));
        self.account_profile_email
            .update(cx, |input, cx| input.set_content(&email, window, cx));
    }

    fn set_account_tab(&mut self, tab: AccountTab, cx: &mut Context<Self>) {
        self.account_tab = tab;
        self.account_error = None;
        cx.notify();
    }

    fn account_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let username = self.account_login_username.read(cx).content().to_string();
        let password = self.account_login_password.read(cx).content().to_string();
        match self.account.login(&username, &password) {
            Ok(()) => {
                self.account_error = None;
                self.account_login_password
                    .update(cx, |input, cx| input.clear(window, cx));
                self.sync_account_profile_inputs(window, cx);
                self.account_tab = AccountTab::Profile;
                let msg = self.account_error_text("account.ok.logged_in");
                self.push_toast(ToastKind::Success, msg);
            }
            Err(key) => self.account_error = Some(self.account_error_text(key)),
        }
        cx.notify();
    }

    fn account_register(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let username = self.account_reg_username.read(cx).content().to_string();
        let display_name = self.account_reg_display_name.read(cx).content().to_string();
        let email = self.account_reg_email.read(cx).content().to_string();
        let password = self.account_reg_password.read(cx).content().to_string();
        let confirm = self.account_reg_confirm.read(cx).content().to_string();
        if password != confirm {
            self.account_error = Some(self.account_error_text("account.err.mismatch"));
            cx.notify();
            return;
        }
        match self
            .account
            .register(&username, &display_name, &email, &password)
        {
            Ok(()) => {
                self.account_error = None;
                self.account_reg_password
                    .update(cx, |input, cx| input.clear(window, cx));
                self.account_reg_confirm
                    .update(cx, |input, cx| input.clear(window, cx));
                self.sync_account_profile_inputs(window, cx);
                self.account_tab = AccountTab::Profile;
                let msg = self.account_error_text("account.ok.registered");
                self.push_toast(ToastKind::Success, msg);
            }
            Err(key) => self.account_error = Some(self.account_error_text(key)),
        }
        cx.notify();
    }

    fn account_save_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.account_profile_name.read(cx).content().to_string();
        let email = self.account_profile_email.read(cx).content().to_string();
        match self.account.update_profile(&name, &email) {
            Ok(()) => {
                self.account_error = None;
                self.sync_account_profile_inputs(window, cx);
                let msg = self.account_error_text("account.ok.profile");
                self.push_toast(ToastKind::Success, msg);
            }
            Err(key) => self.account_error = Some(self.account_error_text(key)),
        }
        cx.notify();
    }

    fn account_change_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.account_current_password.read(cx).content().to_string();
        let new_password = self.account_new_password.read(cx).content().to_string();
        let confirm = self.account_confirm_password.read(cx).content().to_string();
        if new_password != confirm {
            self.account_error = Some(self.account_error_text("account.err.mismatch"));
            cx.notify();
            return;
        }
        match self.account.change_password(&current, &new_password) {
            Ok(()) => {
                self.account_error = None;
                for input in [
                    &self.account_current_password,
                    &self.account_new_password,
                    &self.account_confirm_password,
                ] {
                    input.update(cx, |input, cx| input.clear(window, cx));
                }
                let msg = self.account_error_text("account.ok.password");
                self.push_toast(ToastKind::Success, msg);
            }
            Err(key) => self.account_error = Some(self.account_error_text(key)),
        }
        cx.notify();
    }

    fn account_logout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.account.logout();
        self.account_error = None;
        self.account_login_password
            .update(cx, |input, cx| input.clear(window, cx));
        self.account_tab = AccountTab::Login;
        let msg = self.account_error_text("account.ok.logout");
        self.push_toast(ToastKind::Success, msg);
        cx.notify();
    }

    fn open_about_dialog(&mut self, cx: &mut Context<Self>) {
        let lang = self.settings.language;
        self.dialog = Some(ActiveDialog {
            kind: DialogKind::About,
            spec: dialog::DialogSpec {
                title: crate::i18n::t(lang, "about.title").into(),
                body: format!(
                    "{}\n\nTM System Manager v{APP_VERSION}\nRust + GPUI 0.3 (GPU accelerated, no WebView)\nLicense: MIT",
                    crate::i18n::t(lang, "about.description")
                )
                .into(),
                confirm_label: crate::i18n::t(lang, "common.ok").into(),
                cancel_label: crate::i18n::t(lang, "common.cancel").into(),
                destructive: false,
            },
            busy: false,
            error: None,
        });
        cx.notify();
    }

    fn set_sidebar_mode(&mut self, mode: SidebarMode, cx: &mut Context<Self>) {
        if self.settings.sidebar_mode == mode {
            return;
        }
        self.settings.sidebar_mode = mode;
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn cycle_sidebar_mode(&mut self, cx: &mut Context<Self>) {
        let next = match self.settings.sidebar_mode {
            SidebarMode::Expanded => SidebarMode::Rail,
            SidebarMode::Rail => SidebarMode::Hidden,
            SidebarMode::Hidden => SidebarMode::Expanded,
        };
        self.set_sidebar_mode(next, cx);
    }

    fn set_app_style(&mut self, style: AppStyle, cx: &mut Context<Self>) {
        if self.settings.style == style {
            return;
        }
        self.settings.style = style;
        self.settings.border_radius = style.default_radius();
        self.settings.ui_opacity = style.default_opacity();
        self.sync_input_theme(cx);
        self.persist_settings();
        cx.notify();
    }

    fn set_accent_color(&mut self, preset: &str, cx: &mut Context<Self>) {
        if self.settings.accent_color == preset {
            return;
        }
        self.settings.accent_color = preset.to_string();
        self.sync_input_theme(cx);
        self.persist_settings();
        cx.notify();
    }

    fn set_border_radius(&mut self, radius: u8, cx: &mut Context<Self>) {
        let radius = radius.clamp(0, 24);
        if self.settings.border_radius == radius {
            return;
        }
        self.settings.border_radius = radius;
        self.sync_input_theme(cx);
        self.persist_settings();
        cx.notify();
    }

    fn set_ui_opacity(&mut self, opacity: u8, cx: &mut Context<Self>) {
        let opacity = opacity.clamp(40, 100);
        if self.settings.ui_opacity == opacity {
            return;
        }
        self.settings.ui_opacity = opacity;
        self.sync_input_theme(cx);
        self.persist_settings();
        cx.notify();
    }

    // ----- Command palette & context menu -----

    pub(crate) fn toggle_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette_open {
            self.close_command_palette(window, cx);
            return;
        }
        self.palette_open = true;
        self.context_menu = None;
        self.palette_input
            .update(cx, |input, cx| input.clear(window, cx));
        let handle = self.palette_input.focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub(crate) fn open_settings_slideover(&mut self, cx: &mut Context<Self>) {
        self.slideover = Some(SlideoverKind::Settings);
        self.settings_snapshot = Some(self.settings.clone());
        self.popover_open = false;
        self.context_menu = None;
        self.title_menu = None;
        cx.notify();
    }

    fn save_settings_slideover(&mut self, cx: &mut Context<Self>) {
        self.settings_snapshot = None;
        self.persist_settings();
        self.push_toast(
            ToastKind::Info,
            crate::i18n::t(self.settings.language, "settings.saved"),
        );
        self.slideover = None;
        cx.notify();
    }

    fn cancel_settings_slideover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(snapshot) = self.settings_snapshot.take() {
            self.settings = snapshot;
            let max = self.settings.max_concurrent_downloads as usize;
            if self.task_concurrency != max {
                self.downloads.set_max_concurrent(max);
                self.task_concurrency = max;
                self.tasks = crate::services::task::TaskManager::new(max);
            }
            let _ = self.updates.set_channel(self.settings.channel.clone());
            let repo = self.settings.github_repo.clone();
            let manifest = self.settings.manifest_url.clone();
            let key = self.settings.trusted_public_key.clone();
            self.update_repo_input
                .update(cx, |input, cx| input.set_content(&repo, window, cx));
            self.update_manifest_input
                .update(cx, |input, cx| input.set_content(&manifest, window, cx));
            self.update_public_key_input
                .update(cx, |input, cx| input.set_content(&key, window, cx));
            self.sync_input_theme(cx);
            self.persist_settings();
        }
        self.slideover = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn open_title_menu(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.title_menu = Some(position);
        self.context_menu = None;
        self.palette_open = false;
        cx.notify();
    }

    fn close_title_menu(&mut self, cx: &mut Context<Self>) {
        if self.title_menu.take().is_some() {
            cx.notify();
        }
    }

    fn title_menu_action(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.title_menu = None;
        match id {
            "minimize" => window.minimize_window(),
            "maximize" => crate::components::titlebar::toggle_maximize(window),
            "close" => window.remove_window(),
            _ => {}
        }
        cx.notify();
    }

    fn title_menu_overlay(
        &self,
        theme: &Theme,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let maximize_key = if self.window_maximized {
            "menu.restore"
        } else {
            "menu.maximize"
        };
        let items: [(&'static str, &'static str); 3] = [
            ("minimize", "menu.minimize"),
            ("maximize", maximize_key),
            ("close", "menu.close"),
        ];
        deferred(
            div()
                .id("title-menu-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                        this.close_title_menu(cx);
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                        this.title_menu = Some(event.position);
                        cx.notify();
                    }),
                )
                .child(
                    anchored()
                        .position(position)
                        .snap_to_window_with_margin(px(8.))
                        .child(
                            div()
                                .id("title-menu-panel")
                                .role(Role::Menu)
                                .w(px(180.))
                                .p(px(6.))
                                .rounded(theme.r(10.))
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.border_strong)
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .children(items.into_iter().enumerate().map(
                                    |(index, (id, key))| {
                                        div()
                                            .id(("title-menu-item", index))
                                            .role(Role::MenuItem)
                                            .h(px(30.))
                                            .px(px(10.))
                                            .rounded(theme.r(6.))
                                            .flex()
                                            .items_center()
                                            .cursor_pointer()
                                            .text_size(px(12.))
                                            .text_color(theme.text)
                                            .hover(move |style| style.bg(theme.surface_hover))
                                            .on_click(cx.listener(
                                                move |this, _: &ClickEvent, window, cx| {
                                                    this.title_menu_action(id, window, cx);
                                                },
                                            ))
                                            .child(crate::i18n::t(lang, key))
                                    },
                                )),
                        ),
                ),
        )
        .with_priority(1200)
        .into_any_element()
    }

    fn close_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.palette_open {
            return;
        }
        self.palette_open = false;
        self.palette_input
            .update(cx, |input, cx| input.clear(window, cx));
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn select_palette_item(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = false;
        self.palette_input
            .update(cx, |input, cx| input.clear(window, cx));
        window.focus(&self.focus_handle, cx);
        match id {
            "route:overview" => self.go_to(Screen::Overview, cx),
            "route:app-manager" => self.go_to(Screen::AppManager, cx),
            "route:data-manager" => self.go_to(Screen::DataManager, cx),
            "route:windows-care" => self.go_to(Screen::WindowsCare, cx),
            "route:license-center" => self.go_to(Screen::LicenseCenter, cx),
            "route:telegram-drive" => self.go_to(Screen::TelegramDrive, cx),
            "route:yt-dlp" => self.go_to(Screen::YtDlp, cx),
            "route:updates" => self.go_to(Screen::Updates, cx),
            "route:resources" => self.go_to(Screen::Resources, cx),
            "route:settings" => self.go_to(Screen::Settings, cx),
            "route:components" => self.go_to(Screen::Components, cx),
            "terms" => self.open_terms_dialog(cx),
            "security" => self.open_security_dialog(cx),
            "about" => self.open_about_dialog(cx),
            _ => {}
        }
        cx.notify();
    }

    fn close_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            cx.notify();
        }
    }

    fn context_menu_action(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.context_menu = None;
        match id {
            "cut" => window.dispatch_action(Box::new(input::Cut), cx),
            "copy" => window.dispatch_action(Box::new(input::Copy), cx),
            "paste" => window.dispatch_action(Box::new(input::Paste), cx),
            "select_all" => window.dispatch_action(Box::new(input::SelectAll), cx),
            "reload" => self.refresh(cx),
            _ => {}
        }
        cx.notify();
    }

    fn command_palette_overlay(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let needle = self.palette_input.read(cx).content().trim().to_lowercase();
        let matches = |label: &str| needle.is_empty() || label.to_lowercase().contains(&needle);
        let nav_items: Vec<(Screen, String)> = Screen::ALL
            .iter()
            .filter_map(|screen| {
                let label = crate::i18n::t(lang, screen_i18n_key(*screen)).to_string();
                matches(&label).then_some((*screen, label))
            })
            .collect();
        let docs: Vec<(&'static str, String)> = [
            ("terms", "terms.title"),
            ("security", "security.title"),
            ("about", "about.title"),
        ]
        .into_iter()
        .filter_map(|(id, key)| {
            let label = crate::i18n::t(lang, key).to_string();
            matches(&label).then_some((id, label))
        })
        .collect();
        let has_results = !nav_items.is_empty() || !docs.is_empty();

        let mut list = div().flex().flex_col().gap(px(6.));
        if !has_results {
            list = list.child(caption(crate::i18n::t(lang, "search.empty"), &theme));
        }
        if !nav_items.is_empty() {
            list = list
                .child(caption(
                    crate::i18n::t(lang, "search.group.navigation"),
                    &theme,
                ))
                .children(
                    nav_items
                        .into_iter()
                        .enumerate()
                        .map(|(index, (screen, label))| {
                            let id = match screen {
                                Screen::Overview => "route:overview",
                                Screen::AppManager => "route:app-manager",
                                Screen::DataManager => "route:data-manager",
                                Screen::WindowsCare => "route:windows-care",
                                Screen::LicenseCenter => "route:license-center",
                                Screen::TelegramDrive => "route:telegram-drive",
                                Screen::YtDlp => "route:yt-dlp",
                                Screen::Updates => "route:updates",
                                Screen::Resources => "route:resources",
                                Screen::Settings => "route:settings",
                                Screen::Components => "route:components",
                            };
                            palette_item(("palette-nav", index), label, id, &theme, cx)
                        }),
                );
        }
        if !docs.is_empty() {
            list = list
                .child(caption(
                    crate::i18n::t(lang, "search.group.documents"),
                    &theme,
                ))
                .children(docs.into_iter().enumerate().map(|(index, (id, label))| {
                    palette_item(("palette-doc", index), label, id, &theme, cx)
                }));
        }

        deferred(
            div()
                .id("command-palette-backdrop")
                .role(Role::Dialog)
                .aria_label(crate::i18n::t(lang, "search.title"))
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(96.))
                .bg(theme.scrim)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        this.close_command_palette(window, cx);
                    }),
                )
                .child(
                    div()
                        .id("command-palette")
                        .w(px(520.))
                        .max_w(px(640.))
                        .p(px(14.))
                        .rounded(theme.r(12.))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.border_strong)
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(self.palette_input.clone())
                        .child(
                            div()
                                .id("command-palette-list")
                                .max_h(px(320.))
                                .overflow_y_scroll()
                                .child(list),
                        ),
                ),
        )
        .with_priority(900)
        .into_any_element()
    }

    fn context_menu_overlay(
        &self,
        theme: &Theme,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let items: [(&'static str, &'static str); 5] = [
            ("cut", "context.cut"),
            ("copy", "context.copy"),
            ("paste", "context.paste"),
            ("select_all", "context.select_all"),
            ("reload", "context.reload"),
        ];
        deferred(
            div()
                .id("context-menu-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                        this.close_context_menu(cx);
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                        this.context_menu = Some(event.position);
                        cx.notify();
                    }),
                )
                .child(
                    anchored()
                        .position(position)
                        .snap_to_window_with_margin(px(8.))
                        .child(
                            div()
                                .id("context-menu-panel")
                                .role(Role::Menu)
                                .w(px(200.))
                                .p(px(6.))
                                .rounded(theme.r(10.))
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.border_strong)
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .children(items.into_iter().enumerate().map(
                                    |(index, (id, key))| {
                                        div()
                                            .id(("context-item", index))
                                            .role(Role::MenuItem)
                                            .h(px(30.))
                                            .px(px(10.))
                                            .rounded(theme.r(6.))
                                            .flex()
                                            .items_center()
                                            .cursor_pointer()
                                            .text_size(px(12.))
                                            .text_color(theme.text)
                                            .hover(move |style| style.bg(theme.surface_hover))
                                            .on_click(cx.listener(
                                                move |this, _: &ClickEvent, window, cx| {
                                                    this.context_menu_action(id, window, cx);
                                                },
                                            ))
                                            .child(crate::i18n::t(lang, key))
                                    },
                                )),
                        ),
                ),
        )
        .with_priority(1200)
        .into_any_element()
    }

    fn open_demo_dialog(&mut self, cx: &mut Context<Self>) {
        let lang = self.settings.language;
        self.dialog = Some(ActiveDialog {
            kind: DialogKind::Demo,
            spec: dialog::DialogSpec {
                title: crate::i18n::t(lang, "dialog.demo.title").into(),
                body: crate::i18n::t(lang, "dialog.demo.body").into(),
                confirm_label: crate::i18n::t(lang, "common.confirm").into(),
                cancel_label: crate::i18n::t(lang, "common.cancel").into(),
                destructive: false,
            },
            busy: false,
            error: None,
        });
        cx.notify();
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::component::notification::Notification;
        use gpui_kit::component::WindowExt as _;
        for (kind, message) in std::mem::take(&mut self.pending_notifications) {
            let note = match kind {
                ToastKind::Info => Notification::info(message),
                ToastKind::Success => Notification::success(message),
                ToastKind::Warning => Notification::warning(message),
                ToastKind::Danger => Notification::error(message),
            };
            window.push_notification(note, cx);
        }
        let theme = self.theme();

        let mut root = div()
            .key_context("App")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(linear_gradient(
                135.,
                linear_color_stop(theme.bg, 0.),
                linear_color_stop(theme.bg_alt, 1.),
            ))
            .text_color(theme.text)
            .on_action(cx.listener(|this, _: &ShowOverview, _window, cx| {
                this.go_to(Screen::Overview, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowUpdates, _window, cx| {
                this.go_to(Screen::Updates, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowResources, _window, cx| {
                this.go_to(Screen::Resources, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowSettings, _window, cx| {
                this.go_to(Screen::Settings, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowComponents, _window, cx| {
                this.go_to(Screen::Components, cx);
            }))
            .on_action(cx.listener(|this, _: &Refresh, _window, cx| {
                this.refresh(cx);
            }))
            .on_action(cx.listener(|this, _: &DismissOverlay, window, cx| {
                this.close_top_overlay(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenCommandPalette, window, cx| {
                this.toggle_command_palette(window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                    if this.palette_open {
                        return;
                    }
                    this.context_menu = Some(event.position);
                    cx.notify();
                }),
            )
            .child(titlebar::render(
                cx.entity(),
                &theme,
                self.settings.language,
                self.window_maximized,
                self.unread_notification_count(),
                crate::i18n::t(self.settings.language, screen_i18n_key(self.screen)),
                self.visible_sidebar_mode(),
                self.close_hovered,
            ))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .when(
                        self.visible_sidebar_mode() != SidebarMode::Hidden,
                        |style| style.child(self.sidebar(&theme, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .flex()
                            .flex_col()
                            .child({
                                let content_scroll = self.content_scroll.clone();
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .w_full()
                                    .child(
                                        div()
                                            .id("app-content-scroll")
                                            .size_full()
                                            .overflow_y_scroll()
                                            .track_scroll(&content_scroll)
                                            .child(
                                                div()
                                                    .p(px(self.content_padding()))
                                                    .child(self.content(&theme, cx)),
                                            ),
                                    )
                                    .child(widgets::scrollbar_overlay(
                                        "app-scrollbar",
                                        content_scroll,
                                        theme,
                                    ))
                            })
                            .child(self.status_bar(&theme)),
                    ),
            );

        if let Some(doc_modal) = self.doc_modal.clone() {
            let lang = self.settings.language;
            let (title, description, source) = match doc_modal.kind {
                DocModalKind::Terms => (
                    crate::i18n::t(lang, "terms.title"),
                    crate::i18n::t(lang, "terms.description"),
                    markdown::TERMS_MD,
                ),
                DocModalKind::Security => (
                    crate::i18n::t(lang, "security.title"),
                    crate::i18n::t(lang, "security.description"),
                    markdown::SECURITY_MD,
                ),
            };
            root = root.child(modal::overlay(
                &theme,
                lang,
                title,
                description,
                doc_modal.fullscreen,
                doc_modal.scroll,
                markdown::render(source, &theme),
                cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.toggle_doc_modal_fullscreen(cx);
                }),
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
            ));
        }

        if self.app_mgr_open_menu.is_some()
            || self.dm_open_menu.is_some()
            || self.wc_open_menu.is_some()
            || self.lic_open_menu.is_some()
            || self.td_open_menu.is_some()
        {
            root = root.child(crate::components::dropdown_menu::click_away_backdrop(
                cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                    this.app_mgr_open_menu = None;
                    this.app_mgr_menu_pos = None;
                    this.dm_open_menu = None;
                    this.dm_menu_pos = None;
                    this.wc_open_menu = None;
                    this.wc_menu_pos = None;
                    this.lic_open_menu = None;
                    this.lic_menu_pos = None;
                    this.td_open_menu = None;
                    this.td_menu_pos = None;
                    cx.notify();
                }),
            ));
        }

        if self.app_mgr_port_modal.is_some() {
            root = root.child(self.app_mgr_port_modal_view(&theme, cx));
        }

        if self.dm_restore_target.is_some() {
            root = root.child(self.dm_restore_picker_modal(&theme, cx));
        }

        if self.dm_add_modal_open {
            root = root.child(self.dm_add_connection_modal(&theme, cx));
        }

        if let Some(dialog) = self.dialog.clone() {
            root = root.child(dialog::overlay(
                &theme,
                self.settings.language,
                dialog.spec,
                dialog.busy,
                dialog.error,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.confirm_dialog(window, cx);
                }),
            ));
        }

        if let Some(kind) = self.slideover {
            if self.slideover_scroll_kind != Some(kind) {
                self.slideover_scroll = ScrollHandle::new();
                self.slideover_scroll_kind = Some(kind);
            }
            let slideover_scroll = self.slideover_scroll.clone();
            let lang = self.settings.language;
            let (title, subtitle) = match kind {
                SlideoverKind::Storage => (
                    crate::i18n::t(lang, "storage.title"),
                    crate::i18n::t(lang, "slideover.storage_subtitle"),
                ),
                SlideoverKind::Demo => (
                    crate::i18n::t(lang, "slideover.demo_title"),
                    crate::i18n::t(lang, "slideover.demo_subtitle"),
                ),
                SlideoverKind::Notifications => (
                    crate::i18n::t(lang, "notifications.title"),
                    crate::i18n::t(lang, "slideover.notifications_subtitle"),
                ),
                SlideoverKind::Account => (
                    crate::i18n::t(lang, "title.account"),
                    crate::i18n::t(lang, "account.description"),
                ),
                SlideoverKind::Settings => (
                    crate::i18n::t(lang, "settings.title"),
                    crate::i18n::t(lang, "settings.subtitle"),
                ),
                SlideoverKind::YtDlpTools => (
                    crate::i18n::t(lang, "ytdlp.tools_title"),
                    crate::i18n::t(lang, "ytdlp.tools_subtitle"),
                ),
                SlideoverKind::YtDlpHistory => (
                    crate::i18n::t(lang, "ytdlp.history_heading"),
                    "Completed, failed and cancelled downloads",
                ),
                SlideoverKind::AppManagerConfig => (
                    crate::i18n::t(lang, "nav.app_manager"),
                    crate::i18n::t(lang, "module.settings_subtitle"),
                ),
                SlideoverKind::AppManagerProcesses => (
                    crate::i18n::t(lang, "app_mgr.proc_summary"),
                    crate::i18n::t(lang, "nav.app_manager"),
                ),
                SlideoverKind::AppManagerHistory => (
                    "Lịch sử tiến trình",
                    crate::i18n::t(lang, "nav.app_manager"),
                ),
                SlideoverKind::DataManagerConfig => (
                    crate::i18n::t(lang, "nav.data_manager"),
                    crate::i18n::t(lang, "module.settings_subtitle"),
                ),
                SlideoverKind::WindowsCareConfig => (
                    crate::i18n::t(lang, "nav.windows_care"),
                    crate::i18n::t(lang, "module.settings_subtitle"),
                ),
                SlideoverKind::WindowsCareHistory => (
                    "Lịch sử & chi tiết lỗi",
                    crate::i18n::t(lang, "nav.windows_care"),
                ),
                SlideoverKind::LicenseCenterConfig => (
                    crate::i18n::t(lang, "nav.license_center"),
                    crate::i18n::t(lang, "module.settings_subtitle"),
                ),
            };
            let body = self.slideover_body(kind, &theme, cx);
            let footer = self.slideover_footer(kind, &theme, cx);
            root = root.child(slideover::panel(
                &theme,
                lang,
                title,
                subtitle,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.close_top_overlay(window, cx);
                }),
                body,
                footer,
                slideover_scroll,
            ));
        }

        if self.palette_open {
            root = root.child(self.command_palette_overlay(&theme, cx));
        }

        if let Some(position) = self.title_menu {
            root = root.child(self.title_menu_overlay(&theme, position, cx));
        }

        if let Some(position) = self.context_menu {
            root = root.child(self.context_menu_overlay(&theme, position, cx));
        }

        root
    }
}

impl AppView {
    fn dismiss_nav_popover(&mut self, cx: &mut Context<Self>) {
        if self.open_rail_group.is_some() {
            self.open_rail_group = None;
            cx.notify();
        }
    }

    fn toggle_rail_group(&mut self, group_idx: usize, cx: &mut Context<Self>) {
        self.open_rail_group = if self.open_rail_group == Some(group_idx) {
            None
        } else {
            Some(group_idx)
        };
        cx.notify();
    }

    fn go_to_component(&mut self, page: ComponentPage, cx: &mut Context<Self>) {
        self.screen = Screen::Components;
        self.component_page = page;
        self.open_rail_group = None;
        self.content_scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn sidebar(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.settings.language;
        let rail = self.visible_sidebar_mode() == SidebarMode::Rail;
        let open_popover = self.open_rail_group;
        let is_target_active = |target: NavTarget| match target {
            NavTarget::Screen(screen) => self.screen == screen,
            NavTarget::Component(page) => {
                self.screen == Screen::Components && self.component_page == page
            }
        };
        let target_label = |target: NavTarget| match target {
            NavTarget::Screen(screen) => crate::i18n::t(lang, screen_i18n_key(screen)),
            NavTarget::Component(page) => crate::i18n::t(lang, page.label_key()),
        };
        let target_icon = |target: NavTarget| match target {
            NavTarget::Screen(screen) => screen_icon(screen),
            NavTarget::Component(page) => page.icon(),
        };

        let entity_nav = cx.entity().clone();
        let groups = NAV_GROUPS
            .iter()
            .map(|group| {
                let active = group.items.iter().any(|t| is_target_active(*t));
                let items = group
                    .items
                    .iter()
                    .map(|target| {
                        let target = *target;
                        let nav_ent = entity_nav.clone();
                        crate::components::sidebar_menu::SidebarItem {
                            label: target_label(target).into(),
                            icon: target_icon(target),
                            active: is_target_active(target),
                            shortcut: match target {
                                NavTarget::Screen(s) => Some(s.shortcut()),
                                NavTarget::Component(_) => None,
                            },
                            on_click: std::rc::Rc::new(move |_ev, _w, cx| {
                                nav_ent.update(cx, |this, cx| match target {
                                    NavTarget::Screen(s) => {
                                        this.open_rail_group = None;
                                        this.go_to(s, cx);
                                    }
                                    NavTarget::Component(p) => this.go_to_component(p, cx),
                                });
                            }),
                        }
                    })
                    .collect();
                crate::components::sidebar_menu::SidebarGroup {
                    title: crate::i18n::t(lang, group.title_key).into(),
                    icon: group.icon,
                    active,
                    items,
                }
            })
            .collect();

        let ent_toggle = cx.entity().clone();
        let ent_dismiss = cx.entity().clone();
        let ent_terms = cx.entity().clone();
        let ent_sec = cx.entity().clone();
        crate::layout::sidebar::render(
            crate::layout::sidebar::SidebarShellProps {
                menu: crate::components::sidebar_menu::SidebarMenuProps {
                    groups,
                    rail,
                    open_popover_group: open_popover,
                    scroll_handle: self.sidebar_scroll.clone(),
                    on_toggle_group: std::rc::Rc::new(move |g_idx, _w, cx| {
                        ent_toggle.update(cx, |this, cx| this.toggle_rail_group(g_idx, cx));
                    }),
                    on_dismiss_popover: std::rc::Rc::new(move |_w, cx| {
                        ent_dismiss.update(cx, |this, cx| this.dismiss_nav_popover(cx));
                    }),
                },
                lang,
                footer_height: FOOTER_HEIGHT,
                on_open_terms: std::rc::Rc::new(move |_ev, _w, cx| {
                    ent_terms.update(cx, |this, cx| this.open_terms_dialog(cx));
                }),
                on_open_security: std::rc::Rc::new(move |_ev, _w, cx| {
                    ent_sec.update(cx, |this, cx| this.open_security_dialog(cx));
                }),
            },
            theme,
        )
    }

    fn status_bar(&self, theme: &Theme) -> impl IntoElement {
        let lang = self.settings.language;
        let storage_hint = match &self.paths {
            Some(paths) => {
                crate::i18n::t(lang, "status.data").replace("{}", &paths.data.display().to_string())
            }
            None => crate::i18n::t(lang, "status.data_unavailable").to_string(),
        };
        let status_line = crate::i18n::t(lang, "status.line")
            .replacen("{}", &self.downloads.active_count().to_string(), 1)
            .replacen("{}", &self.task_running_count().to_string(), 1)
            .replacen("{}", self.updates.phase().label(), 1);
        let active_task: Option<SharedString> = if self.wc_tweak_busy == Some("PRESET") {
            Some("Đang chạy profile tối ưu...".into())
        } else if self.wc_tweak_busy == Some("BATCH") {
            Some("Đang chạy nhóm tweak đã chọn...".into())
        } else if self.wc_tweak_busy.is_some() {
            Some("Đang áp dụng tweak Windows...".into())
        } else if self.wc_repair_busy.is_some() {
            Some("Đang chạy tác vụ sửa lỗi...".into())
        } else if self.wc_restore_point_busy {
            Some("Đang tạo Restore Point...".into())
        } else if self.wc_winget_busy {
            Some("Đang cài ứng dụng qua winget...".into())
        } else if self.wc_security_busy {
            Some("Đang quét bảo mật...".into())
        } else if self.wc_suspicious_busy {
            Some("Đang quét process/service lạ...".into())
        } else if self.wc_services_busy {
            Some("Đang đọc dịch vụ Windows...".into())
        } else if self.wc_startup_busy {
            Some("Đang quét Startup...".into())
        } else if self.wc_tweak_states_busy {
            Some("Đang quét trạng thái registry...".into())
        } else if self.wc_pagefile_busy {
            Some("Đang quét RAM ảo...".into())
        } else if self.win_care_clean_busy {
            Some("Đang dọn rác Windows...".into())
        } else if self.win_care_refresh_busy {
            Some("Đang làm mới Chăm sóc Windows...".into())
        } else if self.dm_check_all_busy {
            Some("Đang kiểm tra kết nối DB...".into())
        } else if self.dm_mongo_busy.is_some() {
            Some("Đang xử lý MongoDB backup/sync...".into())
        } else if self.data_mgr_refresh_busy {
            Some("Đang làm mới Quản lý dữ liệu...".into())
        } else if self.app_mgr_deploy_busy.is_some() {
            Some("Đang triển khai / build ứng dụng...".into())
        } else if self.app_mgr_doctor_busy {
            Some("Đang chạy Doctor kiểm tra app...".into())
        } else if self.app_mgr_discovery_busy {
            Some("Đang quét thư mục dự án...".into())
        } else if self.app_mgr_refresh_busy {
            Some("Đang làm mới Quản lý ứng dụng...".into())
        } else if self.license_sync_busy {
            Some("Đang đồng bộ Google Sheet...".into())
        } else if self.license_refresh_busy {
            Some("Đang kiểm tra bản quyền...".into())
        } else if self.td_busy {
            Some("Đang xử lý Telegram Drive...".into())
        } else {
            None
        };
        crate::layout::status_bar::render_with_activity(
            FOOTER_HEIGHT,
            status_line,
            active_task,
            &storage_hint,
            theme,
        )
    }

    fn content(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        match self.screen {
            Screen::Overview => self.overview_screen(theme, cx).into_any_element(),
            Screen::AppManager => self.app_manager_screen(theme, cx).into_any_element(),
            Screen::DataManager => self.data_manager_screen(theme, cx).into_any_element(),
            Screen::WindowsCare => self.windows_care_screen(theme, cx).into_any_element(),
            Screen::LicenseCenter => self.license_center_screen(theme, cx).into_any_element(),
            Screen::TelegramDrive => self.telegram_drive_screen(theme, cx).into_any_element(),
            Screen::YtDlp => self.ytdlp_screen(theme, cx).into_any_element(),
            Screen::Updates => self.updates_screen(theme, cx).into_any_element(),
            Screen::Resources => self.resources_screen(theme, cx).into_any_element(),
            Screen::Settings => self.settings_screen(theme, cx).into_any_element(),
            Screen::Components => self.components_screen(theme, cx).into_any_element(),
        }
    }

    fn ytdlp_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::modules::ytdlp::{JobStatus, YtDlpFormat, MAX_THREADS, MIN_THREADS};

        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(crate::modules::ModuleId::YtDlp);
        let snap = self.ytdlp.snapshot();
        let format_menu_open = self.ytdlp_format_menu_open;
        let current_threads = snap.max_threads.clamp(MIN_THREADS, MAX_THREADS);

        let tools_btn = widgets::icon_button(
            "ytdlp-open-tools",
            Icon::Settings,
            crate::i18n::t(lang, "ytdlp.tools_button"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.slideover = Some(SlideoverKind::YtDlpTools);
            cx.notify();
        }));

        let history_btn = widgets::icon_button(
            "ytdlp-open-history",
            Icon::Book,
            format!(
                "{} ({})",
                crate::i18n::t(lang, "ytdlp.history_heading"),
                snap.history.len()
            ),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.slideover = Some(SlideoverKind::YtDlpHistory);
            cx.notify();
        }));

        let refresh_btn = widgets::icon_button(
            "ytdlp-refresh",
            Icon::RefreshCw,
            crate::i18n::t(lang, "common.refresh"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.ytdlp.refresh_binary();
            cx.notify();
        }));

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(history_btn)
            .child(tools_btn)
            .child(refresh_btn)
            .into_any_element();

        let ver_text = snap
            .version
            .clone()
            .unwrap_or_else(|| crate::i18n::t(lang, "ytdlp.not_found").to_string());

        let parsed_preview = crate::modules::ytdlp::parse_urls(self.ytdlp_input.read(cx).content());
        let single_url = (parsed_preview.len() == 1).then(|| parsed_preview[0].clone());
        let needs_ffmpeg_warning = snap.format.requires_ffmpeg()
            && snap.ffmpeg_path.is_none()
            && snap.binary_path.is_some();

        // Compact Format Select floating popover (never pushes layout height)
        let format_menu_scroll = self.ytdlp_format_menu_scroll.clone();
        let format_select = div()
            .id("ytdlp-format-select-wrapper")
            .relative()
            .child(
                div()
                    .id("ytdlp-format-select-trigger")
                    .role(Role::Button)
                    .cursor_pointer()
                    .w(px(148.))
                    .h(px(30.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .bg(theme.input_bg)
                    .border_1()
                    .border_color(if format_menu_open {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(snap.format.label())
                    .child(icon(Icon::ChevronDown, 12., theme.muted))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.ytdlp_format_menu_open = !this.ytdlp_format_menu_open;
                        cx.notify();
                    })),
            )
            .when(format_menu_open, |el| {
                let menu_list = div()
                    .id("ytdlp-format-popover-scroll")
                    .w(px(160.))
                    .max_h(px(160.))
                    .overflow_y_scroll()
                    .track_scroll(&format_menu_scroll)
                    .flex()
                    .flex_col()
                    .children(YtDlpFormat::ALL.iter().copied().map(|fmt| {
                        let active = snap.format == fmt;
                        div()
                            .id(("ytdlp-fmt-opt", fmt as usize))
                            .role(Role::Button)
                            .cursor_pointer()
                            .px(px(10.))
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .bg(if active {
                                theme.accent_bg()
                            } else {
                                theme.panel
                            })
                            .text_size(px(11.))
                            .text_color(if active { theme.accent } else { theme.text })
                            .hover(move |s| s.bg(theme.surface_hover))
                            .child(fmt.label())
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.ytdlp.set_format(fmt);
                                this.ytdlp_format_menu_open = false;
                                cx.notify();
                            }))
                    }));
                let floating = div()
                    .relative()
                    .bg(theme.panel)
                    .border_1()
                    .border_color(theme.border_strong)
                    .shadow_lg()
                    .on_mouse_down_out(cx.listener(|this, _, _window, cx| {
                        if this.ytdlp_format_menu_open {
                            this.ytdlp_format_menu_open = false;
                            cx.notify();
                        }
                    }))
                    .child(menu_list)
                    .child(widgets::scrollbar_overlay(
                        "ytdlp-format-popover-scrollbar",
                        format_menu_scroll,
                        theme,
                    ));
                el.child(deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .offset(point(px(0.), px(4.)))
                        .snap_to_window_with_margin(px(8.))
                        .child(floating),
                ))
            });

        // Visual 1–10 Thread Slider
        let thread_slider = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(format!("Threads {current_threads}/{MAX_THREADS}")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .children((MIN_THREADS..=MAX_THREADS).map(|n| {
                        let filled = n <= current_threads;
                        div()
                            .id(("ytdlp-thread-step", n))
                            .role(Role::Button)
                            .cursor_pointer()
                            .w(px(12.))
                            .h(px(10.))
                            .bg(if filled {
                                theme.accent
                            } else {
                                theme.surface_hover
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.ytdlp.set_max_threads(n);
                                cx.notify();
                            }))
                    })),
            );

        let add_btn = div()
            .id("ytdlp-add-batch")
            .role(Role::Button)
            .cursor_pointer()
            .px(px(12.))
            .h(px(30.))
            .flex()
            .items_center()
            .bg(theme.accent)
            .text_color(theme.on_accent)
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .child(crate::i18n::t(lang, "ytdlp.add"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                let raw = this.ytdlp_input.read(cx).content().to_string();
                match this.ytdlp.enqueue_batch(&raw) {
                    Ok(count) => {
                        this.ytdlp_input
                            .update(cx, |input, cx| input.clear(window, cx));
                        this.push_toast(
                            ToastKind::Success,
                            format!("Queued {count} download(s)"),
                        );
                    }
                    Err(err) => {
                        this.push_toast(ToastKind::Danger, err);
                    }
                }
                cx.notify();
            }));

        let paste_btn = div()
            .id("ytdlp-paste-batch")
            .role(Role::Button)
            .cursor_pointer()
            .px(px(10.))
            .h(px(30.))
            .flex()
            .items_center()
            .bg(theme.surface_hover)
            .text_color(theme.text)
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .child(crate::i18n::t(lang, "ytdlp.paste_batch"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                if let Some(clip) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let current = this.ytdlp_input.read(cx).content().to_string();
                    let merged = if current.trim().is_empty() {
                        clip
                    } else {
                        format!("{current}\n{clip}")
                    };
                    this.ytdlp_input
                        .update(cx, |input, cx| input.set_content(&merged, window, cx));
                    cx.notify();
                }
            }));

        // Main Left Column
        let mut left_col = div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .when(snap.binary_path.is_none(), |el| {
                el.child(
                    widgets::card(&theme)
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .p(px(10.))
                        .child(
                            div()
                                .min_w(px(0.))
                                .flex_1()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.warning)
                                .child(crate::i18n::t(lang, "ytdlp.missing_notice")),
                        )
                        .child(
                            div()
                                .id("ytdlp-banner-download")
                                .role(Role::Button)
                                .cursor_pointer()
                                .px(px(10.))
                                .h(px(26.))
                                .flex()
                                .items_center()
                                .bg(theme.accent)
                                .text_color(theme.on_accent)
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(crate::i18n::t(lang, "ytdlp.download_now"))
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.ytdlp.refresh_binary();
                                    this.slideover = Some(SlideoverKind::YtDlpTools);
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(12.))
                    .child(self.ytdlp_input.clone())
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_start()
                                    .gap(px(12.))
                                    .child(format_select)
                                    .child(div().pt(px(8.)).child(thread_slider)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(paste_btn)
                                    .child(add_btn),
                            ),
                    )
                    .when(!parsed_preview.is_empty(), |card| {
                        let count = parsed_preview.len();
                        let preview_scroll = self.ytdlp_preview_scroll.clone();
                        let mut lines = div()
                            .id("ytdlp-url-preview-scroll")
                            .w_full()
                            .max_h(px(120.))
                            .overflow_y_scroll()
                            .track_scroll(&preview_scroll)
                            .bg(theme.input_bg)
                            .pl(px(8.))
                            .pr(px(14.))
                            .py(px(6.))
                            .flex()
                            .flex_col()
                            .gap(px(3.));
                        for (idx, url) in parsed_preview.iter().enumerate() {
                            lines = lines.child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text)
                                    .child(format!("{}. {}", idx + 1, url)),
                            );
                        }
                        card.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.accent)
                                        .child(
                                            crate::i18n::t(lang, "ytdlp.preview_urls")
                                                .replace("{}", &count.to_string()),
                                        ),
                                )
                                .child(div().relative().w_full().child(lines).child(
                                    widgets::scrollbar_overlay(
                                        "ytdlp-preview-scrollbar",
                                        preview_scroll,
                                        theme,
                                    ),
                                )),
                        )
                    })
                    .when(needs_ffmpeg_warning, |card| {
                        card.child(
                            div()
                                .p(px(8.))
                                .bg(theme.surface_hover)
                                .text_size(px(10.))
                                .text_color(theme.warning)
                                .child(crate::i18n::t(lang, "ytdlp.ffmpeg_missing")),
                        )
                    })
                    .when_some(single_url, |card, url| {
                        let url_for_btn = url.clone();
                        let probing = snap.probing_formats;
                        let formats = snap.probed_formats.clone();
                        let selected = snap.selected_format_id.clone();
                        let probe_err = snap.probe_error.clone();
                        card.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(px(10.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.muted)
                                                .child(if probing {
                                                    crate::i18n::t(lang, "ytdlp.probing_formats")
                                                } else {
                                                    crate::i18n::t(lang, "ytdlp.formats_heading")
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id("ytdlp-probe-formats")
                                                .role(Role::Button)
                                                .cursor_pointer()
                                                .px(px(8.))
                                                .h(px(22.))
                                                .flex()
                                                .items_center()
                                                .bg(theme.surface_hover)
                                                .text_size(px(10.))
                                                .text_color(theme.accent)
                                                .child(crate::i18n::t(lang, "ytdlp.probe_formats"))
                                                .on_click(cx.listener(
                                                    move |this, _: &ClickEvent, _window, cx| {
                                                        this.ytdlp
                                                            .probe_single_url_formats(&url_for_btn);
                                                        cx.notify();
                                                    },
                                                )),
                                        ),
                                )
                                .when_some(probe_err, |el, err| {
                                    el.child(
                                        div()
                                            .text_size(px(10.))
                                            .text_color(theme.danger)
                                            .child(widgets::truncate(&err, 90)),
                                    )
                                })
                                .when(!formats.is_empty(), |el| {
                                    let mut fmt_list = div()
                                        .id("ytdlp-probed-formats-list")
                                        .w_full()
                                        .max_h(px(130.))
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.));
                                    for (i, f) in formats.iter().enumerate() {
                                        let fid = f.format_id.clone();
                                        let active = selected.as_deref() == Some(fid.as_str());
                                        fmt_list = fmt_list.child(
                                            div()
                                                .id(("ytdlp-probed-fmt", i))
                                                .role(Role::Button)
                                                .cursor_pointer()
                                                .px(px(8.))
                                                .py(px(4.))
                                                .bg(if active {
                                                    theme.accent_bg()
                                                } else {
                                                    theme.input_bg
                                                })
                                                .text_size(px(10.))
                                                .text_color(if active {
                                                    theme.accent
                                                } else {
                                                    theme.text
                                                })
                                                .child(f.display_label())
                                                .on_click(cx.listener(
                                                    move |this, _: &ClickEvent, _window, cx| {
                                                        this.ytdlp.set_selected_format_id(Some(
                                                            fid.clone(),
                                                        ));
                                                        cx.notify();
                                                    },
                                                )),
                                        );
                                    }
                                    el.child(fmt_list)
                                }),
                        )
                    }),
            );

        // Batch Queue in left column
        let mut queue_section = div().flex().flex_col().gap(px(8.)).child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(crate::i18n::t(lang, "ytdlp.queue_heading")),
        );
        if snap.jobs.is_empty() {
            queue_section = queue_section.child(crate::components::empty_state::view(
                Icon::Download,
                crate::i18n::t(lang, "ytdlp.queue_heading"),
                crate::i18n::t(lang, "ytdlp.empty_queue"),
                None,
                &theme,
            ));
        } else {
            let queue_scroll = self.ytdlp_queue_scroll.clone();
            let mut queue_list = div()
                .id("ytdlp-queue-scroll")
                .w_full()
                .max_h(px(360.))
                .overflow_y_scroll()
                .track_scroll(&queue_scroll)
                .pr(px(10.))
                .flex()
                .flex_col()
                .gap(px(8.));
            for job in &snap.jobs {
                let job_id = job.id;
                let display_title = job.title.as_deref().unwrap_or(&job.url);
                let is_completed = matches!(job.status, JobStatus::Completed);
                let is_active = matches!(job.status, JobStatus::Queued | JobStatus::Running { .. });
                let file_for_play = job.output_file.clone();
                let file_for_dir = job.output_file.clone();
                let out_dir_fallback = job.output_dir.clone();

                let (status_icon, status_label, status_color, pct) = match &job.status {
                    JobStatus::Queued => (
                        Icon::Download,
                        crate::i18n::t(lang, "task.status.queued").to_string(),
                        theme.muted,
                        0.0,
                    ),
                    JobStatus::Running {
                        progress_pct,
                        speed,
                        eta,
                    } => (
                        Icon::RefreshCw,
                        format!(
                            "{progress_pct:.1}% · {speed} · {}",
                            crate::i18n::t(lang, "ytdlp.eta").replace("{eta}", eta)
                        ),
                        theme.accent,
                        *progress_pct,
                    ),
                    JobStatus::Completed => (
                        Icon::CircleCheck,
                        crate::i18n::t(lang, "task.status.completed").to_string(),
                        theme.success,
                        100.0,
                    ),
                    JobStatus::Failed { error } => (
                        Icon::CircleX,
                        widgets::truncate(error, 48),
                        theme.danger,
                        0.0,
                    ),
                    JobStatus::Cancelled => (
                        Icon::Square,
                        crate::i18n::t(lang, "task.status.cancelled").to_string(),
                        theme.muted,
                        0.0,
                    ),
                };

                queue_list = queue_list.child(
                    widgets::card(&theme)
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(10.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .min_w(px(0.))
                                        .flex_1()
                                        .child(icon(status_icon, 14., status_color))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.))
                                                .min_w(px(0.))
                                                .flex_1()
                                                .child(
                                                    div()
                                                        .text_size(px(12.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.text)
                                                        .child(widgets::truncate(display_title, 66)),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.))
                                                        .text_color(status_color)
                                                        .child(format!(
                                                            "#{} · {} · {}",
                                                            job.id,
                                                            job.format.label(),
                                                            status_label
                                                        )),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .when(is_completed, |el| {
                                            el.child(
                                                div()
                                                    .id(("ytdlp-play-job", job_id))
                                                    .role(Role::Button)
                                                    .cursor_pointer()
                                                    .px(px(8.))
                                                    .h(px(22.))
                                                    .flex()
                                                    .items_center()
                                                    .bg(theme.accent_bg())
                                                    .text_size(px(10.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.accent)
                                                    .child("Play")
                                                    .on_click(move |_, _, _| {
                                                        if let Some(fp) = &file_for_play {
                                                            crate::modules::ytdlp::open_with_os(fp);
                                                        } else {
                                                            crate::modules::ytdlp::open_with_os(
                                                                &out_dir_fallback,
                                                            );
                                                        }
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id(("ytdlp-dir-job", job_id))
                                                    .role(Role::Button)
                                                    .cursor_pointer()
                                                    .px(px(8.))
                                                    .h(px(22.))
                                                    .flex()
                                                    .items_center()
                                                    .bg(theme.surface_hover)
                                                    .text_size(px(10.))
                                                    .text_color(theme.text)
                                                    .child("Folder")
                                                    .on_click({
                                                        let fallback = job.output_dir.clone();
                                                        move |_, _, _| {
                                                            crate::modules::ytdlp::reveal_in_folder(
                                                                file_for_dir.as_deref(),
                                                                &fallback,
                                                            );
                                                        }
                                                    }),
                                            )
                                        })
                                        .when(is_active, |el| {
                                            el.child(
                                                div()
                                                    .id(("ytdlp-cancel-job", job_id))
                                                    .role(Role::Button)
                                                    .cursor_pointer()
                                                    .px(px(8.))
                                                    .h(px(22.))
                                                    .flex()
                                                    .items_center()
                                                    .bg(theme.surface_hover)
                                                    .text_size(px(10.))
                                                    .text_color(status_color)
                                                    .child(crate::i18n::t(lang, "common.cancel"))
                                                    .on_click(cx.listener(
                                                        move |this, _: &ClickEvent, _window, cx| {
                                                            let lang = this.settings.language;
                                                            this.open_confirm_dialog(
                                                                DialogKind::CancelYtDlpJob(job_id),
                                                                "dialog.cancel_ytdlp.title",
                                                                crate::i18n::t(
                                                                    lang,
                                                                    "dialog.cancel_ytdlp.body",
                                                                )
                                                                .to_string(),
                                                                "dialog.cancel_ytdlp.confirm",
                                                                true,
                                                                cx,
                                                            );
                                                        },
                                                    )),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            div().w_full().h(px(3.)).bg(theme.surface_hover).child(
                                div()
                                    .h_full()
                                    .w(relative((pct / 100.0).clamp(0.0, 1.0)))
                                    .bg(status_color),
                            ),
                        ),
                );
            }
            queue_section = queue_section.child(div().relative().w_full().child(queue_list).child(
                widgets::scrollbar_overlay("ytdlp-queue-scrollbar", queue_scroll, theme),
            ));
        }
        left_col = left_col.child(queue_section);

        // Compact Right Actions Column
        let out_dir_open = snap.output_dir.clone();
        let right_col = div()
            .w(px(210.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(12.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child("Status"),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(11.))
                            .child(div().text_color(theme.muted).child("yt-dlp"))
                            .child(
                                div()
                                    .text_color(if snap.version.is_some() {
                                        theme.accent
                                    } else {
                                        theme.warning
                                    })
                                    .child(widgets::truncate(&ver_text, 16)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(11.))
                            .child(
                                div()
                                    .text_color(theme.muted)
                                    .child(crate::i18n::t(lang, "ytdlp.queued")),
                            )
                            .child(div().text_color(theme.text).child(snap.queued_count.to_string())),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(11.))
                            .child(
                                div()
                                    .text_color(theme.muted)
                                    .child(crate::i18n::t(lang, "ytdlp.running")),
                            )
                            .child(
                                div()
                                    .text_color(if snap.running_count > 0 {
                                        theme.accent
                                    } else {
                                        theme.text
                                    })
                                    .child(snap.running_count.to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(11.))
                            .child(
                                div()
                                    .text_color(theme.muted)
                                    .child(crate::i18n::t(lang, "ytdlp.completed")),
                            )
                            .child(
                                div()
                                    .text_color(theme.success)
                                    .child(format!("{} / {} err", snap.completed_count, snap.failed_count)),
                            ),
                    ),
            )
            .child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(12.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child("Actions"),
                    )
                    .child(
                        div()
                            .id("ytdlp-retry-failed")
                            .role(Role::Button)
                            .cursor_pointer()
                            .w_full()
                            .px(px(10.))
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .bg(theme.surface_hover)
                            .text_size(px(11.))
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "ytdlp.retry_failed"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.ytdlp.retry_failed();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("ytdlp-cancel-all")
                            .role(Role::Button)
                            .cursor_pointer()
                            .w_full()
                            .px(px(10.))
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .bg(theme.surface_hover)
                            .text_size(px(11.))
                            .text_color(theme.warning)
                            .child(crate::i18n::t(lang, "ytdlp.cancel_all"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                let lang = this.settings.language;
                                this.open_confirm_dialog(
                                    DialogKind::CancelAllYtDlp,
                                    "dialog.cancel_all_ytdlp.title",
                                    crate::i18n::t(lang, "dialog.cancel_all_ytdlp.body")
                                        .to_string(),
                                    "dialog.cancel_task.confirm",
                                    true,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        div()
                            .id("ytdlp-clear-done")
                            .role(Role::Button)
                            .cursor_pointer()
                            .w_full()
                            .px(px(10.))
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .bg(theme.surface_hover)
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, "ytdlp.clear_finished"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                let lang = this.settings.language;
                                this.open_confirm_dialog(
                                    DialogKind::ClearYtDlpFinished,
                                    "dialog.clear_ytdlp.title",
                                    crate::i18n::t(lang, "dialog.clear_ytdlp.body").to_string(),
                                    "dialog.clear_ytdlp.confirm",
                                    false,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        div()
                            .id("ytdlp-open-output-dir")
                            .role(Role::Button)
                            .cursor_pointer()
                            .w_full()
                            .px(px(10.))
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .bg(theme.surface_hover)
                            .text_size(px(11.))
                            .text_color(theme.accent)
                            .child("Open output folder")
                            .on_click(move |_, _, _| {
                                crate::modules::ytdlp::open_with_os(&out_dir_open);
                            }),
                    )
                    .child(
                        div()
                            .id("ytdlp-quick-change-output")
                            .role(Role::Button)
                            .cursor_pointer()
                            .w_full()
                            .px(px(10.))
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .bg(theme.surface_hover)
                            .text_size(px(11.))
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "ytdlp.choose_folder"))
                            .on_click(cx.listener(|_this, _: &ClickEvent, _window, cx| {
                                let options = PathPromptOptions {
                                    files: false,
                                    directories: true,
                                    multiple: false,
                                    prompt: Some("Select output folder".into()),
                                };
                                let rx = cx.prompt_for_paths(options);
                                cx.spawn(async move |this, cx| {
                                    if let Ok(Ok(Some(selected))) = rx.await {
                                        if let Some(dir) = selected.into_iter().next() {
                                            let _ = this.update(cx, |this, cx| {
                                                this.ytdlp.set_output_dir(dir);
                                                cx.notify();
                                            });
                                        }
                                    }
                                })
                                .detach();
                            })),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted)
                    .child(format!("Output:\n{}", snap.output_dir.display())),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(header_actions),
            ))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(14.))
                    .child(left_col)
                    .child(right_col),
            )
    }

    fn ytdlp_history_slideover_body(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use crate::modules::ytdlp::JobStatus;
        let theme = *theme;
        let lang = self.settings.language;
        let snap = self.ytdlp.snapshot();

        if snap.history.is_empty() {
            return crate::components::empty_state::view(
                Icon::Book,
                crate::i18n::t(lang, "ytdlp.history_heading"),
                "No completed downloads yet.",
                None,
                &theme,
            )
            .into_any_element();
        }

        let mut list = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .id("ytdlp-slide-clear-history")
                            .role(Role::Button)
                            .cursor_pointer()
                            .px(px(8.))
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .bg(theme.surface_hover)
                            .text_size(px(11.))
                            .text_color(theme.danger)
                            .child(crate::i18n::t(lang, "ytdlp.clear_history"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                let lang = this.settings.language;
                                this.open_confirm_dialog(
                                    DialogKind::ClearYtDlpHistory,
                                    "dialog.clear_ytdlp_history.title",
                                    crate::i18n::t(lang, "dialog.clear_ytdlp_history.body")
                                        .to_string(),
                                    "common.clear",
                                    true,
                                    cx,
                                );
                            })),
                    ),
            );

        for (idx, item) in snap.history.iter().take(50).enumerate() {
            let label = item.title.as_deref().unwrap_or(&item.url);
            let is_completed = matches!(item.status, JobStatus::Completed);
            let (status_icon, color, status_text) = match &item.status {
                JobStatus::Completed => (
                    Icon::CircleCheck,
                    theme.success,
                    crate::i18n::t(lang, "task.status.completed").to_string(),
                ),
                JobStatus::Failed { error } => (
                    Icon::CircleX,
                    theme.danger,
                    widgets::truncate(error, 42),
                ),
                JobStatus::Cancelled => (
                    Icon::Square,
                    theme.muted,
                    crate::i18n::t(lang, "task.status.cancelled").to_string(),
                ),
                _ => (Icon::Download, theme.muted, String::new()),
            };
            let file_for_play = item.output_file.clone();
            let file_for_dir = item.output_file.clone();
            let fallback = item.output_dir.clone();

            list = list.child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(icon(status_icon, 14., color))
                            .child(
                                div()
                                    .min_w(px(0.))
                                    .flex_1()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(widgets::truncate(label, 48)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(color)
                                    .child(format!("{} · {}", item.format.label(), status_text)),
                            )
                            .when(is_completed, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .id(("ytdlp-hist-play", idx))
                                                .role(Role::Button)
                                                .cursor_pointer()
                                                .px(px(8.))
                                                .h(px(22.))
                                                .flex()
                                                .items_center()
                                                .bg(theme.accent_bg())
                                                .text_size(px(10.))
                                                .text_color(theme.accent)
                                                .child("Play")
                                                .on_click(move |_, _, _| {
                                                    if let Some(fp) = &file_for_play {
                                                        crate::modules::ytdlp::open_with_os(fp);
                                                    } else {
                                                        crate::modules::ytdlp::open_with_os(
                                                            &fallback,
                                                        );
                                                    }
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id(("ytdlp-hist-dir", idx))
                                                .role(Role::Button)
                                                .cursor_pointer()
                                                .px(px(8.))
                                                .h(px(22.))
                                                .flex()
                                                .items_center()
                                                .bg(theme.surface_hover)
                                                .text_size(px(10.))
                                                .text_color(theme.text)
                                                .child("Folder")
                                                .on_click({
                                                    let fb = item.output_dir.clone();
                                                    move |_, _, _| {
                                                        crate::modules::ytdlp::reveal_in_folder(
                                                            file_for_dir.as_deref(),
                                                            &fb,
                                                        );
                                                    }
                                                }),
                                        ),
                                )
                            }),
                    ),
            );
        }

        list.into_any_element()
    }

    fn app_manager_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(crate::modules::ModuleId::AppManager);
        let snap = &self.app_manager;

        let doctor_label = if self.app_mgr_doctor_busy {
            crate::i18n::t(lang, "app_mgr.doctor_running")
        } else {
            crate::i18n::t(lang, "app_mgr.doctor_run")
        };
        let doctor_btn = widgets::loading_icon_button(
            "app-mgr-doctor",
            Icon::ShieldCheck,
            doctor_label,
            self.app_mgr_doctor_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.app_mgr_doctor_busy {
                return;
            }
            this.app_mgr_doctor_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let report = cx
                    .background_executor()
                    .spawn(async move { crate::modules::app_manager::run_native_doctor() })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.app_manager.doctor = Some(report);
                    view.app_mgr_doctor_busy = false;
                    cx.notify();
                });
            })
            .detach();
        }));

        let discover_label = if self.app_mgr_discovery_busy {
            crate::i18n::t(lang, "app_mgr.discover_scanning")
        } else {
            crate::i18n::t(lang, "app_mgr.discover_btn")
        };
        let discover_btn = widgets::loading_icon_button(
            "app-mgr-discover",
            Icon::FolderOpen,
            discover_label,
            self.app_mgr_discovery_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.app_mgr_discovery_busy {
                return;
            }
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(crate::i18n::t(this.settings.language, "app_mgr.discover_btn").into()),
            });
            cx.spawn(async move |this, cx| {
                let Ok(Ok(Some(paths))) = receiver.await else {
                    return;
                };
                let Some(dir) = paths.into_iter().next() else {
                    return;
                };
                let _ = this.update(cx, |view, cx| {
                    view.app_mgr_discovery_busy = true;
                    view.app_mgr_discovery_error = None;
                    cx.notify();
                });
                let result = cx
                    .background_executor()
                    .spawn(async move { crate::modules::app_manager::discover_workspace(&dir) })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.app_mgr_discovery_busy = false;
                    match result {
                        Ok(projects) => {
                            let count = projects.len();
                            view.app_mgr_projects = projects;
                            view.app_mgr_discovery = None;
                            view.showcase_toast(
                                ToastKind::Success,
                                crate::i18n::t(view.settings.language, "app_mgr.scan_count")
                                    .replace("{}", &count.to_string()),
                                cx,
                            );
                        }
                        Err(err) => {
                            view.app_mgr_discovery_error = Some(err.clone());
                            view.showcase_toast(ToastKind::Danger, err, cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }));

        let refresh_label = if self.app_mgr_refresh_busy {
            crate::i18n::t(lang, "win_care.refreshing")
        } else {
            crate::i18n::t(lang, "common.refresh")
        };
        let refresh_btn = widgets::loading_icon_button(
            "app-mgr-refresh",
            Icon::RefreshCw,
            refresh_label,
            self.app_mgr_refresh_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.app_mgr_refresh_busy {
                return;
            }
            this.app_mgr_refresh_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let fresh = cx
                    .background_executor()
                    .spawn(async move {
                        crate::modules::app_manager::AppManagerSnapshot::load_native()
                    })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    let prev_doctor = view.app_manager.doctor.take();
                    view.app_manager = fresh;
                    view.app_manager.doctor = prev_doctor;
                    view.app_mgr_refresh_busy = false;
                    cx.notify();
                });
            })
            .detach();
        }));

        let config_btn = widgets::icon_button(
            "app-mgr-config",
            Icon::Settings,
            crate::i18n::t(lang, "module.settings_btn"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.slideover = Some(SlideoverKind::AppManagerConfig);
            cx.notify();
        }));

        let auto_ports_btn = widgets::icon_button(
            "app-mgr-auto-ports",
            Icon::Wrench,
            crate::i18n::t(lang, "app_mgr.auto_ports"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            let changed = crate::modules::app_manager::auto_assign_ports(
                &this.app_mgr_projects,
                &mut this.app_mgr_deploy_configs,
                this.app_mgr_ws.prod_port_offset,
            );
            if let Some(p) = &this.paths {
                let _ = crate::modules::app_manager::save_deploy_configs(
                    &p.data,
                    &this.app_mgr_deploy_configs,
                );
            }
            this.showcase_toast(
                ToastKind::Success,
                crate::i18n::t(this.settings.language, "app_mgr.auto_ports_done")
                    .replace("{}", &changed.to_string()),
                cx,
            );
            cx.notify();
        }));

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(auto_ports_btn)
            .child(discover_btn)
            .child(doctor_btn)
            .child(config_btn)
            .child(refresh_btn)
            .into_any_element();

        let doctor_summary = match &snap.doctor {
            Some(r) if r.is_healthy() => crate::i18n::t(lang, "app_mgr.doctor_healthy"),
            Some(_) => crate::i18n::t(lang, "app_mgr.doctor_issues"),
            None => crate::i18n::t(lang, "app_mgr.doctor_pending"),
        };
        let active_ports = snap.active_port_count();

        let doctor_color = match &snap.doctor {
            Some(r) if r.is_healthy() => theme.success,
            Some(_) => theme.warning,
            None => theme.muted,
        };
        let mut status_strip = div()
            .id("app-mgr-status-strip")
            .cursor_pointer()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(12.))
            .py(px(8.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.r(8.))
            .hover(|s| s.bg(theme.bg_alt))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.slideover = Some(SlideoverKind::AppManagerConfig);
                cx.notify();
            }));

        let left_stats = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(14.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.accent)
                    .child(format!("{} dự án", self.app_mgr_projects.len())),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(if active_ports > 0 {
                        theme.success
                    } else {
                        theme.muted
                    })
                    .child(format!(
                        "{}: {active_ports}/{}",
                        crate::i18n::t(lang, "app_mgr.active_ports"),
                        snap.ports.len()
                    )),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(doctor_color)
                    .child(format!("Doctor: {doctor_summary}")),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(format!("v{}", snap.schema_version)),
            );
        status_strip = status_strip
            .child(left_stats)
            .child(icon(Icon::ChevronRight, 14.0, theme.muted));

        let sum = crate::modules::app_manager::summarize_runs(&self.app_mgr_runs);
        let proc_strip = div()
            .id("app-mgr-proc-strip")
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(8.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.r(8.))
            .hover(|s| s.bg(theme.bg_alt))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.slideover = Some(SlideoverKind::AppManagerProcesses);
                cx.notify();
            }))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(crate::i18n::t(lang, "app_mgr.proc_summary")),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if sum.running > 0 {
                        theme.warning
                    } else {
                        theme.muted
                    })
                    .child(format!("● {}", sum.running)),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if sum.success > 0 {
                        theme.success
                    } else {
                        theme.muted
                    })
                    .child(format!("✓ {}", sum.success)),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if sum.failed > 0 {
                        theme.danger
                    } else {
                        theme.muted
                    })
                    .child(format!("✗ {}", sum.failed)),
            )
            .child(icon(Icon::ChevronRight, 14.0, theme.muted));

        let top_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w(px(320.)).child(status_strip))
            .child(proc_strip);

        let mut root = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(header_actions),
            ))
            .child(top_bar);

        if let Some(err) = &snap.error {
            root = root.child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .p(px(14.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.danger)
                            .child(crate::i18n::t(lang, "app_mgr.load_error")),
                    )
                    .child(
                        div()
                            .min_w(px(0.))
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(widgets::truncate(err, 100)),
                    ),
            );
        }

        if snap.apps.is_empty() && self.app_mgr_projects.is_empty() {
            root = root.child(crate::components::empty_state::view(
                Icon::Package,
                crate::i18n::t(lang, "app_mgr.empty_title"),
                crate::i18n::t(lang, "app_mgr.empty_desc"),
                None,
                &theme,
            ));
        } else if !snap.apps.is_empty() {
            let mut list = div().flex().flex_col().gap(px(8.));
            for app in &snap.apps {
                list = list.child(
                    widgets::card(&theme)
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .p(px(12.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(app.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(theme.muted)
                                        .child(app.source_root.display().to_string()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.accent)
                                        .child(format!("{:?}", app.stack.kind)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(theme.muted)
                                        .child(app.id.as_str().to_string()),
                                ),
                        ),
                );
            }
            root = root.child(list);
        }

        // Ports are displayed compactly inside the clickable status strip above.

        if let Some(err) = &self.app_mgr_discovery_error {
            root = root.child(
                widgets::card(&theme).p(px(12.)).child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.danger)
                        .child(err.clone()),
                ),
            );
        }

        // Process summary now sits compactly side-by-side with the top status strip
        // and opens `SlideoverKind::AppManagerProcesses` on click.

        if !self.app_mgr_projects.is_empty() {
            let list_max_h = (self.viewport_height - 305.0).max(240.0);
            let mut proj_rows = div()
                .id("app-mgr-projects-scroll")
                .w_full()
                .max_h(px(list_max_h))
                .overflow_y_scroll()
                .track_scroll(&self.app_mgr_projects_scroll)
                .flex()
                .flex_col()
                .gap(px(6.))
                .pr(px(8.));
            let proj_header = div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(
                            crate::i18n::t(lang, "app_mgr.scan_count")
                                .replace("{}", &self.app_mgr_projects.len().to_string()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(crate::i18n::t(lang, "app_mgr.deploy_note")),
                );
            for proj in &self.app_mgr_projects {
                let key = proj.path.display().to_string();
                let cfg = self
                    .app_mgr_deploy_configs
                    .get(&key)
                    .cloned()
                    .unwrap_or_else(|| crate::modules::app_manager::AppDeployConfig {
                        prod_dir: String::new(),
                        dev_command: proj.dev_command.clone(),
                        build_command: proj.build_command.clone(),
                        dev_port: None,
                        last_built_at: None,
                    });
                let prod_dir_opt = crate::modules::app_manager::effective_prod_dir(
                    &self.app_mgr_ws,
                    &cfg,
                    &proj.name,
                );
                let prod_ready = prod_dir_opt
                    .as_deref()
                    .is_some_and(crate::modules::app_manager::is_prod_ready);
                let is_deploying = self.app_mgr_deploy_busy.as_deref() == Some(key.as_str());
                let menu_open = self.app_mgr_open_menu.as_deref() == Some(key.as_str());

                let stack_label = proj
                    .stacks
                    .iter()
                    .map(crate::modules::app_manager::format_stack_suggestion)
                    .collect::<Vec<_>>()
                    .join(" · ");
                let display_dev_port = cfg
                    .dev_port
                    .or_else(|| crate::modules::app_manager::suggested_dev_port(&proj.stacks));
                let display_prod_port = crate::modules::app_manager::effective_prod_port(
                    display_dev_port,
                    self.app_mgr_ws.prod_port_offset,
                );
                let port_badge_text = match (display_dev_port, display_prod_port) {
                    (Some(dp), Some(pp)) => Some(format!("Dev :{dp} · Prod :{pp}")),
                    _ => None,
                };

                let active_dev_run = self
                    .app_mgr_runs
                    .iter()
                    .rev()
                    .find(|r| {
                        r.app_key == key
                            && r.kind == crate::modules::app_manager::ProcessRunKind::Dev
                            && matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running)
                    })
                    .cloned();
                let active_prod_run = self
                    .app_mgr_runs
                    .iter()
                    .rev()
                    .find(|r| {
                        r.app_key == key
                            && r.kind == crate::modules::app_manager::ProcessRunKind::Prod
                            && matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running)
                    })
                    .cloned();
                let latest_run = active_prod_run
                    .clone()
                    .or_else(|| active_dev_run.clone())
                    .or_else(|| {
                        self.app_mgr_runs
                            .iter()
                            .rev()
                            .find(|r| r.app_key == key)
                            .cloned()
                    });
                let log_btn_opt = latest_run.as_ref().map(|r| {
                    let lp = r.log_path.clone();
                    let lt = format!("{} ({})", r.app_name, r.kind.label());
                    widgets::icon_button(
                        format!("am-log-{}", proj.name),
                        Icon::FileText,
                        crate::i18n::t(lang, "app_mgr.open_log"),
                        &theme,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, _cx| {
                        let shell = crate::services::shell::resolve_shell(
                            &this.settings.preferred_shell,
                            &this.detected_shells,
                        );
                        crate::services::shell::open_log_tail_window(shell.as_ref(), &lp, &lt);
                    }))
                });

                let run_ram_text = latest_run.as_ref().and_then(|r| {
                    if !matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running) {
                        return None;
                    }
                    let pid = r.pid?;
                    let bytes = crate::modules::app_manager::query_process_tree_memory_bytes(pid)?;
                    Some(crate::modules::windows_care::format_bytes(bytes, false))
                });
                let (status_icon, status_text, status_color) = if is_deploying {
                    (
                        Some(Icon::Package),
                        crate::i18n::t(lang, "app_mgr.building_deploy"),
                        theme.warning,
                    )
                } else if let Some(r) = &latest_run {
                    match &r.status {
                        crate::modules::app_manager::ProcessRunStatus::Running => match r.kind {
                            crate::modules::app_manager::ProcessRunKind::Dev => (
                                Some(Icon::Rocket),
                                crate::i18n::t(lang, "app_mgr.running_dev"),
                                theme.accent,
                            ),
                            crate::modules::app_manager::ProcessRunKind::Prod => (
                                Some(Icon::ShieldCheck),
                                crate::i18n::t(lang, "app_mgr.running_prod"),
                                theme.success,
                            ),
                            crate::modules::app_manager::ProcessRunKind::BuildDeploy => (
                                Some(Icon::Package),
                                crate::i18n::t(lang, "app_mgr.building_deploy"),
                                theme.warning,
                            ),
                        },
                        crate::modules::app_manager::ProcessRunStatus::Error(_) => (
                            Some(Icon::CircleX),
                            crate::i18n::t(lang, "app_mgr.doctor_issues"),
                            theme.danger,
                        ),
                        crate::modules::app_manager::ProcessRunStatus::Success => {
                            if prod_ready {
                                (
                                    Some(Icon::CircleCheck),
                                    crate::i18n::t(lang, "app_mgr.prod_ready"),
                                    theme.success,
                                )
                            } else {
                                (
                                    None,
                                    crate::i18n::t(lang, "app_mgr.prod_missing"),
                                    theme.muted,
                                )
                            }
                        }
                    }
                } else if prod_ready {
                    (
                        Some(Icon::CircleCheck),
                        crate::i18n::t(lang, "app_mgr.prod_ready"),
                        theme.success,
                    )
                } else {
                    (
                        None,
                        crate::i18n::t(lang, "app_mgr.prod_missing"),
                        theme.muted,
                    )
                };

                let dev_path = proj.path.clone();
                let dev_title = proj.name.clone();
                let dev_cmd = cfg.dev_command.clone();
                let run_prod_dir = prod_dir_opt.clone();

                let dev_ram_text = active_dev_run.as_ref().and_then(|r| {
                    let pid = r.pid?;
                    let b = crate::modules::app_manager::query_process_tree_memory_bytes(pid)?;
                    Some(crate::modules::windows_care::format_bytes(b, false))
                });
                let prod_ram_text = active_prod_run.as_ref().and_then(|r| {
                    let pid = r.pid?;
                    let b = crate::modules::app_manager::query_process_tree_memory_bytes(pid)?;
                    Some(crate::modules::windows_care::format_bytes(b, false))
                });
                let primary_btn_opt = if active_dev_run.is_some() || active_prod_run.is_some() {
                    None
                } else if prod_ready {
                    let pd = run_prod_dir.clone();
                    let p_name = proj.name.clone();
                    let p_key = key.clone();
                    let p_port = display_prod_port;
                    Some(
                        widgets::icon_button(
                            format!("am-primary-{}", proj.name),
                            Icon::Rocket,
                            crate::i18n::t(lang, "app_mgr.run_prod"),
                            &theme,
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let Some(dir) = &pd else {
                                this.showcase_toast(
                                    ToastKind::Danger,
                                    crate::i18n::t(this.settings.language, "app_mgr.need_prod_dir"),
                                    cx,
                                );
                                return;
                            };
                            let lp = crate::modules::app_manager::app_log_path(
                                this.paths.as_ref().map(|p| p.data.as_path()),
                                &p_name,
                                crate::modules::app_manager::ProcessRunKind::Prod,
                            );
                            match crate::modules::app_manager::run_prod_executable_with_options(
                                dir,
                                p_port,
                                this.app_mgr_ws.hide_cmd,
                                Some(&lp),
                            ) {
                                Ok((msg, pid)) => {
                                    let run_id = this.app_mgr_next_run_id;
                                    this.app_mgr_next_run_id += 1;
                                    this.app_mgr_runs.push(
                                        crate::modules::app_manager::ProcessRunRecord {
                                            id: run_id,
                                            app_name: p_name.clone(),
                                            app_key: p_key.clone(),
                                            kind: crate::modules::app_manager::ProcessRunKind::Prod,
                                            status: if pid.is_some() {
                                                crate::modules::app_manager::ProcessRunStatus::Running
                                            } else {
                                                crate::modules::app_manager::ProcessRunStatus::Success
                                            },
                                            log_path: lp,
                                            started_at: crate::modules::license_center::utc_now_iso8601(),
                                            finished_at: None,
                                            exit_code: None,
                                            pid,
                                        },
                                    );
                                    if let Some(p) = &this.paths {
                                        crate::modules::app_manager::save_running_procs(
                                            &p.data,
                                            &this.app_mgr_runs,
                                        );
                                    }
                                    this.showcase_toast(ToastKind::Success, msg, cx);
                                }
                                Err(err) => this.showcase_toast(ToastKind::Danger, err, cx),
                            }
                            cx.notify();
                        })),
                    )
                } else {
                    let dp = dev_path.clone();
                    let dt = dev_title.clone();
                    let dc = dev_cmd.clone();
                    Some(
                        widgets::icon_button(
                            format!("am-primary-{}", proj.name),
                            Icon::Rocket,
                            crate::i18n::t(lang, "app_mgr.run_dev"),
                            &theme,
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            if this.app_mgr_ws.hide_cmd {
                                let lp = crate::modules::app_manager::app_log_path(
                                    this.paths.as_ref().map(|p| p.data.as_path()),
                                    &dt,
                                    crate::modules::app_manager::ProcessRunKind::Dev,
                                );
                                match crate::modules::app_manager::spawn_hidden_to_log(&dp, &dc, &lp) {
                                    Ok(pid) => {
                                        let run_id = this.app_mgr_next_run_id;
                                        this.app_mgr_next_run_id += 1;
                                        this.app_mgr_runs.push(
                                            crate::modules::app_manager::ProcessRunRecord {
                                                id: run_id,
                                                app_name: dt.clone(),
                                                app_key: dp.display().to_string(),
                                                kind: crate::modules::app_manager::ProcessRunKind::Dev,
                                                status: crate::modules::app_manager::ProcessRunStatus::Running,
                                                log_path: lp,
                                                started_at: crate::modules::license_center::utc_now_iso8601(),
                                                finished_at: None,
                                                exit_code: None,
                                                pid: Some(pid),
                                            },
                                        );
                                        if let Some(p) = &this.paths {
                                            crate::modules::app_manager::save_running_procs(
                                                &p.data,
                                                &this.app_mgr_runs,
                                            );
                                        }
                                        this.showcase_toast(
                                            ToastKind::Info,
                                            format!("Started {dt} (PID {pid})"),
                                            cx,
                                        );
                                    }
                                    Err(err) => this.showcase_toast(ToastKind::Danger, err, cx),
                                }
                            } else {
                                crate::modules::app_manager::launch_command_in_terminal(&dp, &dt, &dc);
                            }
                            cx.notify();
                        })),
                    )
                };

                let menu_key = key.clone();
                let more_btn = widgets::icon_button(
                    format!("am-more-{}", proj.name),
                    Icon::Ellipsis,
                    "...",
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    if this.app_mgr_open_menu.as_deref() == Some(menu_key.as_str())
                        && this.app_mgr_menu_pos.is_none()
                    {
                        this.app_mgr_open_menu = None;
                    } else {
                        this.app_mgr_open_menu = Some(menu_key.clone());
                        this.app_mgr_menu_pos = None;
                    }
                    cx.notify();
                }));

                let menu_item = |id: String, label: &'static str, color: Hsla| {
                    div()
                        .id(id)
                        .cursor_pointer()
                        .w_full()
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(theme.r(4.))
                        .hover(|s| s.bg(theme.bg_alt))
                        .text_size(px(12.))
                        .text_color(color)
                        .child(crate::i18n::t(lang, label))
                };

                let has_custom_prod = !cfg.prod_dir.trim().is_empty();
                let source_built = crate::modules::app_manager::has_source_build(&proj.path);
                let build_only_key = key.clone();
                let build_only_name = proj.name.clone();
                let build_only_src = proj.path.clone();
                let build_only_cmd = cfg.build_command.clone();
                let run_src_name = proj.name.clone();
                let run_src_key = key.clone();
                let run_src_port = display_prod_port;
                let run_src_path = proj.path.clone();
                let copy_src = proj.path.clone();
                let copy_dst = prod_dir_opt.clone();
                let reset_key = key.clone();
                let reset_dev = cfg.dev_command.clone();
                let reset_build = cfg.build_command.clone();

                let port_modal_key = key.clone();
                let port_modal_name = proj.name.clone();
                let port_modal_cfg = cfg.clone();
                let port_modal_base = display_dev_port.unwrap_or(3000);

                let src_open = proj.path.clone();
                let prod_open = prod_dir_opt.clone();
                let prod_name_m = proj.name.clone();
                let prod_key_m = key.clone();
                let prod_port_m = display_prod_port;
                let prod_run_menu = prod_dir_opt.clone();
                let dev_name_for_log = proj.name.clone();
                let dev_key_for_log = key.clone();
                let dev_path_m = proj.path.clone();
                let dev_cmd_m = cfg.dev_command.clone();
                let deploy_name = proj.name.clone();
                let deploy_key = key.clone();
                let deploy_src = proj.path.clone();
                let deploy_dst = prod_dir_opt.clone();
                let deploy_build_cmd = cfg.build_command.clone();
                let deploy_dev_cmd = cfg.dev_command.clone();
                let custom_key = key.clone();
                let custom_dev = cfg.dev_command.clone();
                let custom_build = cfg.build_command.clone();

                let dev_stop_info = active_dev_run
                    .as_ref()
                    .and_then(|r| r.pid.map(|pid| (r.id, pid)));
                let prod_stop_info = active_prod_run
                    .as_ref()
                    .and_then(|r| r.pid.map(|pid| (r.id, pid)));
                let dev_open_port = if active_dev_run.is_some() {
                    display_dev_port
                } else {
                    None
                };
                let prod_open_port = if active_prod_run.is_some() {
                    display_prod_port
                } else {
                    None
                };
                let dev_item_label = if dev_stop_info.is_some() {
                    "app_mgr.stop_dev"
                } else {
                    "app_mgr.run_dev_hidden"
                };
                let dev_item_color = if dev_stop_info.is_some() {
                    theme.danger
                } else {
                    theme.text
                };
                let prod_item_label = if prod_stop_info.is_some() {
                    "app_mgr.stop_prod"
                } else {
                    "app_mgr.run_prod"
                };
                let prod_item_color = if prod_stop_info.is_some() {
                    theme.danger
                } else if prod_ready {
                    theme.success
                } else {
                    theme.muted
                };

                let mut more_wrap = div().relative().child(more_btn);
                if menu_open {
                    let menu_anchor =
                        crate::components::dropdown_menu::anchored_at(self.app_mgr_menu_pos);
                    let popover = deferred(
                        menu_anchor
                            .child(
                                div()
                                    .w(px(210.))
                                    .p(px(4.))
                                    .bg(theme.surface)
                                    .border_1()
                                    .border_color(theme.border_strong)
                                    .rounded(theme.r(8.))
                                    .when(theme.shadows_enabled, |s| s.shadow_lg())
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .when_some(dev_open_port, |d, port| {
                                        let label_txt = format!("Mở trình duyệt Dev (:{port})");
                                        d.child(
                                            div()
                                                .id(format!("am-m-open-dev-{}", proj.name))
                                                .cursor_pointer()
                                                .w_full()
                                                .px(px(10.))
                                                .py(px(7.))
                                                .rounded(theme.r(4.))
                                                .hover(|s| s.bg(theme.bg_alt))
                                                .text_size(px(12.))
                                                .text_color(theme.accent)
                                                .child(label_txt)
                                                .on_click(cx.listener(
                                                    move |this, _: &ClickEvent, _, cx| {
                                                        this.app_mgr_open_menu = None;
                                                        this.app_mgr_menu_pos = None;
                                                        if let Err(err) =
                                                            crate::modules::app_manager::open_localhost_port(
                                                                port,
                                                            )
                                                        {
                                                            this.showcase_toast(
                                                                ToastKind::Danger,
                                                                err,
                                                                cx,
                                                            );
                                                        }
                                                        cx.notify();
                                                    },
                                                )),
                                        )
                                    })
                                    .when_some(prod_open_port, |d, port| {
                                        let label_txt = format!("Mở trình duyệt Prod (:{port})");
                                        d.child(
                                            div()
                                                .id(format!("am-m-open-prod-{}", proj.name))
                                                .cursor_pointer()
                                                .w_full()
                                                .px(px(10.))
                                                .py(px(7.))
                                                .rounded(theme.r(4.))
                                                .hover(|s| s.bg(theme.bg_alt))
                                                .text_size(px(12.))
                                                .text_color(theme.success)
                                                .child(label_txt)
                                                .on_click(cx.listener(
                                                    move |this, _: &ClickEvent, _, cx| {
                                                        this.app_mgr_open_menu = None;
                                                        this.app_mgr_menu_pos = None;
                                                        if let Err(err) =
                                                            crate::modules::app_manager::open_localhost_port(
                                                                port,
                                                            )
                                                        {
                                                            this.showcase_toast(
                                                                ToastKind::Danger,
                                                                err,
                                                                cx,
                                                            );
                                                        }
                                                        cx.notify();
                                                    },
                                                )),
                                        )
                                    })
                                    .child(menu_item(format!("am-m-dev-{}", proj.name), dev_item_label, dev_item_color).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.app_mgr_open_menu = None;
                                            if let Some((run_id, pid)) = dev_stop_info {
                                                let res = crate::modules::app_manager::kill_process_tree(pid);
                                                if let Some(rec) = this.app_mgr_runs.iter_mut().find(|r| r.id == run_id) {
                                                    rec.finished_at = Some(crate::modules::license_center::utc_now_iso8601());
                                                    rec.pid = None;
                                                    rec.status = crate::modules::app_manager::ProcessRunStatus::Success;
                                                }
                                                if let Some(p) = &this.paths {
                                                    crate::modules::app_manager::save_running_procs(&p.data, &this.app_mgr_runs);
                                                }
                                                match res {
                                                    Ok(()) => this.showcase_toast(ToastKind::Info, crate::i18n::t(this.settings.language, "app_mgr.stopped").replace("{}", &pid.to_string()), cx),
                                                    Err(err) => this.showcase_toast(ToastKind::Danger, err, cx),
                                                }
                                                cx.notify();
                                                return;
                                            }
                                            if this.app_mgr_runs.iter().any(|r| {
                                                r.app_key == dev_key_for_log
                                                    && r.kind == crate::modules::app_manager::ProcessRunKind::Dev
                                                    && matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running)
                                            }) {
                                                this.showcase_toast(
                                                    ToastKind::Warning,
                                                    format!("{dev_name_for_log} Dev is already running."),
                                                    cx,
                                                );
                                                cx.notify();
                                                return;
                                            }
                                            let run_id = this.app_mgr_next_run_id;
                                            this.app_mgr_next_run_id += 1;
                                            let log_path = crate::modules::app_manager::app_log_path(
                                                this.paths.as_ref().map(|p| p.data.as_path()),
                                                &dev_name_for_log,
                                                crate::modules::app_manager::ProcessRunKind::Dev,
                                            );
                                            if this.app_mgr_ws.hide_cmd {
                                                match crate::modules::app_manager::spawn_hidden_to_log(
                                                    &dev_path_m,
                                                    &dev_cmd_m,
                                                    &log_path,
                                                ) {
                                                    Ok(pid) => {
                                                        this.app_mgr_runs.push(
                                                            crate::modules::app_manager::ProcessRunRecord {
                                                                id: run_id,
                                                                app_name: dev_name_for_log.clone(),
                                                                app_key: dev_key_for_log.clone(),
                                                                kind: crate::modules::app_manager::ProcessRunKind::Dev,
                                                                status: crate::modules::app_manager::ProcessRunStatus::Running,
                                                                log_path,
                                                                started_at: crate::modules::license_center::utc_now_iso8601(),
                                                                finished_at: None,
                                                                exit_code: None,
                                                                pid: Some(pid),
                                                            },
                                                        );
                                                        if let Some(p) = &this.paths {
                                                            crate::modules::app_manager::save_running_procs(
                                                                &p.data,
                                                                &this.app_mgr_runs,
                                                            );
                                                        }
                                                        this.showcase_toast(
                                                            ToastKind::Info,
                                                            format!("Started {dev_name_for_log} Dev (PID {pid})"),
                                                            cx,
                                                        );
                                                    }
                                                    Err(err) => {
                                                        this.showcase_toast(ToastKind::Danger, err, cx);
                                                    }
                                                }
                                                cx.notify();
                                            } else {
                                                crate::modules::app_manager::launch_command_in_terminal(
                                                    &dev_path_m,
                                                    &dev_name_for_log,
                                                    &dev_cmd_m,
                                                );
                                                this.app_mgr_runs.push(
                                                    crate::modules::app_manager::ProcessRunRecord {
                                                        id: run_id,
                                                        app_name: dev_name_for_log.clone(),
                                                        app_key: dev_key_for_log.clone(),
                                                        kind: crate::modules::app_manager::ProcessRunKind::Dev,
                                                        status: crate::modules::app_manager::ProcessRunStatus::Success,
                                                        log_path,
                                                        started_at: crate::modules::license_center::utc_now_iso8601(),
                                                        finished_at: Some(crate::modules::license_center::utc_now_iso8601()),
                                                        exit_code: None,
                                                        pid: None,
                                                    },
                                                );
                                                cx.notify();
                                            }
                                        }),
                                    ))
                                    .child(menu_item(format!("am-m-prod-{}", proj.name), prod_item_label, prod_item_color).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.app_mgr_open_menu = None;
                                            if let Some((run_id, pid)) = prod_stop_info {
                                                let res = crate::modules::app_manager::kill_process_tree(pid);
                                                if let Some(rec) = this.app_mgr_runs.iter_mut().find(|r| r.id == run_id) {
                                                    rec.finished_at = Some(crate::modules::license_center::utc_now_iso8601());
                                                    rec.pid = None;
                                                    rec.status = crate::modules::app_manager::ProcessRunStatus::Success;
                                                }
                                                if let Some(p) = &this.paths {
                                                    crate::modules::app_manager::save_running_procs(&p.data, &this.app_mgr_runs);
                                                }
                                                match res {
                                                    Ok(()) => this.showcase_toast(ToastKind::Info, crate::i18n::t(this.settings.language, "app_mgr.stopped").replace("{}", &pid.to_string()), cx),
                                                    Err(err) => this.showcase_toast(ToastKind::Danger, err, cx),
                                                }
                                                cx.notify();
                                                return;
                                            }
                                            match &prod_run_menu {
                                                Some(dir) => {
                                                    if this.app_mgr_runs.iter().any(|r| {
                                                        r.app_key == prod_key_m
                                                            && r.kind == crate::modules::app_manager::ProcessRunKind::Prod
                                                            && matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running)
                                                    }) {
                                                        this.showcase_toast(
                                                            ToastKind::Warning,
                                                            format!("{prod_name_m} Prod is already running."),
                                                            cx,
                                                        );
                                                        cx.notify();
                                                        return;
                                                    }
                                                    let lp = crate::modules::app_manager::app_log_path(
                                                        this.paths.as_ref().map(|p| p.data.as_path()),
                                                        &prod_name_m,
                                                        crate::modules::app_manager::ProcessRunKind::Prod,
                                                    );
                                                    match crate::modules::app_manager::run_prod_executable_with_options(
                                                        dir,
                                                        prod_port_m,
                                                        this.app_mgr_ws.hide_cmd,
                                                        Some(&lp),
                                                    ) {
                                                        Ok((msg, pid)) => {
                                                            let run_id = this.app_mgr_next_run_id;
                                                            this.app_mgr_next_run_id += 1;
                                                            this.app_mgr_runs.push(
                                                                crate::modules::app_manager::ProcessRunRecord {
                                                                    id: run_id,
                                                                    app_name: prod_name_m.clone(),
                                                                    app_key: prod_key_m.clone(),
                                                                    kind: crate::modules::app_manager::ProcessRunKind::Prod,
                                                                    status: if pid.is_some() {
                                                                        crate::modules::app_manager::ProcessRunStatus::Running
                                                                    } else {
                                                                        crate::modules::app_manager::ProcessRunStatus::Success
                                                                    },
                                                                    log_path: lp,
                                                                    started_at: crate::modules::license_center::utc_now_iso8601(),
                                                                    finished_at: None,
                                                                    exit_code: None,
                                                                    pid,
                                                                },
                                                            );
                                                            this.showcase_toast(ToastKind::Success, msg, cx);
                                                        }
                                                        Err(err) => this.showcase_toast(ToastKind::Danger, err, cx),
                                                    }
                                                },
                                                None => this.showcase_toast(
                                                    ToastKind::Danger,
                                                    crate::i18n::t(this.settings.language, "app_mgr.need_prod_dir"),
                                                    cx,
                                                ),
                                            }
                                            cx.notify();
                                        }),
                                    ))
                                    .child(menu_item(format!("am-m-bonly-{}", proj.name), "app_mgr.build_only", theme.text).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.app_mgr_open_menu = None;
                                            if this.app_mgr_deploy_busy.is_some() {
                                                cx.notify();
                                                return;
                                            }
                                            let bk = build_only_key.clone();
                                            let bn = build_only_name.clone();
                                            let src = build_only_src.clone();
                                            let bc = build_only_cmd.clone();
                                            let run_id = this.app_mgr_next_run_id;
                                            this.app_mgr_next_run_id += 1;
                                            let log_path = crate::modules::app_manager::app_log_path(
                                                this.paths.as_ref().map(|p| p.data.as_path()),
                                                &bn,
                                                crate::modules::app_manager::ProcessRunKind::BuildDeploy,
                                            );
                                            this.app_mgr_runs.push(crate::modules::app_manager::ProcessRunRecord {
                                                id: run_id,
                                                app_name: bn,
                                                app_key: bk.clone(),
                                                kind: crate::modules::app_manager::ProcessRunKind::BuildDeploy,
                                                status: crate::modules::app_manager::ProcessRunStatus::Running,
                                                log_path: log_path.clone(),
                                                started_at: crate::modules::license_center::utc_now_iso8601(),
                                                finished_at: None,
                                                exit_code: None,
                                                pid: None,
                                            });
                                            this.app_mgr_deploy_busy = Some(bk);
                                            cx.notify();
                                            cx.spawn(async move |this, cx| {
                                                let res = cx
                                                    .background_executor()
                                                    .spawn(async move {
                                                        crate::modules::app_manager::build_only_logged(
                                                            &src, &bc, &log_path,
                                                        )
                                                    })
                                                    .await;
                                                let _ = this.update(cx, |view, cx| {
                                                    view.app_mgr_deploy_busy = None;
                                                    if let Some(rec) = view.app_mgr_runs.iter_mut().find(|r| r.id == run_id) {
                                                        rec.finished_at = Some(crate::modules::license_center::utc_now_iso8601());
                                                        match &res {
                                                            Ok(_) => {
                                                                rec.exit_code = Some(0);
                                                                rec.status = crate::modules::app_manager::ProcessRunStatus::Success;
                                                            }
                                                            Err(err) => {
                                                                rec.status = crate::modules::app_manager::ProcessRunStatus::Error(err.clone());
                                                            }
                                                        }
                                                    }
                                                    match res {
                                                        Ok(msg) => view.showcase_toast(ToastKind::Success, msg, cx),
                                                        Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }),
                                    ))
                                    .child(menu_item(format!("am-m-rsrc-{}", proj.name), "app_mgr.run_source_build", if source_built { theme.success } else { theme.muted }).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.app_mgr_open_menu = None;
                                            this.app_mgr_menu_pos = None;
                                            let lp = crate::modules::app_manager::app_log_path(
                                                this.paths.as_ref().map(|p| p.data.as_path()),
                                                &run_src_name,
                                                crate::modules::app_manager::ProcessRunKind::Prod,
                                            );
                                            match crate::modules::app_manager::run_prod_executable_with_options(
                                                &run_src_path,
                                                run_src_port,
                                                this.app_mgr_ws.hide_cmd,
                                                Some(&lp),
                                            ) {
                                                Ok((msg, pid)) => {
                                                    let run_id = this.app_mgr_next_run_id;
                                                    this.app_mgr_next_run_id += 1;
                                                    this.app_mgr_runs.push(
                                                        crate::modules::app_manager::ProcessRunRecord {
                                                            id: run_id,
                                                            app_name: format!("{run_src_name} (src)"),
                                                            app_key: run_src_key.clone(),
                                                            kind: crate::modules::app_manager::ProcessRunKind::Prod,
                                                            status: if pid.is_some() {
                                                                crate::modules::app_manager::ProcessRunStatus::Running
                                                            } else {
                                                                crate::modules::app_manager::ProcessRunStatus::Success
                                                            },
                                                            log_path: lp,
                                                            started_at: crate::modules::license_center::utc_now_iso8601(),
                                                            finished_at: None,
                                                            exit_code: None,
                                                            pid,
                                                        },
                                                    );
                                                    if let Some(p) = &this.paths {
                                                        crate::modules::app_manager::save_running_procs(
                                                            &p.data,
                                                            &this.app_mgr_runs,
                                                        );
                                                    }
                                                    this.showcase_toast(ToastKind::Success, msg, cx);
                                                }
                                                Err(err) => this.showcase_toast(ToastKind::Danger, err, cx),
                                            }
                                            cx.notify();
                                        }),
                                    ))
                                    .child(menu_item(format!("am-m-copy-{}", proj.name), "app_mgr.copy_to_prod", if source_built { theme.text } else { theme.muted }).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.app_mgr_open_menu = None;
                                            let Some(dst) = copy_dst.clone() else {
                                                this.showcase_toast(
                                                    ToastKind::Danger,
                                                    crate::i18n::t(this.settings.language, "app_mgr.need_prod_dir"),
                                                    cx,
                                                );
                                                cx.notify();
                                                return;
                                            };
                                            let src = copy_src.clone();
                                            cx.spawn(async move |this, cx| {
                                                let res = cx
                                                    .background_executor()
                                                    .spawn(async move {
                                                        crate::modules::app_manager::copy_build_to_deploy_dir(&src, &dst)
                                                    })
                                                    .await;
                                                let _ = this.update(cx, |view, cx| {
                                                    match res {
                                                        Ok(msg) => view.showcase_toast(ToastKind::Success, msg, cx),
                                                        Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }),
                                    ))
                                    .child(menu_item(format!("am-m-deploy-{}", proj.name), "app_mgr.build_deploy_prod", theme.accent).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.app_mgr_open_menu = None;
                                            let Some(dst) = deploy_dst.clone() else {
                                                this.showcase_toast(
                                                    ToastKind::Danger,
                                                    crate::i18n::t(this.settings.language, "app_mgr.need_prod_dir"),
                                                    cx,
                                                );
                                                cx.notify();
                                                return;
                                            };
                                            if this.app_mgr_deploy_busy.is_some() {
                                                cx.notify();
                                                return;
                                            }
                                            let dk = deploy_key.clone();
                                            let dn = deploy_name.clone();
                                            let src = deploy_src.clone();
                                            let bc = deploy_build_cmd.clone();
                                            let dc = deploy_dev_cmd.clone();
                                            let run_id = this.app_mgr_next_run_id;
                                            this.app_mgr_next_run_id += 1;
                                            let log_path = crate::modules::app_manager::app_log_path(
                                                this.paths.as_ref().map(|p| p.data.as_path()),
                                                &dn,
                                                crate::modules::app_manager::ProcessRunKind::BuildDeploy,
                                            );
                                            this.app_mgr_runs.push(crate::modules::app_manager::ProcessRunRecord {
                                                id: run_id,
                                                app_name: dn,
                                                app_key: dk.clone(),
                                                kind: crate::modules::app_manager::ProcessRunKind::BuildDeploy,
                                                status: crate::modules::app_manager::ProcessRunStatus::Running,
                                                log_path: log_path.clone(),
                                                started_at: crate::modules::license_center::utc_now_iso8601(),
                                                finished_at: None,
                                                exit_code: None,
                                                pid: None,
                                            });
                                            this.app_mgr_deploy_busy = Some(dk.clone());
                                            cx.notify();
                                            cx.spawn(async move |this, cx| {
                                                let dst_clone = dst.clone();
                                                let bc_clone = bc.clone();
                                                let lp_clone = log_path.clone();
                                                let res = cx
                                                    .background_executor()
                                                    .spawn(async move {
                                                        crate::modules::app_manager::build_and_deploy_prod_logged(
                                                            &src,
                                                            &dst_clone,
                                                            &bc_clone,
                                                            &lp_clone,
                                                        )
                                                    })
                                                    .await;
                                                let _ = this.update(cx, |view, cx| {
                                                    view.app_mgr_deploy_busy = None;
                                                    if let Some(rec) = view.app_mgr_runs.iter_mut().find(|r| r.id == run_id) {
                                                        rec.finished_at = Some(crate::modules::license_center::utc_now_iso8601());
                                                        match &res {
                                                            Ok(_) => {
                                                                rec.exit_code = Some(0);
                                                                rec.status = crate::modules::app_manager::ProcessRunStatus::Success;
                                                            }
                                                            Err(err) => {
                                                                rec.status = crate::modules::app_manager::ProcessRunStatus::Error(err.clone());
                                                            }
                                                        }
                                                    }
                                                    match res {
                                                        Ok(msg) => {
                                                            view.app_mgr_deploy_configs.insert(
                                                                dk,
                                                                crate::modules::app_manager::AppDeployConfig {
                                                                    prod_dir: dst.display().to_string(),
                                                                    dev_command: dc,
                                                                    build_command: bc,
                                                                    dev_port: None,
                                                                    last_built_at: Some(crate::modules::license_center::utc_now_iso8601()),
                                                                },
                                                            );
                                                            if let Some(p) = &view.paths {
                                                                let _ = crate::modules::app_manager::save_deploy_configs(
                                                                    &p.data,
                                                                    &view.app_mgr_deploy_configs,
                                                                );
                                                            }
                                                            view.showcase_toast(ToastKind::Success, msg, cx);
                                                        }
                                                        Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }),
                                    ))
                                    .child(menu_item(format!("am-m-pedit-{}", proj.name), "app_mgr.edit_port", theme.accent).on_click(
                                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                                            this.app_mgr_open_menu = None;
                                            this.app_mgr_menu_pos = None;
                                            this.app_mgr_port_input.update(cx, |i, cx| {
                                                i.set_content(&port_modal_base.to_string(), window, cx);
                                            });
                                            this.app_mgr_port_modal = Some((
                                                port_modal_key.clone(),
                                                port_modal_name.clone(),
                                                port_modal_cfg.clone(),
                                            ));
                                            cx.notify();
                                        }),
                                    ))
                                    .child(menu_item(format!("am-m-osrc-{}", proj.name), "app_mgr.open_src", theme.text).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.app_mgr_open_menu = None;
                                            crate::modules::app_manager::open_folder(&src_open);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(menu_item(format!("am-m-oprod-{}", proj.name), "app_mgr.open_prod", theme.text).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.app_mgr_open_menu = None;
                                            if let Some(d) = &prod_open {
                                                crate::modules::app_manager::open_folder(d);
                                            }
                                            cx.notify();
                                        }),
                                    ))
                                    .when(has_custom_prod, |d| {
                                        d.child(menu_item(format!("am-m-rprod-{}", proj.name), "app_mgr.reset_prod_dir", theme.warning).on_click(
                                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                                this.app_mgr_open_menu = None;
                                                this.app_mgr_deploy_configs.insert(
                                                    reset_key.clone(),
                                                    crate::modules::app_manager::AppDeployConfig {
                                                        prod_dir: String::new(),
                                                        dev_command: reset_dev.clone(),
                                                        build_command: reset_build.clone(),
                                                        dev_port: None,
                                                        last_built_at: None,
                                                    },
                                                );
                                                if let Some(p) = &this.paths {
                                                    let _ = crate::modules::app_manager::save_deploy_configs(
                                                        &p.data,
                                                        &this.app_mgr_deploy_configs,
                                                    );
                                                }
                                                cx.notify();
                                            }),
                                        ))
                                    })
                                    .child(menu_item(format!("am-m-cprod-{}", proj.name), "app_mgr.custom_prod", theme.muted).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.app_mgr_open_menu = None;
                                            let ck = custom_key.clone();
                                            let cd = custom_dev.clone();
                                            let cb = custom_build.clone();
                                            let receiver = cx.prompt_for_paths(PathPromptOptions {
                                                files: false,
                                                directories: true,
                                                multiple: false,
                                                prompt: Some(
                                                    crate::i18n::t(this.settings.language, "app_mgr.custom_prod").into(),
                                                ),
                                            });
                                            cx.spawn(async move |this, cx| {
                                                let Ok(Ok(Some(paths))) = receiver.await else {
                                                    return;
                                                };
                                                let Some(dir) = paths.into_iter().next() else {
                                                    return;
                                                };
                                                let _ = this.update(cx, |view, cx| {
                                                    view.app_mgr_deploy_configs.insert(
                                                        ck,
                                                        crate::modules::app_manager::AppDeployConfig {
                                                            prod_dir: dir.display().to_string(),
                                                            dev_command: cd,
                                                            build_command: cb,
                                                            dev_port: None,
                                                            last_built_at: None,
                                                        },
                                                    );
                                                    if let Some(p) = &view.paths {
                                                        let _ = crate::modules::app_manager::save_deploy_configs(
                                                            &p.data,
                                                            &view.app_mgr_deploy_configs,
                                                        );
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }),
                                    )),
                            ),
                    )
                    .with_priority(800);
                    more_wrap = more_wrap.child(popover);
                }

                let path_sub = match &prod_dir_opt {
                    Some(pd) => format!("{}  ->  {}", proj.path.display(), pd.display()),
                    None => proj.path.display().to_string(),
                };

                let rc_key = key.clone();
                proj_rows = proj_rows.child(
                    widgets::card(&theme)
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .px(px(12.))
                        .py(px(8.))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                                this.app_mgr_open_menu = Some(rc_key.clone());
                                this.app_mgr_menu_pos = Some(event.position);
                                this.dm_open_menu = None;
                                this.dm_menu_pos = None;
                                this.wc_open_menu = None;
                                this.wc_menu_pos = None;
                                this.lic_open_menu = None;
                                this.lic_menu_pos = None;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.text)
                                                .child(proj.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(theme.accent)
                                                .child(stack_label),
                                        )
                                        .when_some(port_badge_text, |d, pt| {
                                            d.child(
                                                div()
                                                    .text_size(px(10.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.muted)
                                                    .child(pt),
                                            )
                                        })
                                        .when(active_dev_run.is_some() || active_prod_run.is_some(), |d| {
                                            d.when(active_dev_run.is_some(), |d| {
                                                let dev_lbl = match (display_dev_port, &dev_ram_text) {
                                                    (Some(p), Some(ram)) => format!("Dev :{p} · {ram}"),
                                                    (Some(p), None) => format!("Dev :{p}"),
                                                    (None, Some(ram)) => format!("Dev · {ram}"),
                                                    (None, None) => "Dev".to_string(),
                                                };
                                                d.child(
                                                    div()
                                                        .id(format!("am-open-dev-{}", proj.name))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.))
                                                        .when(display_dev_port.is_some(), |el| {
                                                            el.cursor_pointer()
                                                                .hover(|s| s.underline())
                                                                .on_click(cx.listener(
                                                                    move |this, _: &ClickEvent, _, cx| {
                                                                        if let Some(p) = display_dev_port {
                                                                            if let Err(err) = crate::modules::app_manager::open_localhost_port(p) {
                                                                                this.showcase_toast(ToastKind::Danger, err, cx);
                                                                            }
                                                                            cx.stop_propagation();
                                                                        }
                                                                    },
                                                                ))
                                                        })
                                                        .child(icon(Icon::Rocket, 11.0, theme.accent))
                                                        .child(
                                                            div()
                                                                .text_size(px(10.))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(theme.accent)
                                                                .child(dev_lbl),
                                                        ),
                                                )
                                            })
                                            .when(active_prod_run.is_some(), |d| {
                                                let prod_lbl = match (display_prod_port, &prod_ram_text) {
                                                    (Some(p), Some(ram)) => format!("Prod :{p} · {ram}"),
                                                    (Some(p), None) => format!("Prod :{p}"),
                                                    (None, Some(ram)) => format!("Prod · {ram}"),
                                                    (None, None) => "Prod".to_string(),
                                                };
                                                d.child(
                                                    div()
                                                        .id(format!("am-open-prod-{}", proj.name))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.))
                                                        .when(display_prod_port.is_some(), |el| {
                                                            el.cursor_pointer()
                                                                .hover(|s| s.underline())
                                                                .on_click(cx.listener(
                                                                    move |this, _: &ClickEvent, _, cx| {
                                                                        if let Some(p) = display_prod_port {
                                                                            if let Err(err) = crate::modules::app_manager::open_localhost_port(p) {
                                                                                this.showcase_toast(ToastKind::Danger, err, cx);
                                                                            }
                                                                            cx.stop_propagation();
                                                                        }
                                                                    },
                                                                ))
                                                        })
                                                        .child(icon(Icon::ShieldCheck, 11.0, theme.success))
                                                        .child(
                                                            div()
                                                                .text_size(px(10.))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(theme.success)
                                                                .child(prod_lbl),
                                                        ),
                                                )
                                            })
                                        })
                                        .when(active_dev_run.is_none() && active_prod_run.is_none(), |d| {
                                            d.child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.))
                                                    .when_some(status_icon, |d, ic| {
                                                        d.child(icon(ic, 12.0, status_color))
                                                    })
                                                    .child(
                                                        div()
                                                            .text_size(px(10.))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(status_color)
                                                            .child(status_text),
                                                    )
                                                    .when_some(run_ram_text, |d, ram| {
                                                        d.child(
                                                            div()
                                                                .text_size(px(10.))
                                                                .text_color(theme.muted)
                                                                .child(format!("· {ram}")),
                                                        )
                                                    }),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(theme.muted)
                                        .child(widgets::truncate(&path_sub, 86)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .when_some(log_btn_opt, |d, btn| d.child(btn))
                                .when_some(primary_btn_opt, |d, btn| d.child(btn))
                                .child(more_wrap),
                        ),
                );
            }
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(proj_header)
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .child(proj_rows)
                            .child(widgets::scrollbar_overlay(
                                "app-mgr-projects-scrollbar",
                                self.app_mgr_projects_scroll.clone(),
                                theme,
                            )),
                    ),
            );
        }

        if let Some(disc) = &self.app_mgr_discovery {
            let mut disc_section = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(crate::i18n::t(lang, "app_mgr.discover_heading")),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.muted)
                                .child(disc.source_root.display().to_string()),
                        ),
                );
            for stack in &disc.stacks {
                let mut card_body = div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.accent)
                            .child(crate::modules::app_manager::format_stack_suggestion(stack)),
                    );
                if !stack.evidence.is_empty() {
                    card_body = card_body.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(
                                crate::i18n::t(lang, "app_mgr.discover_evidence")
                                    .replace("{}", &stack.evidence.join(", ")),
                            ),
                    );
                }
                if let Some(hint) = &stack.build_hint {
                    card_body = card_body.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "app_mgr.discover_hint").replace("{}", hint)),
                    );
                }
                disc_section = disc_section.child(widgets::card(&theme).p(px(12.)).child(card_body));
            }
            root = root.child(disc_section);
        }

        if let Some(report) = &snap.doctor {
            let status_text = if report.is_healthy() {
                crate::i18n::t(lang, "app_mgr.doctor_healthy")
            } else {
                crate::i18n::t(lang, "app_mgr.doctor_issues")
            };
            let mut section = div().flex().flex_col().gap(px(8.)).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "app_mgr.doctor_heading")),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if report.is_healthy() {
                                theme.success
                            } else {
                                theme.warning
                            })
                            .child(status_text),
                    ),
            );
            for chk in &report.checks {
                use crate::modules::app_manager::DoctorCheckStatus;
                let color = match chk.status {
                    DoctorCheckStatus::Ok => theme.success,
                    DoctorCheckStatus::Warn => theme.warning,
                    DoctorCheckStatus::Fail => theme.danger,
                };
                section = section.child(
                    widgets::card(&theme)
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .p(px(10.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text)
                                        .child(chk.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(theme.muted)
                                        .child(widgets::truncate(&chk.detail, 84)),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color)
                                .child(crate::modules::app_manager::doctor_status_label(
                                    chk.status,
                                )),
                        ),
                );
            }
            root = root.child(section);
        }

        root
    }

    fn dm_probe_badge(
        label: &'static str,
        status: Option<&crate::modules::data_manager::ProbeStatus>,
        theme: &Theme,
    ) -> AnyElement {
        match status {
            Some(crate::modules::data_manager::ProbeStatus::Checking) => div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(10.))
                .text_color(theme.accent)
                .child(icon(Icon::RefreshCw, 11.0, theme.accent))
                .child(format!("{label}: ..."))
                .into_any_element(),
            Some(crate::modules::data_manager::ProbeStatus::Online(ms)) => div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.success)
                .child(icon(Icon::CircleCheck, 11.0, theme.success))
                .child(format!("{label}: {ms}ms"))
                .into_any_element(),
            Some(crate::modules::data_manager::ProbeStatus::Offline(_)) => div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.danger)
                .child(icon(Icon::CircleX, 11.0, theme.danger))
                .child(format!("{label}: lỗi"))
                .into_any_element(),
            None => div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(10.))
                .text_color(theme.muted)
                .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(theme.border_strong))
                .child(label)
                .into_any_element(),
        }
    }

    fn spawn_dm_probe(
        &mut self,
        key: String,
        label: String,
        endpoint: String,
        show_toast: bool,
        cx: &mut Context<Self>,
    ) {
        self.dm_probe_status.insert(
            key.clone(),
            crate::modules::data_manager::ProbeStatus::Checking,
        );
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    crate::modules::data_manager::test_endpoint_tcp(&endpoint, 2500)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(ms) => {
                        view.dm_probe_status.insert(
                            key,
                            crate::modules::data_manager::ProbeStatus::Online(ms),
                        );
                        if show_toast {
                            view.showcase_toast(
                                ToastKind::Success,
                                format!("{label}: kết nối OK ({ms} ms)."),
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        view.dm_probe_status.insert(
                            key,
                            crate::modules::data_manager::ProbeStatus::Offline(err.clone()),
                        );
                        if show_toast {
                            view.showcase_toast(
                                ToastKind::Danger,
                                format!("{label}: {err}"),
                                cx,
                            );
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn data_manager_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(crate::modules::ModuleId::DataManager);
        let snap = &self.data_manager;

        let refresh_label = if self.data_mgr_refresh_busy {
            crate::i18n::t(lang, "win_care.refreshing")
        } else {
            crate::i18n::t(lang, "common.refresh")
        };
        let refresh_btn = widgets::loading_icon_button(
            "data-mgr-refresh",
            Icon::RefreshCw,
            refresh_label,
            self.data_mgr_refresh_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.data_mgr_refresh_busy {
                return;
            }
            this.data_mgr_refresh_busy = true;
            let data_dir = this.paths.as_ref().map(|p| p.data.clone());
            cx.notify();
            cx.spawn(async move |this, cx| {
                let fresh = cx
                    .background_executor()
                    .spawn(async move {
                        crate::modules::data_manager::DataManagerSnapshot::load_native_with_profiles(
                            data_dir.as_deref(),
                        )
                    })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.data_manager = fresh;
                    view.data_mgr_refresh_busy = false;
                    cx.notify();
                });
            })
            .detach();
        }));

        let data_config_btn = widgets::icon_button(
            "data-mgr-config",
            Icon::Settings,
            crate::i18n::t(lang, "module.settings_btn"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.slideover = Some(SlideoverKind::DataManagerConfig);
            cx.notify();
        }));

        let add_header_btn = widgets::icon_button(
            "data-mgr-add-header",
            Icon::Plus,
            crate::i18n::t(lang, "data_mgr.add_header"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            let (def_name, def_endpoint) = this.dm_new_provider.default_local_fields();
            this.dm_new_env = crate::modules::data_manager::Environment::Local;
            this.dm_name_input
                .update(cx, |i, cx| i.set_content(def_name, window, cx));
            this.dm_endpoint_input
                .update(cx, |i, cx| i.set_content(def_endpoint, window, cx));
            this.dm_secret_input.update(cx, |i, cx| i.clear(window, cx));
            this.dm_add_modal_open = true;
            cx.notify();
        }));

        let check_all_btn = widgets::loading_icon_button(
            "dm-check-all",
            Icon::ShieldCheck,
            if self.dm_check_all_busy {
                "Đang kiểm tra..."
            } else {
                "Kiểm tra tất cả kết nối"
            },
            self.dm_check_all_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.dm_check_all_busy {
                return;
            }
            let mut jobs: Vec<(String, String)> = Vec::new();
            for mp in &this.dm_mongo_projects {
                if mp.has_local() {
                    jobs.push((format!("mongo-local:{}", mp.id), mp.local_uri.clone()));
                }
                if mp.has_atlas() {
                    jobs.push((format!("mongo-atlas:{}", mp.id), mp.atlas_uri.clone()));
                }
            }
            for prof in &this.data_manager.profiles {
                jobs.push((format!("prof:{}", prof.id), prof.endpoint_hint.clone()));
            }
            if jobs.is_empty() {
                this.showcase_toast(ToastKind::Info, "Chưa có kết nối nào để kiểm tra.", cx);
                return;
            }
            this.dm_check_all_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let total = jobs.len();
                let mut ok_count = 0usize;
                let mut err_count = 0usize;
                for (key, ep) in jobs {
                    let key_set = key.clone();
                    let _ = this.update(cx, |view, cx| {
                        view.dm_probe_status.insert(
                            key_set,
                            crate::modules::data_manager::ProbeStatus::Checking,
                        );
                        cx.notify();
                    });
                    let res = cx
                        .background_executor()
                        .spawn(async move {
                            crate::modules::data_manager::test_endpoint_tcp(&ep, 2500)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        match res {
                            Ok(ms) => {
                                ok_count += 1;
                                view.dm_probe_status.insert(
                                    key,
                                    crate::modules::data_manager::ProbeStatus::Online(ms),
                                );
                            }
                            Err(err) => {
                                err_count += 1;
                                view.dm_probe_status.insert(
                                    key,
                                    crate::modules::data_manager::ProbeStatus::Offline(err),
                                );
                            }
                        }
                        cx.notify();
                    });
                }
                let _ = this.update(cx, |view, cx| {
                    view.dm_check_all_busy = false;
                    let kind = if err_count == 0 {
                        ToastKind::Success
                    } else {
                        ToastKind::Warning
                    };
                    view.showcase_toast(
                        kind,
                        format!("Đã kiểm tra {total} kết nối: {ok_count} Online, {err_count} lỗi."),
                        cx,
                    );
                    cx.notify();
                });
            })
            .detach();
        }));

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(add_header_btn)
            .child(check_all_btn)
            .child(data_config_btn)
            .child(refresh_btn)
            .into_any_element();

        let dir_text = snap
            .data_dir
            .as_ref()
            .map(|p| widgets::truncate(&p.display().to_string(), 42))
            .unwrap_or_else(|| "—".to_string());
        let db_status = if snap.db_exists {
            crate::i18n::t(lang, "data_mgr.found")
        } else {
            crate::i18n::t(lang, "data_mgr.not_found")
        };

        let dm_strip = div()
            .id("dm-status-strip")
            .cursor_pointer()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(12.))
            .py(px(8.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.r(8.))
            .hover(|s| s.bg(theme.bg_alt))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.slideover = Some(SlideoverKind::DataManagerConfig);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.accent)
                            .child(format!(
                                "{} MongoDB · {} kết nối",
                                self.dm_mongo_projects.len(),
                                snap.profiles.len()
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(if self.dm_mongo_tools.is_ready() {
                                theme.success
                            } else {
                                theme.warning
                            })
                            .child(if self.dm_mongo_tools.is_ready() {
                                "mongodump/restore: OK"
                            } else {
                                "mongodump/restore: Thiếu"
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(format!("SQLite: {db_status}")),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(dir_text),
                    ),
            )
            .child(icon(Icon::ChevronRight, 14.0, theme.muted));

        let mut provider_list = div().flex().flex_col().gap(px(8.));
        for p in crate::modules::data_manager::BUILT_IN_PROVIDERS {
            let status_key = if p.native_adapter_ready {
                "data_mgr.adapter_ready"
            } else {
                "data_mgr.adapter_pending"
            };
            let mut right_controls = div().flex().items_center().gap(px(8.)).child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if p.native_adapter_ready {
                        theme.success
                    } else {
                        theme.muted
                    })
                    .child(crate::i18n::t(lang, status_key)),
            );
            if p.id != crate::modules::data_manager::ProviderId::Sqlite {
                let target_provider = p.id;
                let add_icon_btn = widgets::icon_button(
                    format!("dm-add-for-{}", p.id.as_str()),
                    Icon::Plus,
                    "+",
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let (def_name, def_endpoint) = target_provider.default_local_fields();
                    this.dm_new_provider = target_provider;
                    this.dm_new_env = crate::modules::data_manager::Environment::Local;
                    this.dm_name_input
                        .update(cx, |i, cx| i.set_content(def_name, window, cx));
                    this.dm_endpoint_input
                        .update(cx, |i, cx| i.set_content(def_endpoint, window, cx));
                    this.dm_secret_input.update(cx, |i, cx| i.clear(window, cx));
                    this.dm_add_modal_open = true;
                    cx.notify();
                }));
                right_controls = right_controls.child(add_icon_btn);
            }
            provider_list = provider_list.child(
                widgets::card(&theme)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .p(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child(p.display_name),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child(format!("{} · {}", p.id.as_str(), p.category)),
                            ),
                    )
                    .child(right_controls),
            );
        }

        let mut connections_section = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(format!(
                        "{} ({})",
                        crate::i18n::t(lang, "data_mgr.connections_heading"),
                        snap.profiles.len()
                    )),
            );
        if snap.profiles.is_empty() {
            connections_section = connections_section.child(
                widgets::card(&theme).p(px(12.)).child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(crate::i18n::t(lang, "data_mgr.connections_empty")),
                ),
            );
        } else {
            for profile in &snap.profiles {
                let profile_id = profile.id.clone();
                let profile_for_edit = profile.clone();
                let remove_btn = widgets::icon_button(
                    format!("dm-rm-{}", profile.id),
                    Icon::Trash2,
                    crate::i18n::t(lang, "data_mgr.remove_btn"),
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.dm_pending_delete_profile = Some(profile_id.clone());
                    let lang = this.settings.language;
                    this.open_confirm_dialog(
                        DialogKind::ConfirmRemoveDbProfile,
                        "dialog.dm_remove_profile.title",
                        crate::i18n::t(lang, "dialog.dm_remove_profile.body").to_string(),
                        "dialog.dm_remove_profile.confirm",
                        true,
                        cx,
                    );
                }));

                let menu_key = format!("prof:{}", profile.id);
                let menu_key_btn = menu_key.clone();
                let menu_key_rc = menu_key.clone();
                let is_prof_menu_open = self.dm_open_menu.as_deref() == Some(menu_key.as_str());
                let endpoint_copy = profile.endpoint_hint.clone();
                let name_copy = profile.name.clone();
                let rm_id = profile.id.clone();

                let more_btn = widgets::icon_button(
                    format!("dm-prof-more-{}", profile.id),
                    Icon::Ellipsis,
                    "Thao tác",
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    if this.dm_open_menu.as_deref() == Some(menu_key_btn.as_str())
                        && this.dm_menu_pos.is_none()
                    {
                        this.dm_open_menu = None;
                    } else {
                        this.dm_open_menu = Some(menu_key_btn.clone());
                    }
                    this.dm_menu_pos = None;
                    this.app_mgr_open_menu = None;
                    this.wc_open_menu = None;
                    this.lic_open_menu = None;
                    cx.notify();
                }));

                let mut more_wrap = div().relative().child(more_btn);
                if is_prof_menu_open {
                    let ep_test = endpoint_copy.clone();
                    let name_test = name_copy.clone();
                    let probe_key_prof = format!("prof:{}", profile.id);
                    let panel = div()
                        .w(px(210.))
                        .p(px(4.))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.border_strong)
                        .rounded(theme.r(8.))
                        .when(theme.shadows_enabled, |s| s.shadow_lg())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(crate::components::dropdown_menu::menu_item(
                            format!("dm-prof-test-{}", profile.id),
                            "Kiểm tra kết nối (TCP)",
                            theme.accent,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.dm_open_menu = None;
                                this.dm_menu_pos = None;
                                this.spawn_dm_probe(
                                    probe_key_prof.clone(),
                                    name_test.clone(),
                                    ep_test.clone(),
                                    true,
                                    cx,
                                );
                            }),
                        ))
                        .child(crate::components::dropdown_menu::menu_item(
                            format!("dm-prof-edit-{}", profile.id),
                            "Sửa kết nối",
                            theme.text,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.dm_open_menu = None;
                                this.dm_menu_pos = None;
                                let p = profile_for_edit.clone();
                                this.dm_edit_profile_id = Some(p.id.clone());
                                this.dm_edit_mongo_id = None;
                                this.dm_new_provider = p.provider_id;
                                this.dm_new_env = p.environment;
                                this.dm_name_input
                                    .update(cx, |i, cx| i.set_content(&p.name, window, cx));
                                this.dm_endpoint_input.update(cx, |i, cx| {
                                    i.set_content(&p.endpoint_hint, window, cx)
                                });
                                let sec = p.secret_ref.unwrap_or_default();
                                this.dm_secret_input
                                    .update(cx, |i, cx| i.set_content(&sec, window, cx));
                                this.dm_add_modal_open = true;
                                cx.notify();
                            }),
                        ))
                        .child(crate::components::dropdown_menu::menu_item(
                            format!("dm-prof-copy-ep-{}", profile.id),
                            "Sao chép địa chỉ kết nối",
                            theme.text,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.dm_open_menu = None;
                                this.dm_menu_pos = None;
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    endpoint_copy.clone(),
                                ));
                                this.showcase_toast(
                                    ToastKind::Info,
                                    "Đã sao chép địa chỉ kết nối.",
                                    cx,
                                );
                                cx.notify();
                            }),
                        ))
                        .child(crate::components::dropdown_menu::menu_item(
                            format!("dm-prof-copy-name-{}", profile.id),
                            "Sao chép tên kết nối",
                            theme.text,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.dm_open_menu = None;
                                this.dm_menu_pos = None;
                                cx.write_to_clipboard(ClipboardItem::new_string(name_copy.clone()));
                                this.showcase_toast(
                                    ToastKind::Info,
                                    "Đã sao chép tên kết nối.",
                                    cx,
                                );
                                cx.notify();
                            }),
                        ))
                        .child(crate::components::dropdown_menu::menu_item(
                            format!("dm-prof-rm-{}", profile.id),
                            "Xóa kết nối",
                            theme.danger,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.dm_open_menu = None;
                                this.dm_menu_pos = None;
                                this.dm_pending_delete_profile = Some(rm_id.clone());
                                let lang = this.settings.language;
                                this.open_confirm_dialog(
                                    DialogKind::ConfirmRemoveDbProfile,
                                    "dialog.dm_remove_profile.title",
                                    crate::i18n::t(lang, "dialog.dm_remove_profile.body")
                                        .to_string(),
                                    "dialog.dm_remove_profile.confirm",
                                    true,
                                    cx,
                                );
                            }),
                        ));
                    more_wrap = more_wrap.child(
                        deferred(
                            crate::components::dropdown_menu::anchored_at(self.dm_menu_pos)
                                .child(panel),
                        )
                        .with_priority(800),
                    );
                }

                let mut sub = format!(
                    "{} · {} · {}",
                    profile.provider_id.display_name(),
                    profile.environment.label(),
                    profile.endpoint_hint
                );
                if let Some(sec) = &profile.secret_ref {
                    sub.push_str(&format!(" · {sec}"));
                }

                let card_wrap = widgets::card(&theme)
                    .id(format!("dm-prof-card-{}", profile.id))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .p(px(12.))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                            this.dm_open_menu = Some(menu_key_rc.clone());
                            this.dm_menu_pos = Some(event.position);
                            this.app_mgr_open_menu = None;
                            this.wc_open_menu = None;
                            this.lic_open_menu = None;
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(profile.name.clone()),
                                    )
                                    .child(Self::dm_probe_badge(
                                        "TCP",
                                        self.dm_probe_status
                                            .get(&format!("prof:{}", profile.id)),
                                        &theme,
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child(widgets::truncate(&sub, 90)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(remove_btn)
                            .child(more_wrap),
                    );
                connections_section = connections_section.child(card_wrap);
            }
        }

        let mongo_root = self.dm_backup.effective_root();
        let mongo_root_label = mongo_root.display().to_string();
        let mongo_root_open = mongo_root.clone();
        let has_custom_root = !self.dm_backup.target_dir.trim().is_empty();
        let mut storage_actions = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .child(
                widgets::icon_button(
                    "dm-storage-pick",
                    Icon::Wrench,
                    crate::i18n::t(lang, "data_mgr.backup_folder"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    let receiver = cx.prompt_for_paths(PathPromptOptions {
                        files: false,
                        directories: true,
                        multiple: false,
                        prompt: Some(
                            crate::i18n::t(this.settings.language, "data_mgr.backup_folder").into(),
                        ),
                    });
                    cx.spawn(async move |this, cx| {
                        let Ok(Ok(Some(paths))) = receiver.await else {
                            return;
                        };
                        let Some(dir) = paths.into_iter().next() else {
                            return;
                        };
                        let _ = this.update(cx, |view, cx| {
                            view.dm_backup.target_dir = dir.display().to_string();
                            if let Some(paths) = &view.paths {
                                if let Err(err) = view.dm_backup.save(&paths.data) {
                                    view.showcase_toast(ToastKind::Danger, err, cx);
                                    cx.notify();
                                    return;
                                }
                            }
                            view.showcase_toast(
                                ToastKind::Success,
                                crate::i18n::t(
                                    view.settings.language,
                                    "data_mgr.storage_root_saved",
                                ),
                                cx,
                            );
                            cx.notify();
                        });
                    })
                    .detach();
                })),
            )
            .child(
                widgets::icon_button(
                    "dm-storage-open",
                    Icon::FolderOpen,
                    crate::i18n::t(lang, "data_mgr.storage_root_open"),
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    let _ = std::fs::create_dir_all(&mongo_root_open);
                    if let Err(err) = crate::modules::windows_care::open_target_folder(
                        "dm-backup-root",
                        Some(&mongo_root_open),
                    ) {
                        this.showcase_toast(ToastKind::Danger, err, cx);
                        cx.notify();
                    }
                })),
            );
        if has_custom_root {
            storage_actions = storage_actions.child(
                widgets::secondary_button(
                    "dm-storage-reset",
                    crate::i18n::t(lang, "data_mgr.storage_root_reset"),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.dm_backup.target_dir.clear();
                    if let Some(paths) = &this.paths {
                        if let Err(err) = this.dm_backup.save(&paths.data) {
                            this.showcase_toast(ToastKind::Danger, err, cx);
                            cx.notify();
                            return;
                        }
                    }
                    this.showcase_toast(
                        ToastKind::Success,
                        crate::i18n::t(this.settings.language, "data_mgr.storage_root_saved"),
                        cx,
                    );
                    cx.notify();
                })),
            );
        }
        let storage_root_card = widgets::card(&theme).p(px(12.)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(crate::i18n::t(lang, "data_mgr.storage_root_label")),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(theme.muted)
                                .child(mongo_root_label),
                        ),
                )
                .child(storage_actions),
        );
        let mut mongo_section = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(storage_root_card)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "data_mgr.mongo_heading")),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if self.dm_mongo_tools.is_ready() {
                                theme.success
                            } else {
                                theme.warning
                            })
                            .child(if self.dm_mongo_tools.is_ready() {
                                crate::i18n::t(lang, "data_mgr.mongo_tools_ready")
                            } else {
                                crate::i18n::t(lang, "data_mgr.mongo_tools_missing")
                            }),
                    ),
            );
        if self.dm_mongo_projects.is_empty() {
            mongo_section = mongo_section.child(
                widgets::card(&theme).p(px(12.)).child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(crate::i18n::t(lang, "data_mgr.mongo_empty")),
                ),
            );
        } else {
            for mp in &self.dm_mongo_projects {
                let atlas_count = crate::modules::data_manager::list_mongo_backups(
                    &mongo_root,
                    &mp.project_name,
                    "Atlas",
                )
                .len();
                let local_count = crate::modules::data_manager::list_mongo_backups(
                    &mongo_root,
                    &mp.project_name,
                    "Local",
                )
                .len();
                let busy = self.dm_mongo_busy.as_deref() == Some(mp.id.as_str());
                let masked_uri = if mp.has_atlas() {
                    crate::modules::data_manager::mask_mongo_uri(&mp.atlas_uri)
                } else {
                    crate::modules::data_manager::mask_mongo_uri(&mp.local_uri)
                };

                let dump_bin = self.dm_mongo_tools.mongodump.clone();
                let mp_ba = mp.clone();
                let root_ba = mongo_root.clone();

                let menu_open = self.dm_open_menu.as_deref() == Some(mp.id.as_str());
                let mk_menu_item = |id: String, label: &'static str, color: Hsla| {
                    div()
                        .id(id)
                        .cursor_pointer()
                        .w_full()
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(theme.r(4.))
                        .hover(|s| s.bg(theme.bg_alt))
                        .text_size(px(12.))
                        .text_color(color)
                        .child(crate::i18n::t(lang, label))
                };

                let dump_bin_l = self.dm_mongo_tools.mongodump.clone();
                let mp_bl = mp.clone();
                let root_bl = mongo_root.clone();
                let dump_bin_s = self.dm_mongo_tools.mongodump.clone();
                let restore_bin_s = self.dm_mongo_tools.mongorestore.clone();
                let mp_s = mp.clone();
                let root_s = mongo_root.clone();
                let mp_rl = mp.clone();
                let mp_ra = mp.clone();
                let open_dir = mongo_root.join(&mp.project_name);
                let del_id = mp.id.clone();
                let log_opt = self
                    .dm_mongo_last_log
                    .as_ref()
                    .filter(|(label, _)| label.starts_with(&mp.project_name))
                    .cloned();

                let more_id = mp.id.clone();
                let more_btn = widgets::icon_button(
                    format!("mg-more-{}", mp.id),
                    Icon::Ellipsis,
                    "...",
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    if this.dm_open_menu.as_deref() == Some(more_id.as_str())
                        && this.dm_menu_pos.is_none()
                    {
                        this.dm_open_menu = None;
                    } else {
                        this.dm_open_menu = Some(more_id.clone());
                        this.dm_menu_pos = None;
                    }
                    cx.notify();
                }));

                let mut more_wrap = div().relative().child(more_btn);
                if menu_open {
                    let popover = deferred(
                        crate::components::dropdown_menu::anchored_at(self.dm_menu_pos)
                            .child(
                                div()
                                    .w(px(210.))
                                    .p(px(4.))
                                    .bg(theme.surface)
                                    .border_1()
                                    .border_color(theme.border_strong)
                                    .rounded(theme.r(8.))
                                    .when(theme.shadows_enabled, |s| s.shadow_lg())
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .when(mp.has_atlas(), |d| {
                                        d.child(mk_menu_item(format!("mg-m-ba-{}", mp.id), "data_mgr.mongo_backup_atlas", theme.text).on_click(
                                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                                this.dm_open_menu = None;
                                                this.dm_menu_pos = None;
                                                let Some(bin) = dump_bin.clone() else {
                                                    this.showcase_toast(
                                                        ToastKind::Danger,
                                                        crate::i18n::t(this.settings.language, "data_mgr.mongo_tools_missing"),
                                                        cx,
                                                    );
                                                    cx.notify();
                                                    return;
                                                };
                                                if this.dm_mongo_busy.is_some() {
                                                    cx.notify();
                                                    return;
                                                }
                                                let id = mp_ba.id.clone();
                                                let pname = mp_ba.project_name.clone();
                                                let uri = mp_ba.atlas_uri.clone();
                                                let db = mp_ba.atlas_db.clone();
                                                let out_dir = crate::modules::data_manager::mongo_backup_dir(
                                                    &root_ba,
                                                    &pname,
                                                    "Atlas",
                                                )
                                                .join(crate::modules::data_manager::backup_timestamp_folder());
                                                let log_path = crate::modules::data_manager::mongo_log_path(
                                                    this.paths.as_ref().map(|p| p.data.as_path()),
                                                    &pname,
                                                    "backup-atlas",
                                                );
                                                this.dm_mongo_busy = Some(id);
                                                this.dm_mongo_last_log = Some((format!("{pname} Atlas"), log_path.clone()));
                                                cx.notify();
                                                let keep_n = this.dm_backup.keep_last_n;
                                                let root_prune = root_ba.clone();
                                                let pname_prune = pname.clone();
                                                cx.spawn(async move |this, cx| {
                                                    let res = cx
                                                        .background_executor()
                                                        .spawn(async move {
                                                            crate::modules::data_manager::run_mongodump_hidden(
                                                                &bin, &uri, &db, &out_dir, &log_path,
                                                            )?;
                                                            if keep_n > 0 {
                                                                crate::modules::data_manager::prune_old_mongo_backups(
                                                                    &root_prune,
                                                                    &pname_prune,
                                                                    "Atlas",
                                                                    keep_n,
                                                                );
                                                            }
                                                            Ok::<(), String>(())
                                                        })
                                                        .await;
                                                    let _ = this.update(cx, |view, cx| {
                                                        view.dm_mongo_busy = None;
                                                        match res {
                                                            Ok(()) => view.showcase_toast(
                                                                ToastKind::Success,
                                                                crate::i18n::t(
                                                                    view.settings.language,
                                                                    "data_mgr.mongo_backup_ok",
                                                                ),
                                                                cx,
                                                            ),
                                                            Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                                                        }
                                                        cx.notify();
                                                    });
                                                })
                                                .detach();
                                            }),
                                        ))
                                    })
                                    .child(mk_menu_item(format!("mg-m-bl-{}", mp.id), "data_mgr.mongo_backup_local", theme.text).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.dm_open_menu = None;
                                            let Some(bin) = dump_bin_l.clone() else {
                                                this.showcase_toast(
                                                    ToastKind::Danger,
                                                    crate::i18n::t(this.settings.language, "data_mgr.mongo_tools_missing"),
                                                    cx,
                                                );
                                                cx.notify();
                                                return;
                                            };
                                            if this.dm_mongo_busy.is_some() {
                                                cx.notify();
                                                return;
                                            }
                                            let id = mp_bl.id.clone();
                                            let pname = mp_bl.project_name.clone();
                                            let uri = mp_bl.local_uri.clone();
                                            let db = mp_bl.local_db.clone();
                                            let out_dir = crate::modules::data_manager::mongo_backup_dir(&root_bl, &pname, "Local")
                                                .join(crate::modules::data_manager::backup_timestamp_folder());
                                            let log_path = crate::modules::data_manager::mongo_log_path(
                                                this.paths.as_ref().map(|p| p.data.as_path()),
                                                &pname,
                                                "backup-local",
                                            );
                                            this.dm_mongo_busy = Some(id);
                                            this.dm_mongo_last_log = Some((format!("{pname} Local"), log_path.clone()));
                                            cx.notify();
                                            cx.spawn(async move |this, cx| {
                                                let res = cx
                                                    .background_executor()
                                                    .spawn(async move {
                                                        crate::modules::data_manager::run_mongodump_hidden(
                                                            &bin, &uri, &db, &out_dir, &log_path,
                                                        )
                                                    })
                                                    .await;
                                                let _ = this.update(cx, |view, cx| {
                                                    view.dm_mongo_busy = None;
                                                    match res {
                                                        Ok(()) => view.showcase_toast(
                                                            ToastKind::Success,
                                                            crate::i18n::t(view.settings.language, "data_mgr.mongo_backup_ok"),
                                                            cx,
                                                        ),
                                                        Err(err) => view.showcase_toast(ToastKind::Danger, err, cx),
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }),
                                    ))
                                    .when(mp.has_local() && mp.has_atlas(), |d| {
                                        let _ = (dump_bin_s.clone(), restore_bin_s.clone());
                                        d.child(mk_menu_item(format!("mg-m-sync-{}", mp.id), "data_mgr.mongo_sync_a2l", theme.accent).on_click(
                                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                                this.dm_open_menu = None;
                                                this.dm_menu_pos = None;
                                                if this.dm_mongo_tools.mongodump.is_none()
                                                    || this.dm_mongo_tools.mongorestore.is_none()
                                                {
                                                    this.showcase_toast(
                                                        ToastKind::Danger,
                                                        crate::i18n::t(
                                                            this.settings.language,
                                                            "data_mgr.mongo_tools_missing",
                                                        ),
                                                        cx,
                                                    );
                                                    cx.notify();
                                                    return;
                                                }
                                                if this.dm_mongo_busy.is_some() {
                                                    cx.notify();
                                                    return;
                                                }
                                                let body = format!(
                                                    "{} (Atlas: {} → Local: {})\n\n{}",
                                                    mp_s.project_name,
                                                    mp_s.atlas_db,
                                                    mp_s.local_db,
                                                    crate::i18n::t(
                                                        this.settings.language,
                                                        "dialog.dm_sync_a2l.body",
                                                    )
                                                );
                                                this.dm_pending_sync_a2l =
                                                    Some((mp_s.clone(), root_s.clone()));
                                                this.open_confirm_dialog(
                                                    DialogKind::ConfirmMongoSyncA2L,
                                                    "dialog.dm_sync_a2l.title",
                                                    body,
                                                    "dialog.dm_sync_a2l.confirm",
                                                    true,
                                                    cx,
                                                );
                                            }),
                                        ))
                                    })
                                    .child(mk_menu_item(format!("mg-m-rl-{}", mp.id), "data_mgr.mongo_restore_local", theme.text).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.dm_open_menu = None;
                                            this.dm_restore_source = "Atlas";
                                            this.dm_restore_target = Some((mp_rl.clone(), "Local"));
                                            cx.notify();
                                        }),
                                    ))
                                    .child(mk_menu_item(format!("mg-m-ra-{}", mp.id), "data_mgr.mongo_restore_atlas", theme.warning).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.dm_open_menu = None;
                                            this.dm_restore_source = "Atlas";
                                            this.dm_restore_target = Some((mp_ra.clone(), "Atlas"));
                                            cx.notify();
                                        }),
                                    ))
                                    .child(mk_menu_item(format!("mg-m-dir-{}", mp.id), "data_mgr.mongo_open_dir", theme.text).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.dm_open_menu = None;
                                            crate::modules::app_manager::open_folder(&open_dir);
                                            cx.notify();
                                        }),
                                    ))
                                    .when_some(log_opt, |d, (lt, lp)| {
                                        d.child(mk_menu_item(format!("mg-m-log-{}", mp.id), "app_mgr.open_log", theme.text).on_click(
                                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                                this.dm_open_menu = None;
                                                let shell = crate::services::shell::resolve_shell(
                                                    &this.settings.preferred_shell,
                                                    &this.detected_shells,
                                                );
                                                crate::services::shell::open_log_tail_window(
                                                    shell.as_ref(),
                                                    &lp,
                                                    &lt,
                                                );
                                                cx.notify();
                                            }),
                                        ))
                                    })
                                    .child(crate::components::dropdown_menu::menu_item(
                                        format!("mg-m-edit-{}", mp.id),
                                        "Sửa cặp MongoDB",
                                        theme.text,
                                        &theme,
                                        {
                                            let mp_edit = mp.clone();
                                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                                this.dm_open_menu = None;
                                                this.dm_menu_pos = None;
                                                this.dm_new_provider = crate::modules::data_manager::ProviderId::Mongodb;
                                                this.dm_mongo_mode = mp_edit.effective_mode();
                                                this.dm_edit_mongo_id = Some(mp_edit.id.clone());
                                                this.dm_edit_profile_id = None;
                                                this.dm_mongo_name_input.update(cx, |i, cx| {
                                                    i.set_content(&mp_edit.project_name, window, cx)
                                                });
                                                this.dm_mongo_local_uri_input.update(cx, |i, cx| {
                                                    i.set_content(&mp_edit.local_uri, window, cx)
                                                });
                                                this.dm_mongo_local_db_input.update(cx, |i, cx| {
                                                    i.set_content(&mp_edit.local_db, window, cx)
                                                });
                                                this.dm_mongo_atlas_uri_input.update(cx, |i, cx| {
                                                    i.set_content(&mp_edit.atlas_uri, window, cx)
                                                });
                                                this.dm_mongo_atlas_db_input.update(cx, |i, cx| {
                                                    i.set_content(&mp_edit.atlas_db, window, cx)
                                                });
                                                this.dm_add_modal_open = true;
                                                cx.notify();
                                            })
                                        },
                                    ))
                                    .child(crate::components::dropdown_menu::menu_item(
                                        format!("mg-m-ping-{}", mp.id),
                                        "Kiểm tra Local",
                                        theme.accent,
                                        &theme,
                                        {
                                            let luri = mp.local_uri.clone();
                                            let pname = mp.project_name.clone();
                                            let pk = format!("mongo-local:{}", mp.id);
                                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                                this.dm_open_menu = None;
                                                this.dm_menu_pos = None;
                                                this.spawn_dm_probe(
                                                    pk.clone(),
                                                    format!("{pname} (Local)"),
                                                    luri.clone(),
                                                    true,
                                                    cx,
                                                );
                                            })
                                        },
                                    ))
                                    .child(crate::components::dropdown_menu::menu_item(
                                        format!("mg-m-ping-atlas-{}", mp.id),
                                        "Kiểm tra Atlas",
                                        theme.accent,
                                        &theme,
                                        {
                                            let auri = mp.atlas_uri.clone();
                                            let pname = mp.project_name.clone();
                                            let pk = format!("mongo-atlas:{}", mp.id);
                                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                                this.dm_open_menu = None;
                                                this.dm_menu_pos = None;
                                                this.spawn_dm_probe(
                                                    pk.clone(),
                                                    format!("{pname} (Atlas)"),
                                                    auri.clone(),
                                                    true,
                                                    cx,
                                                );
                                            })
                                        },
                                    ))
                                    .child(crate::components::dropdown_menu::menu_item(
                                        format!("mg-m-ping-both-{}", mp.id),
                                        "Kiểm tra Local & Atlas",
                                        theme.text,
                                        &theme,
                                        {
                                            let luri = mp.local_uri.clone();
                                            let auri = mp.atlas_uri.clone();
                                            let pname = mp.project_name.clone();
                                            let pkl = format!("mongo-local:{}", mp.id);
                                            let pka = format!("mongo-atlas:{}", mp.id);
                                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                                this.dm_open_menu = None;
                                                this.dm_menu_pos = None;
                                                if !luri.trim().is_empty() {
                                                    this.spawn_dm_probe(
                                                        pkl.clone(),
                                                        format!("{pname} (Local)"),
                                                        luri.clone(),
                                                        false,
                                                        cx,
                                                    );
                                                }
                                                if !auri.trim().is_empty() {
                                                    this.spawn_dm_probe(
                                                        pka.clone(),
                                                        format!("{pname} (Atlas)"),
                                                        auri.clone(),
                                                        false,
                                                        cx,
                                                    );
                                                }
                                                this.showcase_toast(
                                                    ToastKind::Info,
                                                    format!("Đang kiểm tra {pname} (Local & Atlas)..."),
                                                    cx,
                                                );
                                            })
                                        },
                                    ))
                                    .child(mk_menu_item(format!("mg-m-del-{}", mp.id), "data_mgr.remove_btn", theme.danger).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                            this.dm_open_menu = None;
                                            this.dm_menu_pos = None;
                                            this.dm_pending_delete_mongo = Some(del_id.clone());
                                            let lang = this.settings.language;
                                            this.open_confirm_dialog(
                                                DialogKind::ConfirmRemoveMongoProject,
                                                "dialog.dm_remove_mongo.title",
                                                crate::i18n::t(lang, "dialog.dm_remove_mongo.body").to_string(),
                                                "dialog.dm_remove_mongo.confirm",
                                                true,
                                                cx,
                                            );
                                        }),
                                    )),
                            ),
                    )
                    .with_priority(800);
                    more_wrap = more_wrap.child(popover);
                }

                let rc_dm_id = mp.id.clone();
                mongo_section = mongo_section.child(
                    widgets::card(&theme)
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .p(px(12.))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                                this.dm_open_menu = Some(rc_dm_id.clone());
                                this.dm_menu_pos = Some(event.position);
                                this.app_mgr_open_menu = None;
                                this.app_mgr_menu_pos = None;
                                this.wc_open_menu = None;
                                this.wc_menu_pos = None;
                                this.lic_open_menu = None;
                                this.lic_menu_pos = None;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(10.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.text)
                                                .child(match (mp.has_local(), mp.has_atlas()) {
                                                    (true, true) => format!(
                                                        "{}  (Atlas: {atlas_count} · Local: {local_count})",
                                                        mp.project_name
                                                    ),
                                                    (true, false) => format!(
                                                        "{}  (Local: {local_count})",
                                                        mp.project_name
                                                    ),
                                                    (false, true) => format!(
                                                        "{}  (Atlas: {atlas_count})",
                                                        mp.project_name
                                                    ),
                                                    (false, false) => mp.project_name.clone(),
                                                }),
                                        )
                                        .when(mp.has_local(), |d| {
                                            d.child(Self::dm_probe_badge(
                                                "Local",
                                                self.dm_probe_status
                                                    .get(&format!("mongo-local:{}", mp.id)),
                                                &theme,
                                            ))
                                        })
                                        .when(mp.has_atlas(), |d| {
                                            d.child(Self::dm_probe_badge(
                                                "Atlas",
                                                self.dm_probe_status
                                                    .get(&format!("mongo-atlas:{}", mp.id)),
                                                &theme,
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(theme.muted)
                                        .child(widgets::truncate(&masked_uri, 78)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .when(busy, |d| {
                                    d.child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(theme.accent)
                                            .child(crate::i18n::t(lang, "data_mgr.mongo_busy")),
                                    )
                                })
                                .child(more_wrap),
                        ),
                );
            }
        }

        let dm_list_max_h = (self.viewport_height - 235.0).max(240.0);
        let mut dm_scroll = div()
            .id("dm-scroll-body")
            .w_full()
            .max_h(px(dm_list_max_h))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(16.))
            .pr(px(4.))
            .child(mongo_section)
            .child(connections_section);

        if let Some(inspect) = &snap.sqlite_inspect {
            let mut section = div().flex().flex_col().gap(px(8.)).child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(crate::i18n::t(lang, "data_mgr.sqlite_tables")),
            );
            match inspect {
                Ok(res) => {
                    for tbl in &res.tables {
                        section = section.child(
                            widgets::card(&theme)
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .p(px(10.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text)
                                        .child(tbl.name.clone()),
                                )
                                .child(
                                    div().text_size(px(11.)).text_color(theme.muted).child(
                                        crate::i18n::t(lang, "data_mgr.sqlite_rows")
                                            .replace("{}", &tbl.row_count.to_string()),
                                    ),
                                ),
                        );
                    }
                }
                Err(err) => {
                    section = section.child(
                        widgets::card(&theme).p(px(12.)).child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.danger)
                                .child(err.clone()),
                        ),
                    );
                }
            }
            dm_scroll = dm_scroll.child(section);
        }

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(header_actions),
            ))
            .child(dm_strip)
            .child(dm_scroll)
    }

    fn windows_care_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(crate::modules::ModuleId::WindowsCare);
        let snap = &self.windows_care;

        let refresh_label = if self.win_care_refresh_busy {
            crate::i18n::t(lang, "win_care.refreshing")
        } else {
            crate::i18n::t(lang, "common.refresh")
        };
        let refresh_btn = widgets::loading_icon_button(
            "win-care-refresh",
            Icon::RefreshCw,
            refresh_label,
            self.win_care_refresh_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.win_care_refresh_busy {
                return;
            }
            this.win_care_refresh_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let snap = cx
                    .background_executor()
                    .spawn(async move {
                        crate::modules::windows_care::WindowsCareSnapshot::load_native()
                    })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.windows_care = snap;
                    view.win_care_refresh_busy = false;
                    cx.notify();
                });
            })
            .detach();
        }));

        let wc_history_btn = widgets::icon_button(
            "win-care-history",
            Icon::FileText,
            if self.wc_history.is_empty() {
                "Lịch sử & chi tiết lỗi".to_string()
            } else {
                format!("Lịch sử & chi tiết lỗi ({})", self.wc_history.len())
            },
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.slideover = Some(SlideoverKind::WindowsCareHistory);
            cx.notify();
        }));

        let wc_config_btn = widgets::icon_button(
            "win-care-config",
            Icon::Settings,
            crate::i18n::t(lang, "module.settings_btn"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.slideover = Some(SlideoverKind::WindowsCareConfig);
            cx.notify();
        }));

        let wc_header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(wc_history_btn)
            .child(wc_config_btn)
            .child(refresh_btn)
            .into_any_element();

        let _stat_tile = |label: &'static str, value: SharedString, accent: bool| {
            widgets::card(&theme)
                .flex()
                .flex_col()
                .gap(px(6.))
                .p(px(14.))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(crate::i18n::t(lang, label)),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if accent { theme.accent } else { theme.text })
                        .child(value),
                )
                .into_any_element()
        };

        let (total_reclaim, total_truncated) = snap.total_reclaimable_bytes();
        let total_reclaim_fmt =
            crate::modules::windows_care::format_bytes(total_reclaim, total_truncated);
        let elevated = crate::modules::windows_care::is_elevated();
        let wc_strip = div()
            .id("wc-status-strip")
            .cursor_pointer()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(12.))
            .py(px(8.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.r(8.))
            .hover(|s| s.bg(theme.bg_alt))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.slideover = Some(SlideoverKind::WindowsCareConfig);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(format!("{} ({})", snap.hostname, snap.username)),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(format!("{} · {}", snap.os, snap.arch)),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.accent)
                            .child(format!("{} cores", snap.cpu_cores)),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.success)
                            .child(format!("Dọn ước tính: {total_reclaim_fmt}")),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if elevated {
                                theme.success
                            } else {
                                theme.warning
                            })
                            .child(if elevated {
                                "Quyền: Admin"
                            } else {
                                "Quyền: Thường"
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(!elevated, |d| {
                        d.child(
                            widgets::secondary_button(
                                "wc-relaunch-admin",
                                "Mở bằng Admin",
                                &theme,
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                cx.stop_propagation();
                                match crate::modules::windows_care::relaunch_as_admin() {
                                    Ok(()) => cx.quit(),
                                    Err(err) => this.showcase_toast(ToastKind::Danger, err, cx),
                                }
                            })),
                        )
                    })
                    .child(icon(Icon::ChevronRight, 14.0, theme.muted)),
            );

        let safe_clean_btn = widgets::button_with_icon(
            "wc-clean-safe-btn",
            Icon::Trash2,
            if self.win_care_clean_busy {
                "Đang dọn..."
            } else {
                "Dọn mục an toàn"
            },
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.win_care_clean_busy {
                return;
            }
            let lang = this.settings.language;
            this.open_confirm_dialog(
                DialogKind::CleanWindowsSafe,
                "dialog.win_care_clean_safe.title",
                crate::i18n::t(lang, "dialog.win_care_clean_safe.body").to_string(),
                "dialog.win_care_clean_safe.confirm",
                true,
                cx,
            );
        }));

        let selected_count = self.wc_selected_cleanup.len();
        let clean_selected_btn = widgets::button_with_icon(
            "wc-clean-selected-btn",
            Icon::Check,
            format!("Dọn đã chọn ({selected_count})"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.win_care_clean_busy {
                return;
            }
            if this.wc_selected_cleanup.is_empty() {
                this.showcase_toast(ToastKind::Info, "Hãy tích chọn ít nhất 1 mục để dọn.", cx);
                return;
            }
            let lang = this.settings.language;
            this.open_confirm_dialog(
                DialogKind::CleanWindowsSelected,
                "dialog.win_care_clean_selected.title",
                crate::i18n::t(lang, "dialog.win_care_clean_selected.body").to_string(),
                "dialog.win_care_clean_selected.confirm",
                true,
                cx,
            );
        }));

        let mut group_pills = div().flex().flex_wrap().items_center().gap(px(6.)).child(
            div()
                .id("wc-group-all")
                .cursor_pointer()
                .px(px(10.))
                .py(px(4.))
                .text_size(px(11.))
                .bg(if self.wc_cleanup_group.is_none() {
                    theme.accent
                } else {
                    theme.bg_alt
                })
                .text_color(if self.wc_cleanup_group.is_none() {
                    theme.on_accent
                } else {
                    theme.text
                })
                .border_1()
                .border_color(if self.wc_cleanup_group.is_none() {
                    theme.accent
                } else {
                    theme.border
                })
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.wc_cleanup_group = None;
                    cx.notify();
                }))
                .child("Tất cả"),
        );
        for grp in crate::modules::windows_care::CleanupGroup::ALL {
            let active = self.wc_cleanup_group == Some(grp);
            group_pills = group_pills.child(
                div()
                    .id(format!("wc-group-{}", grp.label()))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(4.))
                    .text_size(px(11.))
                    .bg(if active { theme.accent } else { theme.bg_alt })
                    .text_color(if active {
                        theme.on_accent
                    } else {
                        theme.text
                    })
                    .border_1()
                    .border_color(if active { theme.accent } else { theme.border })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.wc_cleanup_group = Some(grp);
                        cx.notify();
                    }))
                    .child(grp.label()),
            );
        }

        let total_label = crate::i18n::t(lang, "win_care.total_reclaimable").replace(
            "{}",
            &total_reclaim_fmt,
        );
        let mut list = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(group_pills)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.accent)
                                    .child(total_label),
                            )
                            .when(selected_count > 0, |d| d.child(clean_selected_btn))
                            .child(safe_clean_btn),
                    ),
            );

        for row in snap
            .cleanup_preview
            .iter()
            .filter(|r| self.wc_cleanup_group.is_none_or(|g| r.spec.group == g))
        {
            let privilege_label = if row.spec.requires_admin {
                crate::i18n::t(lang, "win_care.admin_required")
            } else {
                crate::i18n::t(lang, "win_care.no_admin")
            };
            let path_display = row
                .resolved_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| row.spec.target_hint.to_string());
            let spec_id = row.spec.id;
            let spec_name = row.spec.name;
            let spec_path = row.resolved_path.clone();
            let path_for_copy = path_display.clone();
            let can_open = spec_id == "CLEAN_RECYCLE_BIN" || row.exists;
            let is_menu_open = self.wc_open_menu == Some(spec_id);

            let menu_btn = widgets::icon_button(
                format!("wc-menu-{spec_id}"),
                Icon::Ellipsis,
                "Thao tác",
                &theme,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                if this.wc_open_menu == Some(spec_id) && this.wc_menu_pos.is_none() {
                    this.wc_open_menu = None;
                } else {
                    this.wc_open_menu = Some(spec_id);
                }
                this.wc_menu_pos = None;
                this.app_mgr_open_menu = None;
                this.dm_open_menu = None;
                this.lic_open_menu = None;
                cx.notify();
            }));

            let menu_el = if is_menu_open {
                let p_open = spec_path.clone();
                let p_copy = path_for_copy.clone();
                let p_clean = spec_path.clone();
                let mut items: Vec<AnyElement> =
                    vec![crate::components::dropdown_menu::menu_item(
                        format!("wc-clean-{spec_id}"),
                        "Dọn dẹp mục này",
                        theme.danger,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            if this.win_care_clean_busy {
                                return;
                            }
                            let lang = this.settings.language;
                            let detail = match &p_clean {
                                Some(p) => format!(
                                    "{spec_name}\n{}\n\n{}",
                                    p.display(),
                                    crate::i18n::t(lang, "dialog.win_care_clean_target.body")
                                ),
                                None => format!(
                                    "{spec_name}\n\n{}",
                                    crate::i18n::t(lang, "dialog.win_care_clean_target.body")
                                ),
                            };
                            this.open_confirm_dialog(
                                DialogKind::CleanWindowsTarget { id: spec_id },
                                "dialog.win_care_clean_target.title",
                                detail,
                                "dialog.win_care_clean_target.confirm",
                                true,
                                cx,
                            );
                        }),
                    )];
                if can_open {
                    items.push(crate::components::dropdown_menu::menu_item(
                        format!("wc-open-{spec_id}"),
                        "Mở thư mục",
                        theme.text,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            if let Err(err) = crate::modules::windows_care::open_target_folder(
                                spec_id,
                                p_open.as_deref(),
                            ) {
                                this.showcase_toast(ToastKind::Danger, err, cx);
                            }
                            cx.notify();
                        }),
                    ));
                }
                items.push(crate::components::dropdown_menu::menu_item(
                    format!("wc-copy-{spec_id}"),
                    "Sao chép đường dẫn",
                    theme.text,
                    &theme,
                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.wc_open_menu = None;
                        this.wc_menu_pos = None;
                        cx.write_to_clipboard(ClipboardItem::new_string(p_copy.clone()));
                        this.showcase_toast(ToastKind::Info, "Đã sao chép đường dẫn.", cx);
                        cx.notify();
                    }),
                ));
                items.push(crate::components::dropdown_menu::menu_item(
                    format!("wc-rescan-{spec_id}"),
                    "Quét lại",
                    theme.muted,
                    &theme,
                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.wc_open_menu = None;
                        this.wc_menu_pos = None;
                        if this.win_care_refresh_busy {
                            return;
                        }
                        this.win_care_refresh_busy = true;
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            let snap = cx
                                .background_executor()
                                .spawn(async move {
                                    crate::modules::windows_care::WindowsCareSnapshot::load_native()
                                })
                                .await;
                            let _ = this.update(cx, |view, cx| {
                                view.windows_care = snap;
                                view.win_care_refresh_busy = false;
                                cx.notify();
                            });
                        })
                        .detach();
                    }),
                ));
                let mut panel = div()
                    .w(px(210.))
                    .p(px(4.))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border_strong)
                    .rounded(theme.r(8.))
                    .when(theme.shadows_enabled, |s| s.shadow_lg())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .flex()
                    .flex_col()
                    .gap(px(2.));
                for item in items {
                    panel = panel.child(item);
                }
                Some(
                    deferred(
                        crate::components::dropdown_menu::anchored_at(self.wc_menu_pos)
                            .child(panel),
                    )
                    .with_priority(800)
                    .into_any_element(),
                )
            } else {
                None
            };

            let mut menu_wrap = div().relative().child(menu_btn);
            if let Some(el) = menu_el {
                menu_wrap = menu_wrap.child(el);
            }

            let row_card = widgets::card(&theme)
                .id(format!("wc-row-{spec_id}"))
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .p(px(12.))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                        this.wc_open_menu = Some(spec_id);
                        this.wc_menu_pos = Some(event.position);
                        this.app_mgr_open_menu = None;
                        this.dm_open_menu = None;
                        this.lic_open_menu = None;
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .min_w(px(0.))
                        .child(
                            widgets::checkbox(
                                format!("wc-chk-{spec_id}"),
                                self.wc_selected_cleanup.contains(spec_id),
                                false,
                                spec_name,
                                &theme,
                            )
                            .on_click(cx.listener(
                                move |this, checked: &bool, _window, cx| {
                                    if *checked {
                                        this.wc_selected_cleanup.insert(spec_id);
                                    } else {
                                        this.wc_selected_cleanup.remove(spec_id);
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.text)
                                                .child(spec_name),
                                        )
                                        .child(
                                            div()
                                                .px(px(6.))
                                                .py(px(1.))
                                                .text_size(px(10.))
                                                .bg(theme.bg_alt)
                                                .text_color(theme.muted)
                                                .child(row.spec.group.label()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(theme.muted)
                                        .child(widgets::truncate(&path_display, 72)),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if row.spec.requires_admin {
                                            theme.warning
                                        } else {
                                            theme.success
                                        })
                                        .child(privilege_label),
                                )
                                .child(div().text_size(px(10.)).text_color(theme.muted).child(
                                    match row.size_bytes {
                                        Some(sz) => crate::modules::windows_care::format_bytes(
                                            sz,
                                            row.size_truncated,
                                        ),
                                        None if row.exists => "exists".to_string(),
                                        None => "special / missing".to_string(),
                                    },
                                )),
                        )
                        .child(menu_wrap),
                );

            list = list.child(row_card);
        }

        let admin_label = crate::i18n::t(lang, "quick_launch.as_admin");
        let admin_toggle = widgets::checkbox(
            "wc-quick-launch-admin",
            self.quick_launch_as_admin,
            false,
            admin_label,
            &theme,
        )
        .label(admin_label)
        .on_click(cx.listener(|this, checked: &bool, _window, cx| {
            this.quick_launch_as_admin = *checked;
            this.settings.quick_launch_as_admin = *checked;
            if let Some(p) = &this.paths {
                let _ = this.settings.save(&p.settings_file());
            }
            cx.notify();
        }));

        let mut quick_launch = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "quick_launch.heading")),
                    )
                    .child(admin_toggle),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "quick_launch.note")),
            );
        for cmd in crate::modules::windows_care::QUICK_LAUNCH_WINCARE {
            quick_launch = quick_launch.child(self.quick_launch_card(
                cmd.id,
                cmd.label,
                cmd.command,
                &theme,
                cx,
            ));
        }

        let mut tab_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(2.))
            .border_b_1()
            .border_color(theme.border);
        for tab in crate::modules::windows_care::WindowsCareTab::ALL {
            let active = self.wc_tab == tab;
            tab_bar = tab_bar.child(
                div()
                    .id(format!("wc-tab-{}", tab.label()))
                    .role(Role::Tab)
                    .cursor_pointer()
                    .px(px(12.))
                    .py(px(7.))
                    .text_size(px(12.))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .bg(if active { theme.surface } else { gpui::transparent_black() })
                    .text_color(if active { theme.accent } else { theme.muted })
                    .border_b_2()
                    .border_color(if active {
                        theme.accent
                    } else {
                        gpui::transparent_black()
                    })
                    .hover(|h| h.text_color(theme.text))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.wc_tab = tab;
                        this.wc_open_menu = None;
                        this.wc_menu_pos = None;
                        cx.notify();
                    }))
                    .child(tab.label()),
            );
        }

        let active_body = match self.wc_tab {
            crate::modules::windows_care::WindowsCareTab::Cleanup => list.into_any_element(),
            crate::modules::windows_care::WindowsCareTab::Security => {
                self.wc_security_tab(&theme, cx)
            }
            crate::modules::windows_care::WindowsCareTab::Repair => {
                self.wc_repair_tab(&theme, cx)
            }
            crate::modules::windows_care::WindowsCareTab::Services => {
                self.wc_services_tab(&theme, cx)
            }
            crate::modules::windows_care::WindowsCareTab::Tweaks => {
                self.wc_tweaks_tab(&theme, cx)
            }
            crate::modules::windows_care::WindowsCareTab::Safety => {
                self.wc_safety_tab(quick_launch.into_any_element(), &theme, cx)
            }
        };

        let wc_list_max_h = (self.viewport_height - 275.0).max(240.0);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(wc_header_actions),
            ))
            .child(wc_strip)
            .child(tab_bar)
            .child(
                div()
                    .id("wc-scroll-body")
                    .w_full()
                    .max_h(px(wc_list_max_h))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .pr(px(4.))
                    .child(active_body),
            )
    }

    fn open_wc_context_menu_at(
        &mut self,
        menu_key: &'static str,
        pos: Option<Point<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        if pos.is_none() && self.wc_open_menu == Some(menu_key) && self.wc_menu_pos.is_none() {
            self.wc_open_menu = None;
        } else {
            self.wc_open_menu = Some(menu_key);
        }
        self.wc_menu_pos = pos;
        self.app_mgr_open_menu = None;
        self.dm_open_menu = None;
        self.lic_open_menu = None;
        self.td_open_menu = None;
        cx.notify();
    }

    fn wc_more_menu_wrap(
        &self,
        menu_key: &'static str,
        items: Vec<AnyElement>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = self.wc_open_menu == Some(menu_key);
        let more_btn = widgets::icon_button(
            format!("wc-ctx-btn-{menu_key}"),
            Icon::Ellipsis,
            "Thao tác",
            theme,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.open_wc_context_menu_at(menu_key, None, cx);
        }));
        let mut wrap = div().relative().child(more_btn);
        if is_open {
            let mut panel = div()
                .id(format!("wc-ctx-panel-{menu_key}"))
                .w(px(210.))
                .p(px(4.))
                .bg(theme.surface)
                .border_1()
                .border_color(theme.border_strong)
                .rounded(theme.r(8.))
                .when(theme.shadows_enabled, |s| s.shadow_lg())
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .flex()
                .flex_col()
                .gap(px(2.));
            for item in items {
                panel = panel.child(item);
            }
            wrap = wrap.child(
                deferred(
                    crate::components::dropdown_menu::anchored_at(self.wc_menu_pos).child(panel),
                )
                .with_priority(800),
            );
        }
        wrap.into_any_element()
    }

    fn wc_security_tab(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let busy = self.wc_security_busy;
        let scan_btn = widgets::loading_button(
            "wc-sec-scan-btn",
            "Quét bảo mật",
            "Đang quét...",
            busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.wc_security_busy {
                return;
            }
            this.wc_security_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let report = cx
                    .background_executor()
                    .spawn(async move { crate::modules::windows_care::run_security_audit() })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    let score = report.score;
                    view.wc_security = Some(report);
                    view.wc_security_busy = false;
                    view.showcase_toast(
                        if score >= 80 {
                            ToastKind::Success
                        } else {
                            ToastKind::Warning
                        },
                        format!("Điểm bảo mật hệ thống: {score}/100."),
                        cx,
                    );
                    cx.notify();
                });
            })
            .detach();
        }));

        let mut col = div().flex().flex_col().gap(px(10.)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(match &self.wc_security {
                    Some(rep) => {
                        let color = if rep.score >= 80 {
                            theme.success
                        } else if rep.score >= 50 {
                            theme.warning
                        } else {
                            theme.danger
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(color)
                                    .child(format!("{}/100", rep.score)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.muted)
                                    .child("Security Score (read-only)"),
                            )
                    }
                    None => div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child("Nhấn 'Quét bảo mật' để kiểm tra Defender, Firewall, UAC, RDP, SMBv1, SmartScreen, BitLocker và TPM."),
                })
                .child(scan_btn),
        );

        if let Some(rep) = &self.wc_security {
            for item in &rep.items {
                let (ic, color) = match item.level {
                    crate::modules::windows_care::SecurityLevel::Ok => {
                        (Icon::CircleCheck, theme.success)
                    }
                    crate::modules::windows_care::SecurityLevel::Warning => {
                        (Icon::TriangleAlert, theme.warning)
                    }
                    crate::modules::windows_care::SecurityLevel::Critical => {
                        (Icon::CircleX, theme.danger)
                    }
                    crate::modules::windows_care::SecurityLevel::Unknown => {
                        (Icon::Info, theme.muted)
                    }
                };
                let uri = item.settings_uri;
                let item_id = item.id;
                let copy_text = format!("{}: {} ({})", item.title, item.status_text, item.detail);
                let sec_items = if self.wc_open_menu == Some(item_id) {
                    vec![
                        crate::components::dropdown_menu::menu_item(
                            format!("wc-sec-ctx-open-{item_id}"),
                            "Mở Windows Settings",
                            theme.text,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.wc_open_menu = None;
                                this.wc_menu_pos = None;
                                crate::modules::windows_care::open_windows_settings(uri);
                                cx.notify();
                            }),
                        ),
                        crate::components::dropdown_menu::menu_item(
                            format!("wc-sec-ctx-copy-{item_id}"),
                            "Sao chép trạng thái",
                            theme.muted,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.wc_open_menu = None;
                                this.wc_menu_pos = None;
                                cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
                                this.showcase_toast(ToastKind::Info, "Đã sao chép trạng thái bảo mật.", cx);
                                cx.notify();
                            }),
                        ),
                    ]
                } else {
                    Vec::new()
                };
                let more_wrap = self.wc_more_menu_wrap(item_id, sec_items, &theme, cx);
                col = col.child(
                    widgets::card(&theme)
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .p(px(12.))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                this.open_wc_context_menu_at(item_id, Some(ev.position), cx);
                                cx.stop_propagation();
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .min_w(px(0.))
                                .child(icon(ic, 16.0, color))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.text)
                                                .child(item.title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(theme.muted)
                                                .child(item.detail),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(color)
                                        .child(item.status_text.clone()),
                                )
                                .child(
                                    widgets::icon_button(
                                        format!("wc-sec-open-{}", item.id),
                                        Icon::Settings,
                                        "Mở Windows Settings",
                                        &theme,
                                    )
                                    .on_click(cx.listener(move |_, _: &ClickEvent, _, _| {
                                        crate::modules::windows_care::open_windows_settings(uri);
                                    })),
                                )
                                .child(more_wrap),
                        ),
                );
            }
        }
        let sus_busy = self.wc_suspicious_busy;
        let sus_scan_btn = widgets::loading_button(
            "wc-sus-scan-btn",
            "Quét process/service lạ",
            "Đang quét...",
            sus_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.wc_suspicious_busy {
                return;
            }
            this.wc_suspicious_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let items = cx
                    .background_executor()
                    .spawn(async move { crate::modules::windows_care::scan_suspicious_items() })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    let count = items.len();
                    view.wc_suspicious = Some(items);
                    view.wc_suspicious_busy = false;
                    view.showcase_toast(
                        if count == 0 {
                            ToastKind::Success
                        } else {
                            ToastKind::Warning
                        },
                        if count == 0 {
                            "Không phát hiện process/service bất thường.".to_string()
                        } else {
                            format!("Phát hiện {count} mục cần kiểm tra.")
                        },
                        cx,
                    );
                    cx.notify();
                });
            })
            .detach();
        }));
        col = col.child(
            div()
                .mt(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child("Kiểm tra tiến trình & dịch vụ lạ (chỉ đọc)"),
                )
                .child(sus_scan_btn),
        );
        if let Some(items) = &self.wc_suspicious {
            if items.is_empty() {
                col = col.child(
                    widgets::card(&theme).p(px(12.)).child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.success)
                            .child("An toàn: không phát hiện process hoặc service chạy từ thư mục tạm/bất thường."),
                    ),
                );
            } else {
                for (idx, it) in items.iter().enumerate() {
                    let dir_path = std::path::Path::new(&it.path)
                        .parent()
                        .map(|p| p.to_path_buf());
                    col = col.child(
                        widgets::card(&theme)
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .p(px(12.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.warning)
                                            .child(format!(
                                                "[{}] {} {}",
                                                it.kind,
                                                it.name,
                                                it.pid
                                                    .map(|p| format!("(PID {p})"))
                                                    .unwrap_or_default()
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(theme.muted)
                                            .child(widgets::truncate(&it.reason, 90)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.))
                                            .text_color(theme.muted)
                                            .child(widgets::truncate(&it.path, 96)),
                                    ),
                            )
                            .when_some(dir_path, |d, p| {
                                d.child(
                                    widgets::icon_button(
                                        format!("wc-sus-dir-{idx}"),
                                        Icon::FolderOpen,
                                        "Mở thư mục",
                                        &theme,
                                    )
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        if let Err(err) =
                                            crate::modules::windows_care::open_target_folder(
                                                "wc-sus",
                                                Some(&p),
                                            )
                                        {
                                            this.showcase_toast(ToastKind::Danger, err, cx);
                                        }
                                    })),
                                )
                            }),
                    );
                }
            }
        }
        col.into_any_element()
    }

    fn wc_repair_tab(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let last_log = self.wc_repair_last_log.clone();
        let mut col = div().flex().flex_col().gap(px(8.)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child("Mỗi tác vụ chạy nền kèm log UTF-8 và yêu cầu xác nhận trước khi thực thi."),
                )
                .when_some(last_log, |d, (lt, lp)| {
                    d.child(
                        widgets::icon_button(
                            "wc-repair-open-log",
                            Icon::FileText,
                            "Mở log sửa lỗi gần nhất",
                            &theme,
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, _| {
                            let shell = crate::services::shell::resolve_shell(
                                &this.settings.preferred_shell,
                                &this.detected_shells,
                            );
                            crate::services::shell::open_log_tail_window(
                                shell.as_ref(),
                                &lp,
                                &lt,
                            );
                        })),
                    )
                }),
        );

        for spec in crate::modules::windows_care::REPAIR_CATALOG {
            let busy = self.wc_repair_busy == Some(spec.id);
            let id = spec.id;
            let title = spec.title;
            let preview = spec.command_preview;
            let admin = spec.requires_admin;
            let rep_items = if self.wc_open_menu == Some(id) {
                vec![
                    crate::components::dropdown_menu::menu_item(
                        format!("wc-rep-ctx-run-{id}"),
                        "Chạy tác vụ sửa lỗi",
                        theme.text,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            if this.wc_repair_busy.is_some() {
                                return;
                            }
                            this.open_confirm_dialog(
                                DialogKind::RunWindowsRepair { id },
                                "dialog.wc_repair.title",
                                format!("{title}\n\nLệnh: {preview}"),
                                "dialog.wc_repair.confirm",
                                admin,
                                cx,
                            );
                        }),
                    ),
                    crate::components::dropdown_menu::menu_item(
                        format!("wc-rep-ctx-copy-{id}"),
                        "Sao chép lệnh",
                        theme.muted,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(preview.to_string()));
                            this.showcase_toast(ToastKind::Info, "Đã sao chép lệnh sửa lỗi.", cx);
                            cx.notify();
                        }),
                    ),
                ]
            } else {
                Vec::new()
            };
            let more_wrap = self.wc_more_menu_wrap(id, rep_items, &theme, cx);
            col = col.child(
                widgets::card(&theme)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .p(px(12.))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            this.open_wc_context_menu_at(id, Some(ev.position), cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .text_size(px(10.))
                                            .bg(theme.bg_alt)
                                            .text_color(theme.muted)
                                            .child(spec.group),
                                    )
                                    .when(admin, |d| {
                                        d.child(
                                            div()
                                                .text_size(px(10.))
                                                .text_color(theme.warning)
                                                .child("Admin"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child(spec.description),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.accent)
                                    .child(preview),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                widgets::button_with_icon(
                                    format!("wc-rep-run-{id}"),
                                    if busy { Icon::RefreshCw } else { Icon::Wrench },
                                    if busy { "Đang chạy..." } else { "Chạy" },
                                    &theme,
                                )
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    if this.wc_repair_busy.is_some() {
                                        return;
                                    }
                                    this.open_confirm_dialog(
                                        DialogKind::RunWindowsRepair { id },
                                        "dialog.wc_repair.title",
                                        format!("{title}\n\nLệnh: {preview}"),
                                        "dialog.wc_repair.confirm",
                                        admin,
                                        cx,
                                    );
                                })),
                            )
                            .child(more_wrap),
                    ),
            );
        }
        col.into_any_element()
    }

    fn wc_services_tab(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let busy = self.wc_services_busy;
        let refresh_btn = widgets::loading_button(
            "wc-svc-refresh",
            "Quét Services",
            "Đang tải...",
            busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.wc_services_busy {
                return;
            }
            this.wc_services_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let rows = cx
                    .background_executor()
                    .spawn(async move { crate::modules::windows_care::load_services_status() })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.wc_services = rows;
                    view.wc_services_busy = false;
                    cx.notify();
                });
            })
            .detach();
        }));

        let svc_rec_btn = widgets::button_with_icon(
            "wc-svc-preset-rec",
            Icon::Check,
            "Áp dụng đề xuất",
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.open_confirm_dialog(
                DialogKind::ApplyWindowsServicePreset { recommended: true },
                "dialog.wc_svc_preset.title",
                "Đặt tất cả dịch vụ quản lý theo cấu hình đề xuất an toàn (kiểu WinUtil Standard)? Cần quyền Admin."
                    .to_string(),
                "dialog.wc_svc_preset.confirm",
                false,
                cx,
            );
        }));
        let svc_def_btn = widgets::secondary_button(
            "wc-svc-preset-def",
            "Khôi phục mặc định",
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.open_confirm_dialog(
                DialogKind::ApplyWindowsServicePreset { recommended: false },
                "dialog.wc_svc_preset.title",
                "Khôi phục tất cả dịch vụ quản lý về chế độ khởi động mặc định của Windows? Cần quyền Admin."
                    .to_string(),
                "dialog.wc_svc_preset.confirm",
                false,
                cx,
            );
        }));

        let mut col = div().flex().flex_col().gap(px(8.)).child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child("Danh sách dịch vụ Windows an toàn để tối ưu (thay đổi StartupType cần quyền Admin)."),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .child(widgets::icon_button(
                            "wc-open-services-msc",
                            Icon::Settings,
                            "Mở services.msc",
                            &theme,
                        ).on_click(cx.listener(|_, _: &ClickEvent, _, _| {
                            crate::modules::windows_care::open_windows_settings("services.msc");
                        })))
                        .child(svc_def_btn)
                        .child(svc_rec_btn)
                        .child(refresh_btn),
                ),
        );

        if self.wc_services.is_empty() {
            for spec in crate::modules::windows_care::MANAGED_SERVICES {
                let sname = spec.name;
                let svc_items = if self.wc_open_menu == Some(sname) {
                    vec![
                        crate::components::dropdown_menu::menu_item(
                            format!("wc-svc-empty-ctx-auto-{sname}"),
                            "Đặt Automatic",
                            theme.text,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.wc_open_menu = None;
                                this.wc_menu_pos = None;
                                this.open_confirm_dialog(
                                    DialogKind::ChangeWindowsService {
                                        name: sname,
                                        start_type: "Automatic",
                                    },
                                    "dialog.wc_service.title",
                                    format!("Chuyển dịch vụ {sname} sang chế độ Automatic?"),
                                    "dialog.wc_service.confirm",
                                    false,
                                    cx,
                                );
                            }),
                        ),
                        crate::components::dropdown_menu::menu_item(
                            format!("wc-svc-empty-ctx-man-{sname}"),
                            "Đặt Manual",
                            theme.text,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.wc_open_menu = None;
                                this.wc_menu_pos = None;
                                this.open_confirm_dialog(
                                    DialogKind::ChangeWindowsService {
                                        name: sname,
                                        start_type: "Manual",
                                    },
                                    "dialog.wc_service.title",
                                    format!("Chuyển dịch vụ {sname} sang chế độ Manual?"),
                                    "dialog.wc_service.confirm",
                                    false,
                                    cx,
                                );
                            }),
                        ),
                        crate::components::dropdown_menu::menu_item(
                            format!("wc-svc-empty-ctx-dis-{sname}"),
                            "Tắt (Disabled)",
                            theme.danger,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.wc_open_menu = None;
                                this.wc_menu_pos = None;
                                this.open_confirm_dialog(
                                    DialogKind::ChangeWindowsService {
                                        name: sname,
                                        start_type: "Disabled",
                                    },
                                    "dialog.wc_service.title",
                                    format!("Chuyển dịch vụ {sname} sang chế độ Disabled?"),
                                    "dialog.wc_service.confirm",
                                    true,
                                    cx,
                                );
                            }),
                        ),
                        crate::components::dropdown_menu::menu_item(
                            format!("wc-svc-empty-ctx-copy-{sname}"),
                            "Sao chép tên service",
                            theme.muted,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.wc_open_menu = None;
                                this.wc_menu_pos = None;
                                cx.write_to_clipboard(ClipboardItem::new_string(sname.to_string()));
                                this.showcase_toast(
                                    ToastKind::Info,
                                    format!("Đã sao chép: {sname}"),
                                    cx,
                                );
                                cx.notify();
                            }),
                        ),
                    ]
                } else {
                    Vec::new()
                };
                let more_wrap = self.wc_more_menu_wrap(sname, svc_items, &theme, cx);
                col = col.child(
                    widgets::card(&theme)
                        .p(px(12.))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                this.open_wc_context_menu_at(sname, Some(ev.position), cx);
                                cx.stop_propagation();
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .min_w(px(0.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.text)
                                                .child(format!("{} ({})", spec.display, spec.name)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(theme.muted)
                                                .child(spec.description),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(theme.muted)
                                                .child(format!("Đề xuất: {}", spec.recommended_start)),
                                        )
                                        .child(more_wrap),
                                ),
                        ),
                );
            }
            return col.into_any_element();
        }

        for row in &self.wc_services {
            let sname = row.spec.name;
            let status_color = if row.status.eq_ignore_ascii_case("Running") {
                theme.success
            } else {
                theme.muted
            };
            let mut mode_btns = div().flex().items_center().gap(px(4.));
            for st in ["Automatic", "Manual", "Disabled"] {
                let active = row.start_type.eq_ignore_ascii_case(st);
                let short = match st {
                    "Automatic" => "Auto",
                    "Manual" => "Manual",
                    _ => "Off",
                };
                mode_btns = mode_btns.child(
                    div()
                        .id(format!("wc-svc-{sname}-{st}"))
                        .cursor_pointer()
                        .px(px(8.))
                        .py(px(4.))
                        .text_size(px(10.))
                        .bg(if active { theme.accent } else { theme.bg_alt })
                        .text_color(if active {
                            theme.on_accent
                        } else {
                            theme.text
                        })
                        .border_1()
                        .border_color(if active { theme.accent } else { theme.border })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.open_confirm_dialog(
                                DialogKind::ChangeWindowsService {
                                    name: sname,
                                    start_type: st,
                                },
                                "dialog.wc_service.title",
                                format!("Chuyển dịch vụ {sname} sang chế độ {st}?"),
                                "dialog.wc_service.confirm",
                                st == "Disabled",
                                cx,
                            );
                        }))
                        .child(short),
                );
            }
            let svc_items = if self.wc_open_menu == Some(sname) {
                vec![
                    crate::components::dropdown_menu::menu_item(
                        format!("wc-svc-ctx-auto-{sname}"),
                        "Đặt Automatic",
                        theme.text,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            this.open_confirm_dialog(
                                DialogKind::ChangeWindowsService {
                                    name: sname,
                                    start_type: "Automatic",
                                },
                                "dialog.wc_service.title",
                                format!("Chuyển dịch vụ {sname} sang chế độ Automatic?"),
                                "dialog.wc_service.confirm",
                                false,
                                cx,
                            );
                        }),
                    ),
                    crate::components::dropdown_menu::menu_item(
                        format!("wc-svc-ctx-man-{sname}"),
                        "Đặt Manual",
                        theme.text,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            this.open_confirm_dialog(
                                DialogKind::ChangeWindowsService {
                                    name: sname,
                                    start_type: "Manual",
                                },
                                "dialog.wc_service.title",
                                format!("Chuyển dịch vụ {sname} sang chế độ Manual?"),
                                "dialog.wc_service.confirm",
                                false,
                                cx,
                            );
                        }),
                    ),
                    crate::components::dropdown_menu::menu_item(
                        format!("wc-svc-ctx-dis-{sname}"),
                        "Tắt (Disabled)",
                        theme.danger,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            this.open_confirm_dialog(
                                DialogKind::ChangeWindowsService {
                                    name: sname,
                                    start_type: "Disabled",
                                },
                                "dialog.wc_service.title",
                                format!("Chuyển dịch vụ {sname} sang chế độ Disabled?"),
                                "dialog.wc_service.confirm",
                                true,
                                cx,
                            );
                        }),
                    ),
                    crate::components::dropdown_menu::menu_item(
                        format!("wc-svc-ctx-copy-{sname}"),
                        "Sao chép tên service",
                        theme.muted,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(sname.to_string()));
                            this.showcase_toast(ToastKind::Info, format!("Đã sao chép: {sname}"), cx);
                            cx.notify();
                        }),
                    ),
                ]
            } else {
                Vec::new()
            };
            let more_wrap = self.wc_more_menu_wrap(sname, svc_items, &theme, cx);
            col = col.child(
                widgets::card(&theme)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .p(px(12.))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            this.open_wc_context_menu_at(sname, Some(ev.position), cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(format!("{} ({})", row.spec.display, sname)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.))
                                            .text_color(status_color)
                                            .child(row.status.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child(format!(
                                        "{} · Mặc định: {} · Đề xuất: {}",
                                        row.spec.description,
                                        row.spec.default_start,
                                        row.spec.recommended_start
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(mode_btns)
                            .child(more_wrap),
                    ),
            );
        }
        let st_busy = self.wc_startup_busy;
        let st_scan_btn = widgets::loading_button(
            "wc-startup-scan",
            "Quét Startup",
            "Đang tải...",
            st_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.wc_startup_busy {
                return;
            }
            this.wc_startup_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let items = cx
                    .background_executor()
                    .spawn(async move { crate::modules::windows_care::load_startup_entries() })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.wc_startup = items;
                    view.wc_startup_busy = false;
                    cx.notify();
                });
            })
            .detach();
        }));
        col = col.child(
            div()
                .mt(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child("Ứng dụng khởi động cùng Windows (Run)"),
                )
                .child(st_scan_btn),
        );
        for (idx, st) in self.wc_startup.iter().enumerate() {
            let h = st.hive.clone();
            let n = st.name.clone();
            let is_on = st.enabled;
            let next_on = !is_on;
            col = col.child(
                widgets::card(&theme)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .p(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(st.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .px(px(5.))
                                            .py(px(1.))
                                            .text_size(px(10.))
                                            .bg(theme.bg_alt)
                                            .text_color(theme.muted)
                                            .child(st.hive.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.))
                                            .text_color(if is_on {
                                                theme.success
                                            } else {
                                                theme.muted
                                            })
                                            .child(if is_on { "Đang bật" } else { "Đã tắt" }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted)
                                    .child(widgets::truncate(&st.command, 88)),
                            ),
                    )
                    .child(
                        widgets::secondary_button(
                            format!("wc-st-tg-{idx}"),
                            if is_on { "Tắt" } else { "Bật" },
                            &theme,
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.wc_pending_startup_toggle = Some((h.clone(), n.clone(), next_on));
                            this.open_confirm_dialog(
                                DialogKind::RemoveWindowsStartup,
                                "dialog.wc_remove_startup.title",
                                format!(
                                    "{} '{n}' qua StartupApproved\\Run? (Không xóa khóa Run gốc.)",
                                    if next_on { "Bật lại" } else { "Tắt (Disable)" }
                                ),
                                "dialog.wc_remove_startup.confirm",
                                false,
                                cx,
                            );
                        })),
                    ),
            );
        }
        col.into_any_element()
    }

    fn wc_tweaks_tab(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let make_preset_btn = |id: &'static str, preset: crate::modules::windows_care::TweakPreset, primary: bool| {
            let label = preset.label();
            let b = if primary {
                widgets::button_with_icon(id, Icon::Rocket, label, &theme).into_any_element()
            } else {
                widgets::secondary_button(id, label, &theme).into_any_element()
            };
            div()
                .id(format!("{id}-wrap"))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    if this.wc_tweak_busy.is_some() {
                        return;
                    }
                    let cmds = preset.commands();
                    let count = cmds.len();
                    let verb = if matches!(
                        preset,
                        crate::modules::windows_care::TweakPreset::RestoreDefault
                    ) {
                        "Hoàn tác"
                    } else {
                        "Áp dụng"
                    };
                    let preview_lines = cmds
                        .iter()
                        .map(|(t, _)| format!("• {t}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    this.open_confirm_dialog(
                        DialogKind::RunWindowsTweakPreset { preset },
                        "dialog.wc_preset.title",
                        format!(
                            "Profile '{}' sẽ {verb} {count} mục:\n\n{preview_lines}\n\n(Một số mục cần quyền Admin.)",
                            preset.label()
                        ),
                        "dialog.wc_preset.confirm",
                        matches!(
                            preset,
                            crate::modules::windows_care::TweakPreset::DevPerformance
                                | crate::modules::windows_care::TweakPreset::Gaming
                        ),
                        cx,
                    );
                }))
                .child(b)
        };

        let sel_count = self.wc_selected_tweaks.len();
        let mut col = div().flex().flex_col().gap(px(8.)).child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child("Chọn nhiều tweak bằng checkbox hoặc dùng chế độ 1 nút kiểu WinUtil:"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .when(sel_count > 0, |d| {
                            d.child(
                                widgets::secondary_button(
                                    "wc-tw-sel-rev",
                                    format!("Hoàn tác ({sel_count})"),
                                    &theme,
                                )
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    let n = this.wc_selected_tweaks.len();
                                    this.open_confirm_dialog(
                                        DialogKind::RunSelectedWindowsTweaks { revert: true },
                                        "dialog.wc_tweak.title",
                                        format!("Hoàn tác {n} mục tweak đã tích chọn?"),
                                        "dialog.wc_tweak.confirm",
                                        false,
                                        cx,
                                    );
                                })),
                            )
                            .child(
                                widgets::button_with_icon(
                                    "wc-tw-sel-app",
                                    Icon::Check,
                                    format!("Áp dụng ({sel_count})"),
                                    &theme,
                                )
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    let n = this.wc_selected_tweaks.len();
                                    this.open_confirm_dialog(
                                        DialogKind::RunSelectedWindowsTweaks { revert: false },
                                        "dialog.wc_tweak.title",
                                        format!("Áp dụng {n} mục tweak đã tích chọn? (Một số mục cần quyền Admin.)"),
                                        "dialog.wc_tweak.confirm",
                                        true,
                                        cx,
                                    );
                                })),
                            )
                        })
                        .child(widgets::loading_icon_button(
                            "wc-tw-scan-state",
                            Icon::Search,
                            "Quét trạng thái registry thực tế",
                            self.wc_tweak_states_busy,
                            &theme,
                        ).on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            if this.wc_tweak_states_busy {
                                return;
                            }
                            this.wc_tweak_states_busy = true;
                            cx.notify();
                            cx.spawn(async move |this, cx| {
                                let states = cx
                                    .background_executor()
                                    .spawn(async move {
                                        crate::modules::windows_care::load_tweak_states()
                                    })
                                    .await;
                                let _ = this.update(cx, |view, cx| {
                                    view.wc_tweak_states = states;
                                    view.wc_tweak_states_busy = false;
                                    cx.notify();
                                });
                            })
                            .detach();
                        })))
                        .child(make_preset_btn(
                            "wc-tw-pre-std",
                            crate::modules::windows_care::TweakPreset::Standard,
                            sel_count == 0,
                        ))
                        .child(make_preset_btn(
                            "wc-tw-pre-ent",
                            crate::modules::windows_care::TweakPreset::Enterprise,
                            false,
                        ))
                        .child(make_preset_btn(
                            "wc-tw-pre-game",
                            crate::modules::windows_care::TweakPreset::Gaming,
                            false,
                        ))
                        .child(make_preset_btn(
                            "wc-tw-pre-dev",
                            crate::modules::windows_care::TweakPreset::DevPerformance,
                            false,
                        ))
                        .child(make_preset_btn(
                            "wc-tw-pre-def",
                            crate::modules::windows_care::TweakPreset::RestoreDefault,
                            false,
                        )),
                ),
        );

        let make_power_btn = |id: &'static str, label: &'static str, kind: &'static str, minutes: u32, desc: String| {
            widgets::secondary_button(id, label, &theme).on_click(cx.listener(
                move |this, _: &ClickEvent, _window, cx| {
                    let res = crate::modules::windows_care::set_power_timeout_ac(kind, minutes);
                    let ts = crate::modules::license_center::utc_now_iso8601();
                    match res {
                        Ok(()) => {
                            let msg = format!("Đã đặt {desc}");
                            let entry = crate::modules::windows_care::WcActionLog {
                                timestamp: ts,
                                title: msg.clone(),
                                ok: true,
                                detail: format!("powercfg /change {kind} {minutes}"),
                            };
                            crate::modules::windows_care::append_wc_history_log(
                                this.paths.as_ref().map(|p| p.data.as_path()),
                                &entry,
                            );
                            this.wc_history.insert(0, entry);
                            this.wc_history.truncate(60);
                            this.push_toast(ToastKind::Success, msg);
                        }
                        Err(err) => {
                            let entry = crate::modules::windows_care::WcActionLog {
                                timestamp: ts,
                                title: format!("Đặt {desc}"),
                                ok: false,
                                detail: err.clone(),
                            };
                            crate::modules::windows_care::append_wc_history_log(
                                this.paths.as_ref().map(|p| p.data.as_path()),
                                &entry,
                            );
                            this.wc_history.insert(0, entry);
                            this.wc_history.truncate(60);
                            this.push_toast(ToastKind::Danger, err);
                        }
                    }
                    cx.notify();
                },
            ))
        };

        let pagefile_summary = match &self.wc_pagefile {
            None => "Bấm 'Quét RAM ảo' để xem pagefile.sys hiện tại.".to_string(),
            Some(list) if list.is_empty() => "Không phát hiện pagefile.sys đang hoạt động (có thể đã tắt).".to_string(),
            Some(list) => list
                .iter()
                .map(|p| {
                    let mode = if p.auto_managed { "Tự động" } else { "Thủ công" };
                    format!(
                        "{}: cấp {} MB · đang dùng {} MB · đỉnh {} MB ({mode})",
                        p.name, p.allocated_mb, p.current_mb, p.peak_mb
                    )
                })
                .collect::<Vec<_>>()
                .join("  |  "),
        };

        col = col.child(
            widgets::card(&theme)
                .flex_col()
                .gap(px(8.))
                .p(px(12.))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child("Nguồn, Màn hình & Bộ nhớ ảo (PC / Desktop)"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    widgets::secondary_loading_button(
                                        "wc-pf-scan",
                                        "Quét RAM ảo",
                                        "Đang quét...",
                                        self.wc_pagefile_busy,
                                        &theme,
                                    )
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        if this.wc_pagefile_busy {
                                            return;
                                        }
                                        this.wc_pagefile_busy = true;
                                        cx.notify();
                                        cx.spawn(async move |this, cx| {
                                            let info = cx
                                                .background_executor()
                                                .spawn(async move {
                                                    crate::modules::windows_care::query_pagefile_info()
                                                })
                                                .await;
                                            let _ = this.update(cx, |view, cx| {
                                                view.wc_pagefile = Some(info);
                                                view.wc_pagefile_busy = false;
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                    })),
                                )
                                .child(
                                    widgets::secondary_button(
                                        "wc-open-perf",
                                        "Performance Options",
                                        &theme,
                                    )
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        if let Err(err) =
                                            crate::modules::windows_care::open_system_tool(
                                                "performance",
                                            )
                                        {
                                            this.push_toast(ToastKind::Danger, err);
                                            cx.notify();
                                        }
                                    })),
                                )
                                .child(
                                    widgets::secondary_button(
                                        "wc-open-power",
                                        "Power Options",
                                        &theme,
                                    )
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        if let Err(err) =
                                            crate::modules::windows_care::open_system_tool("power")
                                        {
                                            this.push_toast(ToastKind::Danger, err);
                                            cx.notify();
                                        }
                                    })),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(theme.muted)
                                        .child("Tắt màn hình (AC):"),
                                )
                                .child(make_power_btn(
                                    "wc-pwr-mon-10",
                                    "10p",
                                    "monitor-timeout-ac",
                                    10,
                                    "tắt màn hình sau 10 phút".into(),
                                ))
                                .child(make_power_btn(
                                    "wc-pwr-mon-30",
                                    "30p",
                                    "monitor-timeout-ac",
                                    30,
                                    "tắt màn hình sau 30 phút".into(),
                                ))
                                .child(make_power_btn(
                                    "wc-pwr-mon-0",
                                    "Không tắt",
                                    "monitor-timeout-ac",
                                    0,
                                    "không tự tắt màn hình".into(),
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(theme.muted)
                                        .child("Ngủ / Sleep (AC):"),
                                )
                                .child(make_power_btn(
                                    "wc-pwr-slp-30",
                                    "30p",
                                    "standby-timeout-ac",
                                    30,
                                    "ngủ sau 30 phút".into(),
                                ))
                                .child(make_power_btn(
                                    "wc-pwr-slp-60",
                                    "60p",
                                    "standby-timeout-ac",
                                    60,
                                    "ngủ sau 60 phút".into(),
                                ))
                                .child(make_power_btn(
                                    "wc-pwr-slp-0",
                                    "Không ngủ",
                                    "standby-timeout-ac",
                                    0,
                                    "không tự ngủ (PC/Desktop)".into(),
                                )),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(pagefile_summary),
                ),
        );
        for spec in crate::modules::windows_care::TWEAK_CATALOG {
            let busy = self.wc_tweak_busy == Some(spec.id);
            let id = spec.id;
            let title = spec.title;
            let apply_cmd = spec.apply_cmd;
            let revert_cmd = spec.revert_cmd;
            let admin = spec.requires_admin;
            col = col.child(
                widgets::card(&theme)
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            this.open_wc_context_menu_at(id, Some(ev.position), cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .min_w(px(0.))
                                    .child(
                                        widgets::checkbox(
                                            format!("wc-tw-chk-{id}"),
                                            self.wc_selected_tweaks.contains(id),
                                            false,
                                            title,
                                            &theme,
                                        )
                                        .on_click(cx.listener(
                                            move |this, checked: &bool, _window, cx| {
                                                if *checked {
                                                    this.wc_selected_tweaks.insert(id);
                                                } else {
                                                    this.wc_selected_tweaks.remove(id);
                                                }
                                                cx.notify();
                                            },
                                        )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .min_w(px(0.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .child(
                                                        div()
                                                            .text_size(px(13.))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.text)
                                                            .child(title),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(6.))
                                                            .py(px(1.))
                                                            .text_size(px(10.))
                                                            .bg(theme.bg_alt)
                                                            .text_color(theme.muted)
                                                            .child(spec.category),
                                                    )
                                                    .when_some(
                                                        self.wc_tweak_states.get(id).copied(),
                                                        |d, is_on| {
                                                            d.child(
                                                                div()
                                                                    .px(px(6.))
                                                                    .py(px(1.))
                                                                    .text_size(px(10.))
                                                                    .bg(theme.bg_alt)
                                                                    .text_color(if is_on {
                                                                        theme.success
                                                                    } else {
                                                                        theme.muted
                                                                    })
                                                                    .child(if is_on {
                                                                        "Đang bật"
                                                                    } else {
                                                                        "Chưa bật"
                                                                    }),
                                                            )
                                                        },
                                                    )
                                                    .when(admin, |d| {
                                                        d.child(
                                                            div()
                                                                .text_size(px(10.))
                                                                .text_color(theme.warning)
                                                                .child("Admin"),
                                                        )
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.))
                                                    .text_color(theme.muted)
                                                    .child(spec.description),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .when(busy, |d| {
                                        d.child(widgets::activity_pill("Đang chạy...", &theme))
                                    })
                                    .child({
                                        let tw_checked = self.wc_selected_tweaks.contains(id);
                                        let tw_items = if self.wc_open_menu == Some(id) {
                                            vec![
                                                crate::components::dropdown_menu::menu_item(
                                                    format!("wc-tw-ctx-app-{id}"),
                                                    "Áp dụng tweak",
                                                    theme.text,
                                                    &theme,
                                                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                                        this.wc_open_menu = None;
                                                        this.wc_menu_pos = None;
                                                        if this.wc_tweak_busy.is_some() {
                                                            return;
                                                        }
                                                        this.open_confirm_dialog(
                                                            DialogKind::RunWindowsTweak {
                                                                id,
                                                                revert: false,
                                                            },
                                                            "dialog.wc_tweak.title",
                                                            format!("Áp dụng: {title}\n\nLệnh: {apply_cmd}"),
                                                            "dialog.wc_tweak.confirm",
                                                            admin,
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                                crate::components::dropdown_menu::menu_item(
                                                    format!("wc-tw-ctx-rev-{id}"),
                                                    "Hoàn tác về mặc định",
                                                    theme.text,
                                                    &theme,
                                                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                                        this.wc_open_menu = None;
                                                        this.wc_menu_pos = None;
                                                        if this.wc_tweak_busy.is_some() {
                                                            return;
                                                        }
                                                        this.open_confirm_dialog(
                                                            DialogKind::RunWindowsTweak {
                                                                id,
                                                                revert: true,
                                                            },
                                                            "dialog.wc_tweak.title",
                                                            format!("Hoàn tác: {title}\n\nLệnh: {revert_cmd}"),
                                                            "dialog.wc_tweak.confirm",
                                                            false,
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                                crate::components::dropdown_menu::menu_item(
                                                    format!("wc-tw-ctx-sel-{id}"),
                                                    if tw_checked { "Bỏ chọn" } else { "Chọn mục này" },
                                                    theme.muted,
                                                    &theme,
                                                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                                                        this.wc_open_menu = None;
                                                        this.wc_menu_pos = None;
                                                        if this.wc_selected_tweaks.contains(id) {
                                                            this.wc_selected_tweaks.remove(id);
                                                        } else {
                                                            this.wc_selected_tweaks.insert(id);
                                                        }
                                                        cx.notify();
                                                    }),
                                                ),
                                                crate::components::dropdown_menu::menu_item(
                                                    format!("wc-tw-ctx-copy-app-{id}"),
                                                    "Sao chép lệnh Áp dụng",
                                                    theme.muted,
                                                    &theme,
                                                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                                                        this.wc_open_menu = None;
                                                        this.wc_menu_pos = None;
                                                        cx.write_to_clipboard(ClipboardItem::new_string(apply_cmd.to_string()));
                                                        this.showcase_toast(ToastKind::Info, "Đã sao chép lệnh áp dụng.", cx);
                                                        cx.notify();
                                                    }),
                                                ),
                                                crate::components::dropdown_menu::menu_item(
                                                    format!("wc-tw-ctx-copy-rev-{id}"),
                                                    "Sao chép lệnh Hoàn tác",
                                                    theme.muted,
                                                    &theme,
                                                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                                                        this.wc_open_menu = None;
                                                        this.wc_menu_pos = None;
                                                        cx.write_to_clipboard(ClipboardItem::new_string(revert_cmd.to_string()));
                                                        this.showcase_toast(ToastKind::Info, "Đã sao chép lệnh hoàn tác.", cx);
                                                        cx.notify();
                                                    }),
                                                ),
                                            ]
                                        } else {
                                            Vec::new()
                                        };
                                        self.wc_more_menu_wrap(id, tw_items, &theme, cx)
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.accent)
                            .child(widgets::truncate(apply_cmd, 110)),
                    ),
            );
        }
        div()
            .relative()
            .w_full()
            .child(col)
            .when(
                matches!(self.wc_tweak_busy, Some("PRESET") | Some("BATCH")),
                |d| {
                    d.child(widgets::scoped_loading_overlay(
                        "Đang áp dụng các mục tối ưu... Bạn vẫn có thể chuyển sang module khác.",
                        &theme,
                    ))
                },
            )
            .into_any_element()
    }

    fn wc_safety_tab(
        &mut self,
        quick_launch: AnyElement,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let rp_busy = self.wc_restore_point_busy;
        let restore_card = widgets::card(&theme)
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child("System Restore Point"),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child("Nên tạo điểm khôi phục trước khi chỉnh Services / Registry / Windows Update."),
                    ),
            )
            .child(
                widgets::loading_button(
                    "wc-create-rp",
                    "Tạo Restore Point",
                    "Đang tạo...",
                    rp_busy,
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    if this.wc_restore_point_busy {
                        return;
                    }
                    this.open_confirm_dialog(
                        DialogKind::CreateRestorePoint,
                        "dialog.wc_restore_point.title",
                        crate::i18n::t(this.settings.language, "dialog.wc_restore_point.body")
                            .to_string(),
                        "dialog.wc_restore_point.confirm",
                        false,
                        cx,
                    );
                })),
            );

        let wg_count = self.wc_selected_winget.len();
        let wg_busy = self.wc_winget_busy;
        let mut winget_card = widgets::card(&theme)
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child("Cài đặt nhanh phần mềm (winget)"),
                    )
                    .child(
                        widgets::loading_button(
                            "wc-winget-install",
                            format!("Cài đã chọn ({wg_count})"),
                            "Đang cài...",
                            wg_busy,
                            &theme,
                        )
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            if this.wc_winget_busy {
                                return;
                            }
                            if this.wc_selected_winget.is_empty() {
                                this.showcase_toast(
                                    ToastKind::Info,
                                    "Hãy tích chọn ít nhất 1 phần mềm.",
                                    cx,
                                );
                                return;
                            }
                            let names = this
                                .wc_selected_winget
                                .iter()
                                .copied()
                                .collect::<Vec<_>>()
                                .join(", ");
                            this.open_confirm_dialog(
                                DialogKind::InstallSelectedWinget,
                                "dialog.wc_winget.title",
                                format!("Cài qua winget:\n{names}"),
                                "dialog.wc_winget.confirm",
                                false,
                                cx,
                            );
                        })),
                    ),
            );

        let mut grid = div().flex().flex_wrap().gap(px(8.));
        for app in crate::modules::windows_care::WINGET_CATALOG {
            let id = app.id;
            let checked = self.wc_selected_winget.contains(id);
            let wg_items = if self.wc_open_menu == Some(id) {
                vec![
                    crate::components::dropdown_menu::menu_item(
                        format!("wc-wg-ctx-sel-{id}"),
                        if checked { "Bỏ chọn" } else { "Chọn cài đặt" },
                        theme.text,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            if this.wc_selected_winget.contains(id) {
                                this.wc_selected_winget.remove(id);
                            } else {
                                this.wc_selected_winget.insert(id);
                            }
                            cx.notify();
                        }),
                    ),
                    crate::components::dropdown_menu::menu_item(
                        format!("wc-wg-ctx-copy-{id}"),
                        "Sao chép Winget ID",
                        theme.muted,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(id.to_string()));
                            this.showcase_toast(ToastKind::Info, format!("Đã sao chép: {id}"), cx);
                            cx.notify();
                        }),
                    ),
                ]
            } else {
                Vec::new()
            };
            let wg_more = self.wc_more_menu_wrap(id, wg_items, &theme, cx);
            grid = grid.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(10.))
                    .py(px(6.))
                    .border_1()
                    .border_color(if checked { theme.accent } else { theme.border })
                    .bg(theme.bg_alt)
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            this.open_wc_context_menu_at(id, Some(ev.position), cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        widgets::checkbox(
                            format!("wc-wg-{id}"),
                            checked,
                            false,
                            app.name,
                            &theme,
                        )
                        .label(format!("{} ({})", app.name, app.category))
                        .on_click(cx.listener(move |this, is_on: &bool, _window, cx| {
                            if *is_on {
                                this.wc_selected_winget.insert(id);
                            } else {
                                this.wc_selected_winget.remove(id);
                            }
                            cx.notify();
                        })),
                    )
                    .child(wg_more),
            );
        }
        winget_card = winget_card.child(grid);

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(restore_card)
            .child(winget_card)
            .child(quick_launch)
            .into_any_element()
    }

    fn ensure_td_worker(&mut self) -> &crate::modules::telegram_drive::TdWorkerHandle {
        self.td_worker
            .get_or_insert_with(crate::modules::telegram_drive::TdWorkerHandle::spawn_lazy)
    }

    fn telegram_drive_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(crate::modules::ModuleId::TelegramDrive);
        let auth_state = self.td_snapshot.auth_state.clone();
        let has_session = crate::modules::telegram_drive::TelegramDriveConfig::has_saved_session(
            self.paths.as_ref().map(|p| p.data.as_path()),
        );
        let busy = self.td_busy;

        let (status_label, status_color) = match &auth_state {
            crate::modules::telegram_drive::TdAuthState::Disconnected => {
                if self.td_worker.is_none() {
                    ("Chưa khởi tạo (lazy-load)".to_string(), theme.muted)
                } else {
                    ("Chưa đăng nhập".to_string(), theme.warning)
                }
            }
            crate::modules::telegram_drive::TdAuthState::AwaitingCode { phone } => {
                (format!("Chờ mã OTP ({phone})"), theme.accent)
            }
            crate::modules::telegram_drive::TdAuthState::AwaitingPassword { .. } => {
                ("Chờ mật khẩu 2FA".to_string(), theme.accent)
            }
            crate::modules::telegram_drive::TdAuthState::SignedIn { user_display } => {
                (format!("Đã đăng nhập: {user_display}"), theme.success)
            }
        };

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .when(
                matches!(
                    auth_state,
                    crate::modules::telegram_drive::TdAuthState::SignedIn { .. }
                ),
                |d| {
                    d.child(
                        widgets::loading_button(
                            "td-upload-file",
                            "Upload file",
                            "Đang xử lý...",
                            busy,
                            &theme,
                        )
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            if this.td_busy {
                                return;
                            }
                            let fid = this.td_snapshot.selected_folder_id;
                            let rx = cx.prompt_for_paths(PathPromptOptions {
                                files: true,
                                directories: false,
                                multiple: true,
                                prompt: Some("Chọn tệp upload lên Telegram Drive".into()),
                            });
                            cx.spawn(async move |this, cx| {
                                let Ok(Ok(Some(paths))) = rx.await else {
                                    return;
                                };
                                if paths.is_empty() {
                                    return;
                                }
                                let _ = this.update(cx, |view, cx| {
                                    if let Some(w) = &view.td_worker {
                                        view.td_busy = true;
                                        let _ = w.send(
                                            crate::modules::telegram_drive::TdCmd::UploadFiles {
                                                folder_id: fid,
                                                paths,
                                            },
                                        );
                                        cx.notify();
                                    }
                                });
                            })
                            .detach();
                        })),
                    )
                    .child(
                        widgets::icon_button(
                            "td-refresh-folders",
                            Icon::RefreshCw,
                            "Tải lại Folders & Files",
                            &theme,
                        )
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            if let Some(w) = &this.td_worker {
                                this.td_busy = true;
                                let _ = w.send(crate::modules::telegram_drive::TdCmd::LoadFolders);
                                cx.notify();
                            }
                        })),
                    )
                    .child(
                        widgets::secondary_button("td-signout", "Đăng xuất", &theme).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                if let Some(paths) = &this.paths {
                                    let sp = crate::modules::telegram_drive::TelegramDriveConfig::session_path(&paths.data);
                                    let w = this.ensure_td_worker();
                                    let _ = w.send(crate::modules::telegram_drive::TdCmd::SignOut {
                                        session_path: sp,
                                        clear_keyring: false,
                                    });
                                }
                                cx.notify();
                            }),
                        ),
                    )
                },
            )
            .into_any_element();

        let strip = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(12.))
            .py(px(8.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.r(8.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(status_color)
                            .child(status_label),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(format!(
                                "Session: {}",
                                if has_session { "Đã lưu" } else { "Chưa có" }
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.accent)
                            .child(format!(
                                "{} folders · {} files",
                                self.td_snapshot.folders.len(),
                                self.td_snapshot.files.len()
                            )),
                    )
                    .when_some(self.td_transfer_status.clone(), |d, st| {
                        d.child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.accent)
                                .child(st),
                        )
                    }),
            );

        let mut content = div().flex().flex_col().gap(px(10.));
        if let Some(msg) = &self.td_snapshot.last_error {
            content = content.child(
                widgets::card(&theme).p(px(10.)).child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.warning)
                        .child(msg.clone()),
                ),
            );
        }

        match auth_state {
            crate::modules::telegram_drive::TdAuthState::Disconnected => {
                let mut auth_card = widgets::card(&theme)
                    .flex_col()
                    .gap(px(8.))
                    .p(px(14.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child("Kết nối MTProto trực tiếp (thuần Rust, không WebView, không quảng cáo). Module chỉ khởi chạy worker nền khi bạn bấm kết nối."),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(div().w(px(160.)).child(self.td_api_id_input.clone()))
                            .child(div().flex_1().min_w(px(220.)).child(self.td_api_hash_input.clone())),
                    )
                    .child(self.td_phone_input.clone());

                let mut btns = div().flex().flex_wrap().items_center().gap(px(8.));
                if has_session {
                    btns = btns.child(
                        widgets::button_with_icon(
                            "td-connect-session",
                            if busy { Icon::RefreshCw } else { Icon::ShieldCheck },
                            if busy { "Đang kết nối..." } else { "Kết nối session cũ" },
                            &theme,
                        )
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            if this.td_busy {
                                return;
                            }
                            let Ok(api_id) = this.td_api_id_input.read(cx).content().trim().parse::<i32>() else {
                                this.showcase_toast(ToastKind::Danger, "API ID phải là số nguyên.", cx);
                                return;
                            };
                            let typed_hash = this.td_api_hash_input.read(cx).content().trim().to_string();
                            let api_hash = if !typed_hash.is_empty() {
                                let _ = crate::modules::telegram_drive::save_api_hash_keyring(&typed_hash);
                                typed_hash
                            } else if let Some(saved) = crate::modules::telegram_drive::load_api_hash_keyring() {
                                saved
                            } else {
                                this.showcase_toast(ToastKind::Danger, "Nhập API Hash lần đầu để lưu vào Credential Manager.", cx);
                                return;
                            };
                            let Some(paths) = this.paths.clone() else { return; };
                            let sp = crate::modules::telegram_drive::TelegramDriveConfig::session_path(&paths.data);
                            this.td_busy = true;
                            let w = this.ensure_td_worker();
                            let _ = w.send(crate::modules::telegram_drive::TdCmd::ConnectExisting {
                                api_id,
                                api_hash,
                                session_path: sp,
                            });
                            cx.notify();
                        })),
                    );
                }
                btns = btns.child(
                    widgets::secondary_button(
                        "td-request-code",
                        if busy { "Đang gửi..." } else { "Gửi mã OTP" },
                        &theme,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        if this.td_busy {
                            return;
                        }
                        let api_id_str = this.td_api_id_input.read(cx).content().trim().to_string();
                        let Ok(api_id) = api_id_str.parse::<i32>() else {
                            this.showcase_toast(ToastKind::Danger, "API ID phải là số nguyên (từ my.telegram.org).", cx);
                            return;
                        };
                        let typed_hash = this.td_api_hash_input.read(cx).content().trim().to_string();
                        let api_hash = if !typed_hash.is_empty() {
                            if let Err(err) = crate::modules::telegram_drive::save_api_hash_keyring(&typed_hash) {
                                this.showcase_toast(ToastKind::Danger, err, cx);
                                return;
                            }
                            typed_hash
                        } else if let Some(saved) = crate::modules::telegram_drive::load_api_hash_keyring() {
                            saved
                        } else {
                            this.showcase_toast(ToastKind::Danger, "Nhập API Hash.", cx);
                            return;
                        };
                        let phone = this.td_phone_input.read(cx).content().trim().to_string();
                        if phone.is_empty() {
                            this.showcase_toast(ToastKind::Danger, "Nhập số điện thoại (+84...).", cx);
                            return;
                        }
                        this.td_config.api_id = api_id_str;
                        this.td_config.phone = phone.clone();
                        if let Some(paths) = &this.paths {
                            let _ = this.td_config.save(&paths.data);
                            let sp = crate::modules::telegram_drive::TelegramDriveConfig::session_path(&paths.data);
                            this.td_busy = true;
                            let w = this.ensure_td_worker();
                            let _ = w.send(crate::modules::telegram_drive::TdCmd::RequestCode {
                                api_id,
                                api_hash,
                                phone,
                                session_path: sp,
                            });
                        }
                        cx.notify();
                    })),
                );
                auth_card = auth_card.child(btns);
                content = content.child(auth_card);
            }
            crate::modules::telegram_drive::TdAuthState::AwaitingCode { .. } => {
                content = content.child(
                    widgets::card(&theme)
                        .flex_col()
                        .gap(px(8.))
                        .p(px(14.))
                        .child(self.td_code_input.clone())
                        .child(
                            widgets::button_with_icon("td-submit-code", Icon::Check, "Xác nhận mã OTP", &theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    let code = this.td_code_input.read(cx).content().trim().to_string();
                                    if code.is_empty() {
                                        return;
                                    }
                                    if let Some(w) = &this.td_worker {
                                        this.td_busy = true;
                                        let _ = w.send(crate::modules::telegram_drive::TdCmd::SubmitCode { code });
                                        cx.notify();
                                    }
                                })),
                        ),
                );
            }
            crate::modules::telegram_drive::TdAuthState::AwaitingPassword { hint } => {
                content = content.child(
                    widgets::card(&theme)
                        .flex_col()
                        .gap(px(8.))
                        .p(px(14.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.muted)
                                .child(if hint.is_empty() {
                                    "Tài khoản bật 2FA. Nhập mật khẩu đám mây Telegram:".to_string()
                                } else {
                                    format!("Gợi ý 2FA: {hint}")
                                }),
                        )
                        .child(self.td_password_input.clone())
                        .child(
                            widgets::button_with_icon("td-submit-pw", Icon::Lock, "Đăng nhập 2FA", &theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    let password = this.td_password_input.read(cx).content().to_string();
                                    if let Some(w) = &this.td_worker {
                                        this.td_busy = true;
                                        let _ = w.send(crate::modules::telegram_drive::TdCmd::SubmitPassword { password });
                                        cx.notify();
                                    }
                                })),
                        ),
                );
            }
            crate::modules::telegram_drive::TdAuthState::SignedIn { .. } => {
                let mut frow = div().flex().flex_wrap().gap(px(6.));
                for f in &self.td_snapshot.folders {
                    let fid = f.id;
                    let active = self.td_snapshot.selected_folder_id == Some(fid)
                        || (self.td_snapshot.selected_folder_id.is_none() && f.is_saved_messages);
                    frow = frow.child(
                        div()
                            .id(format!("td-folder-{fid}"))
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .text_size(px(11.))
                            .bg(if active { theme.accent } else { theme.bg_alt })
                            .text_color(if active { theme.on_accent } else { theme.text })
                            .border_1()
                            .border_color(if active { theme.accent } else { theme.border })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                if let Some(w) = &this.td_worker {
                                    this.td_busy = true;
                                    this.td_snapshot.selected_folder_id = Some(fid);
                                    let _ = w.send(crate::modules::telegram_drive::TdCmd::LoadFiles {
                                        folder_id: Some(fid),
                                        limit: 50,
                                    });
                                    cx.notify();
                                }
                            }))
                            .child(f.name.clone()),
                    );
                }
                content = content.child(frow);
                content = content.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .child(div().flex_1().min_w(px(200.)).child(self.td_search_input.clone()))
                        .child(
                            div()
                                .w(px(220.))
                                .child(self.td_new_folder_input.clone()),
                        )
                        .child(
                            widgets::secondary_button("td-create-folder", "Tạo folder", &theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    let title = this
                                        .td_new_folder_input
                                        .read(cx)
                                        .content()
                                        .trim()
                                        .to_string();
                                    if title.is_empty() {
                                        this.showcase_toast(
                                            ToastKind::Warning,
                                            "Nhập tên folder mới.",
                                            cx,
                                        );
                                        return;
                                    }
                                    if let Some(w) = &this.td_worker {
                                        this.td_busy = true;
                                        let _ = w.send(
                                            crate::modules::telegram_drive::TdCmd::CreateFolder {
                                                title,
                                            },
                                        );
                                        this.td_new_folder_input
                                            .update(cx, |i, cx| i.clear(window, cx));
                                        cx.notify();
                                    }
                                })),
                        ),
                );

                let filter_q = self.td_search_input.read(cx).content().trim().to_lowercase();
                let visible_files: Vec<_> = self
                    .td_snapshot
                    .files
                    .iter()
                    .filter(|f| filter_q.is_empty() || f.name.to_lowercase().contains(&filter_q))
                    .cloned()
                    .collect();

                if visible_files.is_empty() {
                    content = content.child(
                        widgets::card(&theme).p(px(14.)).child(
                            div()
                                .text_size(px(12.))
                                .text_color(theme.muted)
                                .child("Chưa có tệp media/tài liệu phù hợp trong thư mục này."),
                        ),
                    );
                } else {
                    for f in visible_files {
                        let msg_id = f.id;
                        let fname = f.name.clone();
                        let fname_copy = f.name.clone();
                        let fname_dl = f.name.clone();
                        let fname_del = f.name.clone();
                        let is_open = self.td_open_menu == Some(msg_id);

                        let more_btn = widgets::icon_button(
                            format!("td-more-{msg_id}"),
                            Icon::Ellipsis,
                            "Thao tác",
                            &theme,
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            if this.td_open_menu == Some(msg_id) && this.td_menu_pos.is_none() {
                                this.td_open_menu = None;
                            } else {
                                this.td_open_menu = Some(msg_id);
                            }
                            this.td_menu_pos = None;
                            this.app_mgr_open_menu = None;
                            this.dm_open_menu = None;
                            this.wc_open_menu = None;
                            this.lic_open_menu = None;
                            cx.notify();
                        }));

                        let mut more_wrap = div().relative().child(more_btn);
                        if is_open {
                            let panel = div()
                                .w(px(200.))
                                .p(px(4.))
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.border_strong)
                                .rounded(theme.r(8.))
                                .when(theme.shadows_enabled, |s| s.shadow_lg())
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(crate::components::dropdown_menu::menu_item(
                                    format!("td-dl-{msg_id}"),
                                    "Tải về máy...",
                                    theme.accent,
                                    &theme,
                                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        this.td_open_menu = None;
                                        this.td_menu_pos = None;
                                        let fid = this.td_snapshot.selected_folder_id;
                                        let suggested = fname_dl.clone();
                                        let dir = std::env::var_os("USERPROFILE")
                                            .map(|h| std::path::PathBuf::from(h).join("Downloads"))
                                            .unwrap_or_else(std::env::temp_dir);
                                        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
                                        cx.spawn(async move |this, cx| {
                                            let Ok(Ok(Some(dest))) = rx.await else {
                                                return;
                                            };
                                            let _ = this.update(cx, |view, cx| {
                                                if let Some(w) = &view.td_worker {
                                                    view.td_busy = true;
                                                    let _ = w.send(
                                                        crate::modules::telegram_drive::TdCmd::DownloadFile {
                                                            folder_id: fid,
                                                            message_id: msg_id,
                                                            dest_path: dest,
                                                        },
                                                    );
                                                    cx.notify();
                                                }
                                            });
                                        })
                                        .detach();
                                    }),
                                ))
                                .child(crate::components::dropdown_menu::menu_item(
                                    format!("td-cp-{msg_id}"),
                                    "Sao chép tên tệp",
                                    theme.text,
                                    &theme,
                                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        this.td_open_menu = None;
                                        this.td_menu_pos = None;
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            fname_copy.clone(),
                                        ));
                                        this.showcase_toast(
                                            ToastKind::Info,
                                            "Đã sao chép tên tệp.",
                                            cx,
                                        );
                                        cx.notify();
                                    }),
                                ))
                                .child(crate::components::dropdown_menu::menu_item(
                                    format!("td-rm-{msg_id}"),
                                    "Xóa trên Telegram",
                                    theme.danger,
                                    &theme,
                                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        this.td_open_menu = None;
                                        this.td_menu_pos = None;
                                        this.open_confirm_dialog(
                                            DialogKind::DeleteTelegramFile { message_id: msg_id },
                                            "dialog.td_delete_file.title",
                                            format!(
                                                "Xóa tệp '{fname_del}' (Message ID {msg_id}) trên Telegram? Không thể hoàn tác."
                                            ),
                                            "dialog.td_delete_file.confirm",
                                            true,
                                            cx,
                                        );
                                    }),
                                ));
                            more_wrap = more_wrap.child(
                                deferred(
                                    crate::components::dropdown_menu::anchored_at(self.td_menu_pos)
                                        .child(panel),
                                )
                                .with_priority(800),
                            );
                        }

                        content = content.child(
                            widgets::card(&theme)
                                .id(format!("td-row-{msg_id}"))
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .p(px(10.))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                                        this.td_open_menu = Some(msg_id);
                                        this.td_menu_pos = Some(event.position);
                                        this.app_mgr_open_menu = None;
                                        this.app_mgr_menu_pos = None;
                                        this.dm_open_menu = None;
                                        this.dm_menu_pos = None;
                                        this.wc_open_menu = None;
                                        this.wc_menu_pos = None;
                                        this.lic_open_menu = None;
                                        this.lic_menu_pos = None;
                                        cx.stop_propagation();
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .min_w(px(0.))
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.text)
                                                .child(widgets::truncate(&fname, 78)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.))
                                                .text_color(theme.muted)
                                                .child(format!("Message ID: {msg_id}")),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(theme.accent)
                                                .child(crate::modules::windows_care::format_bytes(
                                                    f.size_bytes,
                                                    false,
                                                )),
                                        )
                                        .child(more_wrap),
                                ),
                        );
                    }
                }
            }
        }

        let td_max_h = (self.viewport_height - 235.0).max(240.0);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(header_actions),
            ))
            .child(strip)
            .child(
                div()
                    .id("td-scroll-body")
                    .w_full()
                    .max_h(px(td_max_h))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .pr(px(4.))
                    .child(content),
            )
    }

    fn license_center_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(crate::modules::ModuleId::LicenseCenter);
        let snap = &self.license_center;

        let refresh_label = if self.license_refresh_busy {
            crate::i18n::t(lang, "win_care.refreshing")
        } else {
            crate::i18n::t(lang, "common.refresh")
        };
        let refresh_btn = widgets::loading_icon_button(
            "license-refresh",
            Icon::RefreshCw,
            refresh_label,
            self.license_refresh_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.license_refresh_busy {
                return;
            }
            this.license_refresh_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let snap = cx
                    .background_executor()
                    .spawn(async move {
                        crate::modules::license_center::LicenseSnapshot::load_native()
                    })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.license_center = snap;
                    view.license_refresh_busy = false;
                    cx.notify();
                });
            })
            .detach();
        }));

        let lic_config_btn = widgets::icon_button(
            "license-config",
            Icon::Settings,
            crate::i18n::t(lang, "module.settings_btn"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.slideover = Some(SlideoverKind::LicenseCenterConfig);
            cx.notify();
        }));

        let lic_header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(lic_config_btn)
            .child(refresh_btn)
            .into_any_element();

        let _stat_tile = |label: &'static str, value: SharedString, accent: bool| {
            widgets::card(&theme)
                .flex()
                .flex_col()
                .gap(px(6.))
                .p(px(14.))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(crate::i18n::t(lang, label)),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if accent { theme.accent } else { theme.text })
                        .child(value),
                )
                .into_any_element()
        };

        let lic_sync_text = self
            .license_config
            .last_sync_at
            .as_deref()
            .unwrap_or("Chưa sync");
        let lic_strip = div()
            .id("lic-status-strip")
            .cursor_pointer()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(12.))
            .py(px(8.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.r(8.))
            .hover(|s| s.bg(theme.bg_alt))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.slideover = Some(SlideoverKind::LicenseCenterConfig);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.accent)
                            .child(snap.windows_product.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(format!("{} (Build {})", snap.windows_version, snap.windows_build)),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(format!("Sync: {lic_sync_text}")),
                    ),
            )
            .child(icon(Icon::ChevronRight, 14.0, theme.muted));

        let mut guidance_list = div().flex().flex_col().gap(px(6.)).child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(crate::i18n::t(lang, "license.guidance")),
        );
        for item in snap.guidance {
            guidance_list = guidance_list.child(
                widgets::card(&theme).p(px(12.)).child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(*item),
                ),
            );
        }

        let mut office_section = div().flex().flex_col().gap(px(6.)).child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(crate::i18n::t(lang, "license.office_heading")),
        );
        if snap.office_products.is_empty() {
            office_section = office_section.child(
                widgets::card(&theme).p(px(12.)).child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(crate::i18n::t(lang, "license.office_none")),
                ),
            );
        } else {
            for (idx, product) in snap.office_products.iter().enumerate() {
                let prod_copy = product.clone();
                let is_lic_open = self.lic_open_menu == Some(idx);
                let mut wrap = div().relative().child(
                    widgets::card(&theme)
                        .id(format!("lic-office-card-{idx}"))
                        .p(px(12.))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                                this.lic_open_menu = Some(idx);
                                this.lic_menu_pos = Some(event.position);
                                this.app_mgr_open_menu = None;
                                this.dm_open_menu = None;
                                this.wc_open_menu = None;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(product.clone()),
                        ),
                );
                if is_lic_open {
                    let panel = div()
                        .w(px(210.))
                        .p(px(4.))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.border_strong)
                        .rounded(theme.r(8.))
                        .when(theme.shadows_enabled, |s| s.shadow_lg())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(crate::components::dropdown_menu::menu_item(
                            format!("lic-copy-{idx}"),
                            "Sao chép tên sản phẩm",
                            theme.text,
                            &theme,
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.lic_open_menu = None;
                                this.lic_menu_pos = None;
                                cx.write_to_clipboard(ClipboardItem::new_string(prod_copy.clone()));
                                this.showcase_toast(
                                    ToastKind::Info,
                                    "Đã sao chép tên sản phẩm Office.",
                                    cx,
                                );
                                cx.notify();
                            }),
                        ))
                        .child(crate::components::dropdown_menu::menu_item(
                            format!("lic-cfg-{idx}"),
                            "Mở cấu hình Sync",
                            theme.text,
                            &theme,
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.lic_open_menu = None;
                                this.lic_menu_pos = None;
                                this.slideover = Some(SlideoverKind::LicenseCenterConfig);
                                cx.notify();
                            }),
                        ))
                        .child(crate::components::dropdown_menu::menu_item(
                            format!("lic-rescan-{idx}"),
                            "Quét lại thông tin",
                            theme.muted,
                            &theme,
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.lic_open_menu = None;
                                this.lic_menu_pos = None;
                                if this.license_refresh_busy {
                                    return;
                                }
                                this.license_refresh_busy = true;
                                cx.notify();
                                cx.spawn(async move |this, cx| {
                                    let snap = cx
                                        .background_executor()
                                        .spawn(async move {
                                            crate::modules::license_center::LicenseSnapshot::load_native()
                                        })
                                        .await;
                                    let _ = this.update(cx, |view, cx| {
                                        view.license_center = snap;
                                        view.license_refresh_busy = false;
                                        cx.notify();
                                    });
                                })
                                .detach();
                            }),
                        ));
                    wrap = wrap.child(
                        deferred(
                            crate::components::dropdown_menu::anchored_at(self.lic_menu_pos)
                                .child(panel),
                        )
                        .with_priority(800),
                    );
                }
                office_section = office_section.child(wrap);
            }
        }

        let lic_admin_label = crate::i18n::t(lang, "quick_launch.as_admin");
        let lic_admin_toggle = widgets::checkbox(
            "lic-quick-launch-admin",
            self.quick_launch_as_admin,
            false,
            lic_admin_label,
            &theme,
        )
        .label(lic_admin_label)
        .on_click(cx.listener(|this, checked: &bool, _window, cx| {
            this.quick_launch_as_admin = *checked;
            this.settings.quick_launch_as_admin = *checked;
            if let Some(p) = &this.paths {
                let _ = this.settings.save(&p.settings_file());
            }
            cx.notify();
        }));

        let quick_launch = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "quick_launch.heading")),
                    )
                    .child(lic_admin_toggle),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "quick_launch.note")),
            )
            .child(self.quick_launch_card(
                "license-check-ps",
                "Check-License.ps1 (Windows & Office IT Inventory)",
                crate::modules::license_center::QUICK_LAUNCH_LICENSE_CMD,
                &theme,
                cx,
            ));

        let lic_list_max_h = (self.viewport_height - 235.0).max(240.0);
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(lic_header_actions),
            ))
            .child(lic_strip)
            .child(
                div()
                    .id("lic-scroll-body")
                    .w_full()
                    .max_h(px(lic_list_max_h))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .pr(px(4.))
                    .child(quick_launch)
                    .child(office_section)
                    .child(guidance_list),
            )
    }

    fn quick_launch_card(
        &self,
        id_prefix: &'static str,
        label: &'static str,
        command: &'static str,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let copy_btn = widgets::icon_button(
            format!("{id_prefix}-copy"),
            Icon::Copy,
            crate::i18n::t(lang, "quick_launch.copy"),
            &theme,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(command.to_string()));
            this.showcase_toast(
                ToastKind::Success,
                crate::i18n::t(lang, "quick_launch.copied"),
                cx,
            );
        }));

        let run_btn = widgets::icon_button(
            format!("{id_prefix}-run"),
            Icon::Rocket,
            crate::i18n::t(lang, "quick_launch.run"),
            &theme,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            let as_admin = this.quick_launch_as_admin;
            let body = if as_admin {
                format!(
                    "{}{command}",
                    crate::i18n::t(this.settings.language, "dialog.run_powershell.admin_note")
                )
            } else {
                command.to_string()
            };
            this.open_confirm_dialog(
                DialogKind::RunPowerShell { command, as_admin },
                "dialog.run_powershell.title",
                body,
                "dialog.run_powershell.confirm",
                false,
                cx,
            );
        }));

        widgets::card(&theme)
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(label),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(copy_btn)
                            .child(run_btn),
                    ),
            )
            .child(
                div()
                    .bg(theme.bg_alt)
                    .p(px(8.))
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(command),
            )
    }

    #[allow(dead_code)]
    fn module_status_screen(
        &self,
        module_id: crate::modules::ModuleId,
        theme: &Theme,
    ) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(module_id);
        let status_label = match meta.health {
            crate::modules::ModuleHealth::Ready => {
                crate::i18n::t(lang, "module.status.ready").to_string()
            }
            crate::modules::ModuleHealth::Planned { phase } => {
                crate::i18n::t(lang, "module.status.planned").replace("{}", &phase.to_string())
            }
        };

        let meta_tile = |label: &'static str, value: SharedString, accent: bool| {
            widgets::card(&theme)
                .flex()
                .flex_col()
                .gap(px(6.))
                .p(px(14.))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(crate::i18n::t(lang, label)),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if accent { theme.accent } else { theme.text })
                        .child(value),
                )
                .into_any_element()
        };

        let tiles = vec![
            meta_tile("module.meta.key", meta.key.into(), false),
            meta_tile("module.meta.origin", meta.origin.into(), false),
            meta_tile("module.meta.status", status_label.into(), true),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                None,
            ))
            .child(crate::components::bento_grid::render(3, tiles))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "module.not_migrated_hint")),
            )
    }

    fn overview_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let latest = self.resources.latest();
        let cpu = latest.map(|s| s.cpu_percent).unwrap_or(0.0);
        let mem_mb = latest.map(|s| s.memory_mb).unwrap_or(0.0);
        let total_mem_mb = latest.map(|s| s.total_memory_mb).unwrap_or(0.0);
        let mem_pct = latest.map(|s| s.memory_percent).unwrap_or(0.0);
        let mem_used_gb = mem_mb / 1024.0;
        let mem_total_gb = total_mem_mb / 1024.0;
        let storage_bytes: u64 = self.storage_usage.iter().map(|u| u.bytes).sum();
        let active_ports = self.app_manager.active_port_count();
        let (reclaim_bytes, reclaim_trunc) = self.windows_care.total_reclaimable_bytes();
        let reclaim_text =
            crate::modules::windows_care::format_bytes(reclaim_bytes, reclaim_trunc);
        let ytdlp_snap = self.ytdlp.snapshot();
        let ytdlp_active = ytdlp_snap
            .jobs
            .iter()
            .filter(|j| {
                matches!(
                    j.status,
                    crate::modules::ytdlp::JobStatus::Queued
                        | crate::modules::ytdlp::JobStatus::Running { .. }
                )
            })
            .count();

        let kpi_tile = |label: SharedString, value: SharedString, detail: SharedString, color: Hsla| {
            widgets::card(&theme)
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(14.))
                .child(div().text_size(px(11.)).text_color(theme.muted).child(label))
                .child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(color)
                        .child(value),
                )
                .child(div().text_size(px(11.)).text_color(theme.muted).child(detail))
                .into_any_element()
        };

        let ram_value: SharedString = if total_mem_mb > 0.0 {
            format!("{mem_used_gb:.1} / {mem_total_gb:.1} GB").into()
        } else {
            format!("{mem_mb:.0} MB").into()
        };
        let ram_detail: SharedString = if total_mem_mb > 0.0 {
            format!("{mem_pct:.0}% used").into()
        } else {
            crate::i18n::t(lang, "overview.memory_detail")
                .replacen("{:.0}", &format!("{:.0}", self.resources.peak_memory()), 1)
                .into()
        };

        let kpis = vec![
            kpi_tile(
                crate::i18n::t(lang, "overview.cpu_demo").into(),
                format!("{cpu:.0}%").into(),
                crate::i18n::t(lang, "overview.cpu_detail")
                    .replacen("{:.0}", &format!("{:.0}", self.resources.peak_cpu()), 1)
                    .replacen("{}", &self.resources.cores().to_string(), 1)
                    .into(),
                if cpu >= 80.0 {
                    theme.warning
                } else {
                    theme.accent
                },
            ),
            kpi_tile(
                crate::i18n::t(lang, "overview.memory_demo").into(),
                ram_value,
                ram_detail,
                if mem_pct >= 85.0 {
                    theme.warning
                } else {
                    theme.text
                },
            ),
            kpi_tile(
                crate::i18n::t(lang, "app_mgr.registered_count").into(),
                self.app_manager.apps.len().to_string().into(),
                format!("{active_ports}/{} ports active", self.app_manager.ports.len()).into(),
                theme.text,
            ),
            kpi_tile(
                crate::i18n::t(lang, "dash.reclaimable").into(),
                reclaim_text.clone().into(),
                format!("{} targets", self.windows_care.cleanup_preview.len()).into(),
                theme.success,
            ),
        ];

        let mod_card = |id: &'static str,
                            ic: Icon,
                            title: &'static str,
                            subtitle: SharedString,
                            accent: Hsla,
                            target: Screen| {
            widgets::card(&theme)
                .id(id)
                .cursor_pointer()
                .hover(|s| s.bg(theme.bg_alt))
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(14.))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.go_to(target, cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(icon(ic, 16.0, accent))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(crate::i18n::t(lang, title)),
                                ),
                        )
                        .child(icon(Icon::ChevronRight, 14.0, theme.muted)),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(subtitle),
                )
                .into_any_element()
        };

        let license_sub: SharedString = if self.license_center.windows_product.is_empty() {
            "—".into()
        } else {
            format!(
                "{} · Build {}",
                self.license_center.windows_product, self.license_center.windows_build
            )
            .into()
        };
        let yt_sub: SharedString = crate::i18n::t(lang, "dash.ytdlp_active")
            .replacen("{}", &ytdlp_active.to_string(), 1)
            .replacen("{}", &ytdlp_snap.history.len().to_string(), 1)
            .into();
        let storage_sub: SharedString = format!(
            "{} · {} {}",
            widgets::format_bytes(storage_bytes),
            self.resources.cores(),
            "cores"
        )
        .into();

        let running_dev = self
            .app_mgr_runs
            .iter()
            .filter(|r| {
                r.kind == crate::modules::app_manager::ProcessRunKind::Dev
                    && matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running)
            })
            .count();
        let running_prod = self
            .app_mgr_runs
            .iter()
            .filter(|r| {
                r.kind == crate::modules::app_manager::ProcessRunKind::Prod
                    && matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running)
            })
            .count();
        let running_ram: u64 = self
            .app_mgr_runs
            .iter()
            .filter(|r| matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running))
            .filter_map(|r| r.pid)
            .filter_map(crate::modules::app_manager::query_process_tree_memory_bytes)
            .sum();
        let app_mgr_sub: SharedString = if running_dev > 0 || running_prod > 0 {
            format!(
                "{} apps · Dev {running_dev} · Prod {running_prod} · {}",
                self.app_mgr_projects.len(),
                crate::modules::windows_care::format_bytes(running_ram, false)
            )
            .into()
        } else {
            format!(
                "{} projects · {active_ports} active ports",
                self.app_mgr_projects.len()
            )
            .into()
        };

        let module_cards = vec![
            mod_card(
                "dash-mod-app-mgr",
                Icon::Package,
                "nav.app_manager",
                app_mgr_sub,
                theme.accent,
                Screen::AppManager,
            ),
            mod_card(
                "dash-mod-data-mgr",
                Icon::HardDrive,
                "nav.data_manager",
                format!("{} profiles · SQLite ready", self.data_manager.profiles.len()).into(),
                theme.success,
                Screen::DataManager,
            ),
            mod_card(
                "dash-mod-win-care",
                Icon::Wrench,
                "nav.windows_care",
                format!(
                    "{} · {}",
                    self.windows_care.hostname, reclaim_text
                )
                .into(),
                theme.warning,
                Screen::WindowsCare,
            ),
            mod_card(
                "dash-mod-license",
                Icon::ShieldCheck,
                "nav.license_center",
                license_sub,
                theme.accent,
                Screen::LicenseCenter,
            ),
            mod_card(
                "dash-mod-youtube",
                Icon::Download,
                "nav.ytdlp",
                yt_sub,
                theme.danger,
                Screen::YtDlp,
            ),
            mod_card(
                "dash-mod-resources",
                Icon::Rocket,
                "nav.resources",
                storage_sub,
                theme.text,
                Screen::Resources,
            ),
        ];

        let samples: Vec<f32> = self
            .resources
            .samples()
            .iter()
            .map(|s| s.cpu_percent)
            .collect();
        let mut chart = widgets::card(&theme)
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "resources.history_title")),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(
                                crate::i18n::t(lang, "resources.cpu_detail")
                                    .replacen(
                                        "{:.0}",
                                        &format!("{:.0}", self.resources.average_cpu()),
                                        1,
                                    )
                                    .replacen(
                                        "{:.0}",
                                        &format!("{:.0}", self.resources.peak_cpu()),
                                        1,
                                    ),
                            ),
                    ),
            );
        if samples.is_empty() {
            chart = chart.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "dash.no_samples")),
            );
        } else {
            let mut bars = div().flex().items_end().gap(px(3.)).h(px(64.)).w_full();
            for val in samples {
                let h = (val.clamp(2.0, 100.0) / 100.0) * 60.0;
                bars = bars.child(
                    div()
                        .flex_1()
                        .h(px(h))
                        .bg(if val >= 80.0 {
                            theme.warning
                        } else {
                            theme.accent
                        }),
                );
            }
            chart = chart.child(bars);
        }

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, "dash.title"),
                Some(crate::i18n::t(lang, "dash.subtitle").into()),
                &theme,
                None,
            ))
            .child(crate::components::bento_grid::render(4, kpis))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(crate::i18n::t(lang, "dash.modules_heading")),
            )
            .child(crate::components::bento_grid::render(3, module_cards))
            .child(chart)
    }

    #[allow(dead_code)]
    fn task_panel(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut panel = widgets::card(&theme).child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(160.))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(heading(
                            crate::i18n::t(lang, "overview.task_panel_title"),
                            &theme,
                        ))
                        .child(caption(
                            crate::i18n::t(lang, "overview.task_panel_meta")
                                .replacen("{}", &self.task_running_count().to_string(), 1)
                                .replacen("{}", &self.task_concurrency.to_string(), 1)
                                .replacen(
                                    "{:.0}",
                                    &format!("{:.0}", self.task_overall_progress() * 100.0),
                                    1,
                                ),
                            &theme,
                        )),
                )
                .child(
                    widgets::icon_button(
                        "task-actions",
                        Icon::Ellipsis,
                        crate::i18n::t(lang, "common.actions"),
                        &theme,
                    )
                    .on_click(cx.listener(|this, event: &ClickEvent, _window, cx| {
                        this.task_menu_pos = if this.task_menu_pos.is_some() {
                            None
                        } else {
                            Some(event.position())
                        };
                        cx.notify();
                    }))
                    .when_some(self.task_menu_pos, |style, pos| {
                        style.child(
                            deferred(
                                anchored()
                                    .position(pos)
                                    .anchor(Anchor::TopRight)
                                    .offset(point(px(16.), px(6.)))
                                    .snap_to_window_with_margin(px(8.))
                                    .child(
                                        div()
                                            .id("task-actions-menu")
                                            .role(Role::Menu)
                                            .w(px(220.))
                                            .p(px(6.))
                                            .rounded(theme.r(10.))
                                            .bg(theme.surface)
                                            .border_1()
                                            .border_color(theme.border_strong)
                                            .shadow_lg()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .on_mouse_down_out(cx.listener(
                                                |this, _: &MouseDownEvent, _window, cx| {
                                                    this.task_menu_pos = None;
                                                    cx.notify();
                                                },
                                            ))
                                            .child(
                                                div()
                                                    .id("task-actions-queue")
                                                    .role(Role::MenuItem)
                                                    .h(px(30.))
                                                    .px(px(10.))
                                                    .rounded(theme.r(6.))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .cursor_pointer()
                                                    .text_size(px(12.))
                                                    .text_color(theme.text)
                                                    .hover(move |style| {
                                                        style.bg(theme.surface_hover)
                                                    })
                                                    .on_click(cx.listener(
                                                        |this, _: &ClickEvent, _window, cx| {
                                                            this.task_menu_pos = None;
                                                            this.queue_demo_tasks(cx);
                                                        },
                                                    ))
                                                    .child(crate::components::icons::icon(
                                                        Icon::Plus,
                                                        14.,
                                                        theme.accent,
                                                    ))
                                                    .child(crate::i18n::t(
                                                        lang,
                                                        "overview.queue_jobs",
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .id("task-actions-clear")
                                                    .role(Role::MenuItem)
                                                    .h(px(30.))
                                                    .px(px(10.))
                                                    .rounded(theme.r(6.))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .cursor_pointer()
                                                    .text_size(px(12.))
                                                    .text_color(theme.text)
                                                    .when(
                                                        self.task_completed_count() == 0,
                                                        |style| style.opacity(0.5),
                                                    )
                                                    .hover(move |style| {
                                                        style.bg(theme.surface_hover)
                                                    })
                                                    .on_click(cx.listener(
                                                        |this, _: &ClickEvent, _window, cx| {
                                                            this.task_menu_pos = None;
                                                            this.open_clear_tasks_dialog(cx);
                                                        },
                                                    ))
                                                    .child(crate::components::icons::icon(
                                                        Icon::Trash2,
                                                        14.,
                                                        theme.danger,
                                                    ))
                                                    .child(crate::i18n::t(
                                                        lang,
                                                        "downloads.clear_finished",
                                                    )),
                                            ),
                                    ),
                            )
                            .priority(10),
                        )
                    }),
                ),
        );

        let task_jobs = self.tasks.snapshot();
        if task_jobs.is_empty() {
            panel = panel.child(
                div()
                    .py(px(12.))
                    .flex()
                    .justify_center()
                    .child(caption(crate::i18n::t(lang, "overview.no_tasks"), &theme)),
            );
            return panel;
        }

        let mut list = div().flex().flex_col().gap(px(8.));
        for job in &task_jobs {
            let status = &job.state;

            let color = task_status_color(status, &theme);
            let row = progress_row(
                widgets::truncate(&job.title, 48),
                format!(
                    "{} · {:.0}%",
                    task_status_label(status, lang),
                    task_progress(status) * 100.0
                ),
                task_progress(status),
                color,
                &theme,
            );
            let actions = task_job_actions(job, &theme, lang, cx);
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(row)
                    .child(div().flex().justify_end().child(actions)),
            );
        }
        panel.child(list)
    }

    fn updates_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let phase = self.updates.phase();
        let phase_color = update_phase_color(phase, &theme);
        let release = self.updates.release();
        let mut section = div().flex().flex_col().gap(px(16.));

        let mut overview = widgets::card(&theme)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .flex_wrap()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(heading(
                                crate::i18n::t(lang, "updates.center_title"),
                                &theme,
                            ))
                            .child(caption(
                                crate::i18n::t(lang, "updates.installed_meta")
                                    .replacen("{}", &self.updates.current().to_string(), 1)
                                    .replacen("{}", self.updates.channel().label(), 1),
                                &theme,
                            )),
                    )
                    .child(widgets::badge(
                        phase.label(),
                        phase_color,
                        phase_color.opacity(0.16),
                        &theme,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(caption(crate::i18n::t(lang, "settings.channel"), &theme))
                    .children(Channel::ALL.iter().enumerate().map(|(index, channel)| {
                        let channel = channel.clone();
                        segment_button(
                            ("update-channel", index),
                            channel.label(),
                            self.updates.channel() == channel,
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.set_update_channel(channel.clone(), cx);
                            },
                        ))
                    })),
            );

        if matches!(
            phase,
            UpdatePhase::Downloading
                | UpdatePhase::Verifying
                | UpdatePhase::ReadyToInstall
                | UpdatePhase::WaitingForRestart
                | UpdatePhase::Installing
                | UpdatePhase::Relaunching
        ) {
            let fraction = if phase == UpdatePhase::Downloading {
                self.updates.progress()
            } else {
                1.0
            };
            let title = release
                .as_ref()
                .map(|release| {
                    crate::i18n::t(lang, "updates.version").replacen(
                        "{}",
                        &release.version.to_string(),
                        1,
                    )
                })
                .unwrap_or_else(|| crate::i18n::t(lang, "updates.package").to_string());
            overview = overview.child(progress_row(
                title,
                format!("{} · {:.0}%", phase.label(), fraction * 100.0),
                fraction,
                phase_color,
                &theme,
            ));
        }

        if let Some(err) = self.updates.error() {
            overview = overview.child(
                div()
                    .p(px(10.))
                    .rounded(theme.r(8.))
                    .bg(theme.danger_bg())
                    .text_size(px(11.))
                    .text_color(theme.danger)
                    .child(crate::i18n::t(lang, "updates.last_error").replacen("{}", &err, 1)),
            );
        }

        let mut actions = div().flex().items_center().gap(px(8.)).flex_wrap();
        match phase {
            UpdatePhase::Idle
            | UpdatePhase::UpToDate
            | UpdatePhase::CheckFailed
            | UpdatePhase::InstallFailed => {
                actions = actions.child(
                    widgets::button_with_icon(
                        "update-check",
                        Icon::RefreshCw,
                        crate::i18n::t(self.settings.language, "updates.check"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            this.start_update_check(cx);
                        },
                    )),
                );
            }
            UpdatePhase::UpdateAvailable => {
                actions = actions
                    .child(
                        widgets::button_with_icon(
                            "update-download",
                            Icon::Download,
                            crate::i18n::t(self.settings.language, "updates.download"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.start_update_download(cx);
                            },
                        )),
                    )
                    .child(
                        widgets::secondary_button(
                            "update-defer",
                            crate::i18n::t(lang, "updates.remind_later"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.defer_update(cx);
                            },
                        )),
                    );
            }
            UpdatePhase::Deferred => {
                actions = actions
                    .child(
                        widgets::button_with_icon(
                            "update-download",
                            Icon::Download,
                            crate::i18n::t(self.settings.language, "updates.download"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.start_update_download(cx);
                            },
                        )),
                    )
                    .child(
                        widgets::secondary_button(
                            "update-check",
                            crate::i18n::t(lang, "updates.check_again"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.start_update_check(cx);
                            },
                        )),
                    );
            }
            UpdatePhase::DownloadFailed | UpdatePhase::VerificationFailed => {
                actions = actions
                    .child(
                        widgets::button(
                            "update-retry",
                            crate::i18n::t(lang, "updates.retry_download"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.start_update_download(cx);
                            },
                        )),
                    )
                    .child(
                        widgets::secondary_button(
                            "update-check",
                            crate::i18n::t(lang, "updates.check_again"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.start_update_check(cx);
                            },
                        )),
                    );
            }
            UpdatePhase::ReadyToInstall => {
                actions = actions.child(
                    widgets::button_with_icon(
                        "update-install",
                        Icon::Download,
                        crate::i18n::t(lang, "updates.install_update"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            this.open_install_dialog(cx);
                        },
                    )),
                );
            }
            UpdatePhase::WaitingForRestart => {
                actions = actions.child(
                    widgets::button(
                        "update-restart",
                        crate::i18n::t(lang, "updates.restart_install"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            this.begin_install(cx);
                        },
                    )),
                );
            }
            UpdatePhase::Relaunching => {
                actions = actions.child(
                    widgets::secondary_button(
                        "update-reset",
                        crate::i18n::t(lang, "updates.reset_simulation"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            this.reset_update_demo(cx);
                        },
                    )),
                );
            }
            UpdatePhase::Checking
            | UpdatePhase::Downloading
            | UpdatePhase::Verifying
            | UpdatePhase::Installing => {
                actions = actions.child(caption(crate::i18n::t(lang, "updates.busy_hint"), &theme));
            }
        }
        overview = overview.child(actions);
        section = section.child(overview);

        let key_trimmed = self.settings.trusted_public_key.trim().to_string();
        let key_error = if key_trimmed.is_empty() {
            None
        } else {
            crate::services::update::validate_trusted_key(&key_trimmed)
                .err()
                .map(|err| {
                    let text = err.to_string();
                    text.strip_prefix("Trusted public key is not valid ")
                        .unwrap_or(&text)
                        .to_string()
                })
        };
        let repo_input = self.update_repo_input.clone();
        let manifest_input = self.update_manifest_input.clone();
        let key_input = self.update_public_key_input.clone();
        let ask_before_install = self.settings.ask_before_install;
        let check_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "updates.check_settings"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(caption(crate::i18n::t(lang, "settings.provider"), &theme))
                    .children(
                        UpdateProvider::ALL
                            .iter()
                            .enumerate()
                            .map(|(index, option)| {
                                let option = option.clone();
                                let label_key = match option {
                                    UpdateProvider::GithubReleases => "updates.provider_github",
                                    UpdateProvider::SignedManifest => "updates.provider_manifest",
                                };
                                let selected = self.settings.update_provider == option;
                                segment_button(
                                    ("update-provider", index),
                                    crate::i18n::t(lang, label_key),
                                    selected,
                                    &theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.set_update_provider(option.clone(), cx);
                                    },
                                ))
                            }),
                    ),
            )
            .child(caption(
                crate::i18n::t(lang, "updates.provider_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(caption(
                        crate::i18n::t(lang, "settings.github_repo"),
                        &theme,
                    ))
                    .child(repo_input)
                    .child(caption(
                        crate::i18n::t(lang, "updates.repo_caption"),
                        &theme,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(caption(
                        crate::i18n::t(lang, "settings.manifest_url"),
                        &theme,
                    ))
                    .child(manifest_input)
                    .child(caption(
                        crate::i18n::t(lang, "updates.manifest_caption"),
                        &theme,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(caption(
                        crate::i18n::t(lang, "settings.trusted_key"),
                        &theme,
                    ))
                    .child(key_input)
                    .child(caption(crate::i18n::t(lang, "updates.key_caption"), &theme))
                    .when_some(key_error, |style, err| {
                        style.child(div().text_size(px(11.)).text_color(theme.danger).child(
                            crate::i18n::t(lang, "updates.key_invalid").replacen("{}", &err, 1),
                        ))
                    }),
            )
            .child(setting_switch_row(
                crate::i18n::t(lang, "settings.ask_before_install"),
                crate::i18n::t(lang, "updates.ask_install_desc"),
                widgets::switch("update-ask-install", ask_before_install, &theme).on_click(
                    cx.listener(|this, _: &bool, _window, cx| {
                        this.settings.ask_before_install = !this.settings.ask_before_install;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
                &theme,
            ));
        section = section.child(check_card);

        if let Some(release) = &release {
            section = section.child(
                widgets::card(&theme)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(heading(
                                crate::i18n::t(lang, "updates.release_title").replacen(
                                    "{}",
                                    &release.version.to_string(),
                                    1,
                                ),
                                &theme,
                            ))
                            .when(release.version.is_prerelease(), |style| {
                                style.child(widgets::badge(
                                    crate::i18n::t(lang, "common.pre_release"),
                                    theme.warning,
                                    theme.warning_bg(),
                                    &theme,
                                ))
                            })
                            .child(caption(
                                crate::i18n::t(lang, "updates.release_size").replacen(
                                    "{}",
                                    &widgets::format_bytes(release.size_bytes),
                                    1,
                                ),
                                &theme,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(theme.muted)
                            .child(release.notes.clone()),
                    ),
            );
        }

        section.child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(12.))
                .child(card::info_panel(
                    crate::i18n::t(lang, "updates.info_state_title"),
                    crate::i18n::t(lang, "updates.info_state_body"),
                    &theme,
                ))
                .child(card::info_panel(
                    crate::i18n::t(lang, "updates.info_transport_title"),
                    crate::i18n::t(lang, "updates.info_transport_body"),
                    &theme,
                )),
        )
    }

    fn resources_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let latest = self.resources.latest();
        let cpu = latest.map(|sample| sample.cpu_percent).unwrap_or(0.0);
        let memory = latest.map(|sample| sample.memory_mb).unwrap_or(0.0);
        let total_memory = latest.map(|sample| sample.total_memory_mb).unwrap_or(0.0);
        let mem_pct = latest.map(|sample| sample.memory_percent).unwrap_or(0.0);
        let mem_value = if total_memory > 0.0 {
            format!("{:.1} / {:.1} GB", memory / 1024.0, total_memory / 1024.0)
        } else {
            format!("{memory:.0} MB")
        };
        let mem_detail = if total_memory > 0.0 {
            format!("{mem_pct:.0}% used")
        } else {
            crate::i18n::t(lang, "resources.memory_detail")
                .replacen(
                    "{:.0}",
                    &format!("{:.0}", self.resources.average_memory()),
                    1,
                )
                .replacen("{:.0}", &format!("{:.0}", self.resources.peak_memory()), 1)
        };
        let mut section = div().flex().flex_col().gap(px(16.));

        section = section.child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(12.))
                .child(card::metric(
                    crate::i18n::t(lang, "resources.cpu_now"),
                    format!("{cpu:.0}%"),
                    crate::i18n::t(lang, "resources.cpu_detail")
                        .replacen("{:.0}", &format!("{:.0}", self.resources.average_cpu()), 1)
                        .replacen("{:.0}", &format!("{:.0}", self.resources.peak_cpu()), 1),
                    &theme,
                ))
                .child(card::metric(
                    crate::i18n::t(lang, "resources.memory_now"),
                    mem_value,
                    mem_detail,
                    &theme,
                ))
                .child(card::metric(
                    crate::i18n::t(lang, "resources.cores"),
                    self.resources.cores().to_string(),
                    crate::i18n::t(lang, "resources.cores_detail").replacen(
                        "{}",
                        &self.resources.capacity().to_string(),
                        1,
                    ),
                    &theme,
                )),
        );

        let mut history = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(14.))
            .rounded(theme.r(12.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(heading(
                        crate::i18n::t(lang, "resources.history_title"),
                        &theme,
                    ))
                    .child(caption(
                        crate::i18n::t(lang, "resources.history_meta").replacen(
                            "{}",
                            &self.resources.samples().len().to_string(),
                            1,
                        ),
                        &theme,
                    )),
            );
        let mut chart = div().flex().items_end().gap(px(3.)).h(px(110.)).w_full();
        for sample in self.resources.samples() {
            let fraction = (sample.cpu_percent.clamp(0.0, 100.0) / 100.0).max(0.04);
            chart = chart.child(
                div().flex_1().h_full().flex().items_end().child(
                    div()
                        .w_full()
                        .h(relative(fraction))
                        .rounded(theme.r(2.))
                        .bg(theme.accent),
                ),
            );
        }
        history = history.child(chart);
        section = section.child(history);

        let storage_bytes: u64 = self.storage_usage.iter().map(|usage| usage.bytes).sum();
        let mut storage = widgets::card(&theme)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(heading(
                        crate::i18n::t(lang, "resources.storage_title").replacen(
                            "{}",
                            &widgets::format_bytes(storage_bytes),
                            1,
                        ),
                        &theme,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                widgets::secondary_button_with_icon(
                                    "resources-rescan",
                                    Icon::RefreshCw,
                                    crate::i18n::t(lang, "resources.rescan"),
                                    &theme,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.rescan_storage_action(cx);
                                    },
                                )),
                            )
                            .child(
                                widgets::secondary_button(
                                    "resources-storage",
                                    crate::i18n::t(lang, "resources.open_details"),
                                    &theme,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, window, cx| {
                                        this.open_storage_slideover(window, cx);
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    "resources-cleanup",
                                    crate::i18n::t(lang, "resources.cleanup"),
                                    &theme,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.request_cleanup(cx);
                                    },
                                )),
                            ),
                    ),
            )
            .child(caption(
                crate::i18n::t(lang, "resources.storage_caption"),
                &theme,
            ));

        if self.paths.is_none() {
            storage = storage.child(card::status_row(
                crate::i18n::t(lang, "settings.paths"),
                crate::i18n::t(lang, "resources.dir_unavailable"),
                &theme,
            ));
        }
        for usage in &self.storage_usage {
            let label = usage.category.label();
            let path = usage.path.clone();
            let path_str = usage.path.display().to_string();
            let exists = usage.exists;
            let cleanup_ok = usage.category.is_cleanup_eligible();
            let res_items = if self.wc_open_menu == Some(label) {
                let p_open = path.clone();
                let p_copy = path_str.clone();
                let mut items = vec![
                    crate::components::dropdown_menu::menu_item(
                        format!("res-ctx-open-{label}"),
                        "Mở thư mục",
                        if exists { theme.text } else { theme.muted },
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            if exists {
                                if let Err(err) = crate::modules::windows_care::open_target_folder(
                                    "resources",
                                    Some(&p_open),
                                ) {
                                    this.showcase_toast(ToastKind::Danger, err, cx);
                                }
                            } else {
                                this.showcase_toast(
                                    ToastKind::Info,
                                    "Thư mục chưa được tạo trên ổ đĩa.",
                                    cx,
                                );
                            }
                            cx.notify();
                        }),
                    ),
                    crate::components::dropdown_menu::menu_item(
                        format!("res-ctx-copy-{label}"),
                        "Sao chép đường dẫn",
                        theme.muted,
                        &theme,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(p_copy.clone()));
                            this.showcase_toast(ToastKind::Info, "Đã sao chép đường dẫn.", cx);
                            cx.notify();
                        }),
                    ),
                    crate::components::dropdown_menu::menu_item(
                        format!("res-ctx-rescan-{label}"),
                        "Quét lại dung lượng",
                        theme.text,
                        &theme,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            this.rescan_storage_action(cx);
                            cx.notify();
                        }),
                    ),
                ];
                if cleanup_ok {
                    items.push(crate::components::dropdown_menu::menu_item(
                        format!("res-ctx-clean-{label}"),
                        "Dọn dẹp dữ liệu tạm",
                        theme.danger,
                        &theme,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.wc_open_menu = None;
                            this.wc_menu_pos = None;
                            this.request_cleanup(cx);
                            cx.notify();
                        }),
                    ));
                }
                items
            } else {
                Vec::new()
            };
            let more_wrap = self.wc_more_menu_wrap(label, res_items, &theme, cx);
            storage = storage.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            this.open_wc_context_menu_at(label, Some(ev.position), cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(card::status_row(
                                label,
                                crate::i18n::t(lang, "resources.usage_row")
                                    .replacen("{}", &widgets::format_bytes(usage.bytes), 1)
                                    .replacen("{}", &usage.files.to_string(), 1)
                                    .replacen(
                                        "{}",
                                        if exists {
                                            ""
                                        } else {
                                            crate::i18n::t(lang, "resources.not_created")
                                        },
                                        1,
                                    )
                                    .replacen(
                                        "{}",
                                        if cleanup_ok {
                                            crate::i18n::t(lang, "resources.cleanup_eligible")
                                        } else {
                                            crate::i18n::t(lang, "resources.preserved")
                                        },
                                        1,
                                    ),
                                &theme,
                            ))
                            .child(div().px(px(4.)).child(caption(
                                widgets::truncate(&path_str, 72),
                                &theme,
                            ))),
                    )
                    .child(more_wrap),
            );
        }
        section = section.child(storage);

        if let Some(report) = &self.cleanup_report {
            let ok = report.errors.is_empty();
            let mut card = widgets::card(&theme)
                .child(heading(
                    crate::i18n::t(lang, "resources.last_cleanup"),
                    &theme,
                ))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(if ok { theme.success } else { theme.warning })
                        .child(
                            crate::i18n::t(lang, "resources.last_cleanup_summary")
                                .replacen("{}", &report.removed.to_string(), 1)
                                .replacen("{}", &widgets::format_bytes(report.total_bytes), 1)
                                .replacen("{}", &report.total_files.to_string(), 1)
                                .replacen(
                                    "{}",
                                    if ok {
                                        ""
                                    } else {
                                        crate::i18n::t(lang, "resources.some_failed")
                                    },
                                    1,
                                ),
                        ),
                );
            for err in report.errors.iter().take(4) {
                card = card.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.danger)
                        .child(widgets::truncate(err, 110)),
                );
            }
            section = section.child(card);
        }

        section
    }

    fn settings_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let settings_path = self
            .paths
            .as_ref()
            .map(|paths| paths.settings_file().display().to_string());
        let concurrency = self.settings.max_concurrent_downloads;

        let theme_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(self.settings.language, "settings.appearance"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "settings.appearance_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_wrap()
                    .children(ThemeMode::ALL.iter().enumerate().map(|(index, mode)| {
                        let mode = *mode;
                        segment_button(
                            ("settings-theme", index),
                            mode.label(),
                            self.settings.theme == mode,
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.set_theme_mode(mode, cx);
                            },
                        ))
                    })),
            );

        let mut shell_buttons = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .flex_wrap()
            .child(
                segment_button(
                    ("settings-shell", 0usize),
                    crate::i18n::t(lang, "settings.shell_auto"),
                    self.settings.preferred_shell.trim().is_empty(),
                    &theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.settings.preferred_shell.clear();
                    this.persist_settings();
                    cx.notify();
                })),
            );
        for (idx, sh) in self.detected_shells.iter().enumerate() {
            let p_str = sh.path_str();
            let active = self.settings.preferred_shell.eq_ignore_ascii_case(&p_str);
            shell_buttons = shell_buttons.child(
                segment_button(
                    ("settings-shell", idx + 1),
                    sh.label.clone(),
                    active,
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.settings.preferred_shell = p_str.clone();
                    this.persist_settings();
                    cx.notify();
                })),
            );
        }
        let shell_card = widgets::card(&theme)
            .child(heading(crate::i18n::t(lang, "settings.shell"), &theme))
            .child(caption(
                crate::i18n::t(lang, "settings.shell_caption"),
                &theme,
            ))
            .child(shell_buttons);

        let language_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(self.settings.language, "settings.language"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "settings.language_caption"),
                &theme,
            ))
            .child(
                div().flex().items_center().gap(px(8.)).children(
                    [Language::English, Language::Vietnamese]
                        .iter()
                        .enumerate()
                        .map(|(index, language)| {
                            let language = *language;
                            let label = match language {
                                Language::English => "English",
                                Language::Vietnamese => "Tiếng Việt",
                            };
                            segment_button(
                                ("settings-language", index),
                                label,
                                self.settings.language == language,
                                &theme,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    this.set_language(language, cx);
                                },
                            ))
                        }),
                ),
            );

        let channel_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(self.settings.language, "settings.channel"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "settings.channel_caption"),
                &theme,
            ))
            .child(div().flex().items_center().gap(px(8.)).children(
                Channel::ALL.iter().enumerate().map(|(index, channel)| {
                    let channel = channel.clone();
                    segment_button(
                        ("settings-channel", index),
                        channel.label(),
                        self.settings.channel == channel,
                        &theme,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.set_update_channel(channel.clone(), cx);
                        },
                    ))
                }),
            ));

        let concurrency_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(self.settings.language, "settings.concurrency"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "settings.concurrency_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(
                                        crate::i18n::t(lang, "settings.concurrency_value")
                                            .replacen("{}", &concurrency.to_string(), 1),
                                    ),
                            )
                            .child(div().text_size(px(11.)).text_color(theme.muted).child(
                                format!("{MIN_CONCURRENT_DOWNLOADS}–{MAX_CONCURRENT_DOWNLOADS}"),
                            )),
                    )
                    .child({
                        let view = cx.entity().clone();
                        widgets::slider(
                            "settings-concurrency-slider",
                            concurrency as f64,
                            MIN_CONCURRENT_DOWNLOADS as f64,
                            MAX_CONCURRENT_DOWNLOADS as f64,
                            1.0,
                            &theme,
                            move |next, _window, cx| {
                                let next = next.round() as u8;
                                view.update(cx, |this, cx| {
                                    this.apply_max_downloads(next, cx);
                                });
                            },
                        )
                    }),
            );

        let auto_check = self.settings.auto_check_updates;
        let auto_download = self.settings.auto_download_updates;
        let switches_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(self.settings.language, "settings.updates"),
                &theme,
            ))
            .child(setting_switch_row(
                crate::i18n::t(lang, "settings.auto_check"),
                crate::i18n::t(lang, "settings.auto_check_desc"),
                widgets::switch("settings-auto-check", auto_check, &theme).on_click(cx.listener(
                    |this, _: &bool, _window, cx| {
                        this.settings.auto_check_updates = !this.settings.auto_check_updates;
                        this.persist_settings();
                        cx.notify();
                    },
                )),
                &theme,
            ))
            .child(setting_switch_row(
                crate::i18n::t(lang, "settings.auto_download"),
                crate::i18n::t(lang, "settings.auto_download_desc"),
                widgets::switch("settings-auto-download", auto_download, &theme).on_click(
                    cx.listener(|this, _: &bool, _window, cx| {
                        this.settings.auto_download_updates = !this.settings.auto_download_updates;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
                &theme,
            ));

        let sidebar_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(self.settings.language, "sidebar.mode"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "settings.sidebar_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_wrap()
                    .children(SidebarMode::ALL.iter().enumerate().map(|(index, mode)| {
                        let mode = *mode;
                        segment_button(
                            ("settings-sidebar", index),
                            mode.label(),
                            self.settings.sidebar_mode == mode,
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.set_sidebar_mode(mode, cx);
                            },
                        ))
                    })),
            );

        let style_card = widgets::card(&theme)
            .child(heading(crate::i18n::t(lang, "settings.style"), &theme))
            .child(caption(
                crate::i18n::t(lang, "settings.style_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .flex_wrap()
                    .children(AppStyle::ALL.iter().enumerate().map(|(index, style)| {
                        let style = *style;
                        segment_button(
                            ("settings-style", index),
                            style.label(),
                            self.settings.style == style,
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.set_app_style(style, cx);
                            },
                        ))
                    })),
            );

        let accent_card = widgets::card(&theme)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(heading(
                        crate::i18n::t(self.settings.language, "settings.accent"),
                        &theme,
                    ))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.accent)
                            .child(self.settings.accent_color.clone()),
                    ),
            )
            .child(caption(
                crate::i18n::t(lang, "settings.accent_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .flex_wrap()
                    .children(ACCENT_PRESETS.iter().enumerate().map(|(index, preset)| {
                        let preset = *preset;
                        let selected = self.settings.accent_color == preset;
                        tooltip::attach(
                            div()
                                .id(("settings-accent", index))
                                .role(Role::Button)
                                .aria_label(preset)
                                .aria_selected(selected)
                                .w(px(24.))
                                .h(px(24.))
                                .rounded(theme.r(999.))
                                .bg(theme.with_accent(preset).accent)
                                .cursor_pointer()
                                .border_2()
                                .border_color(if selected { theme.text } else { theme.border })
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.set_accent_color(preset, cx);
                                })),
                            preset,
                        )
                    })),
            );

        let radius = self.settings.border_radius;
        let radius_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(self.settings.language, "settings.radius"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "settings.radius_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(format!("{radius}px")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child("0–24px"),
                            ),
                    )
                    .child({
                        let view = cx.entity().clone();
                        widgets::slider(
                            "settings-radius-slider",
                            radius as f64,
                            0.0,
                            24.0,
                            2.0,
                            &theme,
                            move |next, _window, cx| {
                                let next = next.round() as u8;
                                view.update(cx, |this, cx| {
                                    this.set_border_radius(next, cx);
                                });
                            },
                        )
                    }),
            );

        let opacity = self.settings.ui_opacity;
        let opacity_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(self.settings.language, "settings.opacity"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "settings.opacity_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(format!("{opacity}%")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child("40–100%"),
                            ),
                    )
                    .child({
                        let view = cx.entity().clone();
                        widgets::slider(
                            "settings-opacity-slider",
                            opacity as f64,
                            40.0,
                            100.0,
                            5.0,
                            &theme,
                            move |next, _window, cx| {
                                let next = next.round() as u8;
                                view.update(cx, |this, cx| {
                                    this.set_ui_opacity(next, cx);
                                });
                            },
                        )
                    }),
            );

        let storage_fields_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "settings.storage_title"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "settings.storage_fields_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(caption(
                                crate::i18n::t(lang, "settings.cache_quota"),
                                &theme,
                            ))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(format!("{} MB", self.settings.cache_quota_mb)),
                            ),
                    )
                    .child({
                        let view = cx.entity().clone();
                        widgets::slider(
                            "settings-quota-slider",
                            self.settings.cache_quota_mb as f64,
                            64.0,
                            4096.0,
                            64.0,
                            &theme,
                            move |next, _window, cx| {
                                let next = (next.round() as u64).clamp(64, 4096);
                                view.update(cx, |this, cx| {
                                    if this.settings.cache_quota_mb != next {
                                        this.settings.cache_quota_mb = next;
                                        this.persist_settings();
                                        cx.notify();
                                    }
                                });
                            },
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(caption(
                                crate::i18n::t(lang, "settings.logs_max_files"),
                                &theme,
                            ))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(self.settings.logs_max_files.to_string()),
                            ),
                    )
                    .child({
                        let view = cx.entity().clone();
                        widgets::slider(
                            "settings-logfiles-slider",
                            self.settings.logs_max_files as f64,
                            1.0,
                            100.0,
                            1.0,
                            &theme,
                            move |next, _window, cx| {
                                let next = (next.round() as u32).clamp(1, 100);
                                view.update(cx, |this, cx| {
                                    if this.settings.logs_max_files != next {
                                        this.settings.logs_max_files = next;
                                        this.persist_settings();
                                        cx.notify();
                                    }
                                });
                            },
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(caption(
                                crate::i18n::t(lang, "settings.logs_max_file_mb"),
                                &theme,
                            ))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(format!("{} MB", self.settings.logs_max_file_mb)),
                            ),
                    )
                    .child({
                        let view = cx.entity().clone();
                        widgets::slider(
                            "settings-logsize-slider",
                            self.settings.logs_max_file_mb as f64,
                            1.0,
                            1024.0,
                            1.0,
                            &theme,
                            move |next, _window, cx| {
                                let next = (next.round() as u64).clamp(1, 1024);
                                view.update(cx, |this, cx| {
                                    if this.settings.logs_max_file_mb != next {
                                        this.settings.logs_max_file_mb = next;
                                        this.persist_settings();
                                        cx.notify();
                                    }
                                });
                            },
                        )
                    }),
            );

        let paths_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "settings.storage_title"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "settings.storage_caption"),
                &theme,
            ))
            .when_some(settings_path, |style, path| {
                style.child(card::status_row(
                    crate::i18n::t(lang, "settings.settings_file"),
                    path,
                    &theme,
                ))
            })
            .when_some(self.settings_error.as_ref(), |style, err| {
                style.child(
                    div()
                        .p(px(8.))
                        .rounded(theme.r(8.))
                        .bg(theme.danger_bg())
                        .text_size(px(11.))
                        .text_color(theme.danger)
                        .child(err.clone()),
                )
            });

        let app_card = widgets::card(&theme)
            .child(heading(crate::i18n::t(lang, "settings.app"), &theme))
            .child(card::status_row(
                crate::i18n::t(lang, "settings.version"),
                APP_VERSION,
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        widgets::secondary_button_with_icon(
                            "settings-about",
                            Icon::Info,
                            crate::i18n::t(lang, "settings.about_btn"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.slideover = None;
                                this.open_about_dialog(cx);
                            },
                        )),
                    )
                    .child(
                        widgets::secondary_button_with_icon(
                            "settings-updates",
                            Icon::RefreshCw,
                            crate::i18n::t(lang, "settings.updates_btn"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.slideover = None;
                                this.go_to(Screen::Updates, cx);
                            },
                        )),
                    ),
            );

        div()
            .w_full()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(theme_card)
            .child(language_card)
            .child(shell_card)
            .child(channel_card)
            .child(concurrency_card)
            .child(switches_card)
            .child(sidebar_card)
            .child(style_card)
            .child(accent_card)
            .child(radius_card)
            .child(opacity_card)
            .child(storage_fields_card)
            .child(paths_card)
            .child(app_card)
    }

    fn components_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let showcase_value = self.showcase_input.read(cx).content().to_string();
        let showcase_email = self.showcase_email_input.read(cx).content().to_string();

        let buttons_card = widgets::card(&theme)
            .child(heading(crate::i18n::t(lang, "showcase.buttons"), &theme))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        widgets::button(
                            "showcase-primary",
                            crate::i18n::t(lang, "showcase.primary"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_toast(
                                    ToastKind::Info,
                                    crate::i18n::t(lang, "showcase.clicked_primary"),
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        widgets::secondary_button(
                            "showcase-secondary",
                            crate::i18n::t(lang, "showcase.secondary"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_toast(
                                    ToastKind::Success,
                                    crate::i18n::t(lang, "showcase.clicked_secondary"),
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        widgets::ghost_button(
                            "showcase-ghost",
                            crate::i18n::t(lang, "showcase.ghost"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_toast(
                                    ToastKind::Warning,
                                    crate::i18n::t(lang, "showcase.clicked_ghost"),
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        widgets::danger_button(
                            "showcase-danger",
                            crate::i18n::t(lang, "showcase.danger"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_toast(
                                    ToastKind::Danger,
                                    crate::i18n::t(lang, "showcase.clicked_danger"),
                                    cx,
                                );
                            },
                        )),
                    ),
            );

        let badges_card = widgets::card(&theme)
            .child(heading(crate::i18n::t(lang, "showcase.badges"), &theme))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(widgets::badge(
                        crate::i18n::t(lang, "showcase.badge_neutral"),
                        theme.muted,
                        theme.surface_hover,
                        &theme,
                    ))
                    .child(widgets::badge(
                        crate::i18n::t(lang, "showcase.badge_accent"),
                        theme.accent,
                        theme.accent_bg(),
                        &theme,
                    ))
                    .child(widgets::badge(
                        crate::i18n::t(lang, "showcase.badge_success"),
                        theme.success,
                        theme.success_bg(),
                        &theme,
                    ))
                    .child(widgets::badge(
                        crate::i18n::t(lang, "showcase.badge_warning"),
                        theme.warning,
                        theme.warning_bg(),
                        &theme,
                    ))
                    .child(widgets::badge(
                        crate::i18n::t(lang, "showcase.badge_danger"),
                        theme.danger,
                        theme.danger_bg(),
                        &theme,
                    )),
            );

        let state_card =
            widgets::card(&theme)
                .child(heading(
                    crate::i18n::t(lang, "showcase.state_title"),
                    &theme,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(theme.text)
                                        .child(crate::i18n::t(lang, "showcase.switch")),
                                )
                                .child(caption(
                                    if self.showcase_toggle {
                                        crate::i18n::t(lang, "showcase.state_on")
                                    } else {
                                        crate::i18n::t(lang, "showcase.state_off")
                                    },
                                    &theme,
                                )),
                        )
                        .child(
                            widgets::switch("showcase-switch", self.showcase_toggle, &theme)
                                .on_click(cx.listener(|this, _: &bool, _window, cx| {
                                    this.showcase_toggle = !this.showcase_toggle;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(caption(crate::i18n::t(lang, "showcase.progress"), &theme))
                        .child(widgets::progress_bar(
                            "showcase-progress",
                            0.64,
                            theme.accent,
                            theme.border,
                            &theme,
                        )),
                )
                .child({
                    let tabs = [
                        crate::i18n::t(lang, "showcase.tab_overview"),
                        crate::i18n::t(lang, "showcase.tab_status"),
                        crate::i18n::t(lang, "showcase.tab_details"),
                    ];
                    let mut tab_row = div().flex().items_center().gap(px(6.));
                    for (index, label) in tabs.iter().enumerate() {
                        let active = self.showcase_tab == index;
                        tab_row = tab_row.child(
                            segment_button(("showcase-tab", index), *label, active, &theme)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.showcase_tab = index;
                                    cx.notify();
                                })),
                        );
                    }
                    let body: AnyElement = match self.showcase_tab {
                        0 => caption(crate::i18n::t(lang, "showcase.tab_body"), &theme)
                            .into_any_element(),
                        1 => div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(card::status_row(
                                crate::i18n::t(lang, "showcase.renderer"),
                                crate::i18n::t(lang, "showcase.renderer_value"),
                                &theme,
                            ))
                            .child(card::status_row(
                                crate::i18n::t(lang, "showcase.webview"),
                                crate::i18n::t(lang, "showcase.not_used"),
                                &theme,
                            ))
                            .into_any_element(),
                        _ => card::info_panel(
                            crate::i18n::t(lang, "showcase.no_registry_title"),
                            crate::i18n::t(lang, "showcase.no_registry_body"),
                            &theme,
                        )
                        .into_any_element(),
                    };
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(tab_row)
                        .child(body)
                });

        let input_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "showcase.input_title"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "showcase.input_caption"),
                &theme,
            ))
            .child(self.showcase_input.clone())
            .child(caption(
                crate::i18n::t(lang, "showcase.input_current").replacen(
                    "{}",
                    &widgets::truncate(&showcase_value, 60),
                    1,
                ),
                &theme,
            ));

        let popover_trigger = widgets::secondary_button(
            "showcase-popover",
            crate::i18n::t(lang, "showcase.open_popover"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.popover_open = !this.popover_open;
            cx.notify();
        }))
        .when(self.popover_open, |style| {
            style.child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .offset(point(px(0.), px(6.)))
                        .snap_to_window_with_margin(px(8.))
                        .child(
                            popover::panel(&theme)
                                .id("showcase-popover-panel")
                                .w(px(280.))
                                .child(heading(
                                    crate::i18n::t(lang, "showcase.popover_title"),
                                    &theme,
                                ))
                                .child(caption(
                                    crate::i18n::t(lang, "showcase.popover_body"),
                                    &theme,
                                ))
                                .child(
                                    div().flex().justify_end().child(
                                        widgets::button(
                                            "showcase-popover-ok",
                                            crate::i18n::t(lang, "common.got_it"),
                                            &theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                this.popover_open = false;
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                                )
                                .on_mouse_down_out(cx.listener(
                                    |this, _: &MouseDownEvent, _window, cx| {
                                        this.popover_open = false;
                                        cx.notify();
                                    },
                                )),
                        ),
                )
                .priority(10),
            )
        });

        let overlays_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "showcase.overlays_title"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "showcase.overlays_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        widgets::button(
                            "showcase-dialog",
                            crate::i18n::t(lang, "showcase.open_dialog"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.open_demo_dialog(cx);
                            },
                        )),
                    )
                    .child(
                        widgets::secondary_button(
                            "showcase-slideover",
                            crate::i18n::t(lang, "showcase.open_slideover"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.popover_open = false;
                                this.slideover = Some(SlideoverKind::Demo);
                                window.focus(&this.focus_handle, cx);
                                cx.notify();
                            },
                        )),
                    )
                    .child(popover_trigger)
                    .child(
                        widgets::secondary_button(
                            "showcase-tooltip",
                            crate::i18n::t(lang, "showcase.tooltip_button"),
                            &theme,
                        )
                        .tooltip(crate::i18n::t(lang, "showcase.tooltip_text")),
                    )
                    .child(
                        widgets::ghost_button(
                            "showcase-toast-info",
                            crate::i18n::t(lang, "showcase.toast_info"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_toast(
                                    ToastKind::Info,
                                    crate::i18n::t(lang, "showcase.toast_info_msg"),
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        widgets::ghost_button(
                            "showcase-toast-success",
                            crate::i18n::t(lang, "showcase.toast_success"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_toast(
                                    ToastKind::Success,
                                    crate::i18n::t(lang, "showcase.toast_success_msg"),
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        widgets::ghost_button(
                            "showcase-toast-warning",
                            crate::i18n::t(lang, "showcase.toast_warning"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_toast(
                                    ToastKind::Warning,
                                    crate::i18n::t(lang, "showcase.toast_warning_msg"),
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        widgets::ghost_button(
                            "showcase-toast-danger",
                            crate::i18n::t(lang, "showcase.toast_danger"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_toast(
                                    ToastKind::Danger,
                                    crate::i18n::t(lang, "showcase.toast_danger_msg"),
                                    cx,
                                );
                            },
                        )),
                    ),
            );

        let cards_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "showcase.cards_title"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(12.))
                    .child(card::metric(
                        crate::i18n::t(lang, "showcase.metric_title"),
                        "1,284",
                        crate::i18n::t(lang, "showcase.metric_detail"),
                        &theme,
                    ))
                    .child(card::info_panel(
                        crate::i18n::t(lang, "showcase.info_panel_title"),
                        crate::i18n::t(lang, "showcase.info_panel_body"),
                        &theme,
                    )),
            )
            .child(card::status_row(
                crate::i18n::t(lang, "showcase.status_row_title"),
                crate::i18n::t(lang, "showcase.status_row_detail"),
                &theme,
            ));

        let field = |label: &'static str,
                     hint: &'static str,
                     input: Entity<TextInput>,
                     error: Option<String>| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .flex_1()
                .min_w(px(220.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(crate::i18n::t(lang, label)),
                )
                .child(input)
                .when_some(error, |style, err| {
                    style.child(div().text_size(px(11.)).text_color(theme.danger).child(err))
                })
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(crate::i18n::t(lang, hint)),
                )
        };
        let email_error = if showcase_email.contains('@') && showcase_email.contains('.') {
            None
        } else {
            Some(crate::i18n::t(lang, "showcase.email_error").to_string())
        };
        let form_fields_card = widgets::card(&theme)
            .child(heading(crate::i18n::t(lang, "showcase.form_title"), &theme))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(12.))
                    .child(field(
                        "showcase.display_name",
                        "showcase.display_name_hint",
                        self.showcase_input.clone(),
                        None,
                    ))
                    .child(field(
                        "showcase.email",
                        "showcase.email_hint",
                        self.showcase_email_input.clone(),
                        email_error,
                    )),
            )
            .child({
                let checked = self.showcase_check;
                div()
                    .id("showcase-check")
                    .role(Role::CheckBox)
                    .aria_selected(checked)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.showcase_check = !this.showcase_check;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size(px(16.))
                            .rounded(theme.r(4.))
                            .border_1()
                            .border_color(if checked {
                                theme.accent
                            } else {
                                theme.border_strong
                            })
                            .bg(if checked {
                                theme.accent
                            } else {
                                theme.input_bg
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(checked, |style| {
                                style.child(icon(Icon::Check, 11., theme.on_accent))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.text)
                                    .child(crate::i18n::t(lang, "showcase.demo_option")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child(crate::i18n::t(lang, "showcase.demo_option_hint")),
                            ),
                    )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "showcase.contact_method")),
                    )
                    .child(
                        div().flex().flex_row().flex_wrap().gap(px(14.)).children(
                            [
                                "showcase.contact_email",
                                "showcase.contact_phone",
                                "showcase.contact_chat",
                            ]
                            .iter()
                            .enumerate()
                            .map(|(index, key)| {
                                let selected = self.showcase_radio == index;
                                div()
                                    .id(("showcase-radio", index))
                                    .role(Role::RadioButton)
                                    .aria_selected(selected)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .cursor_pointer()
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _window, cx| {
                                            this.showcase_radio = index;
                                            cx.notify();
                                        },
                                    ))
                                    .child(
                                        div()
                                            .size(px(16.))
                                            .rounded(theme.r(999.))
                                            .border_1()
                                            .border_color(if selected {
                                                theme.accent
                                            } else {
                                                theme.border_strong
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(selected, |style| {
                                                style.child(
                                                    div()
                                                        .size(px(8.))
                                                        .rounded(theme.r(999.))
                                                        .bg(theme.accent),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(theme.text)
                                            .child(crate::i18n::t(lang, key)),
                                    )
                            }),
                        ),
                    )
                    .child(caption(
                        crate::i18n::t(lang, "showcase.contact_hint"),
                        &theme,
                    )),
            );

        let path_line = |label: &'static str,
                         hint: &'static str,
                         button_id: &'static str,
                         button_label: &'static str,
                         value: String,
                         pick: u8| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .flex_1()
                .min_w(px(260.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(crate::i18n::t(lang, label)),
                )
                .child(
                    widgets::secondary_button(
                        button_id,
                        crate::i18n::t(lang, button_label),
                        &theme,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            if pick == 3 {
                                this.showcase_save_path(cx);
                            } else {
                                this.showcase_pick_paths(pick, cx);
                            }
                        },
                    )),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text)
                        .truncate()
                        .child(value),
                )
                .child(caption(crate::i18n::t(lang, hint), &theme))
        };
        let no_selection = crate::i18n::t(lang, "showcase.no_selection").to_string();
        let picked_files = if self.showcase_picked_files.is_empty() {
            no_selection.clone()
        } else {
            widgets::truncate(&self.showcase_picked_files.join(", "), 70)
        };
        let file_dialogs_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "showcase.file_dialogs_title"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "showcase.file_dialogs_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(12.))
                    .child(path_line(
                        "showcase.open_image",
                        "showcase.open_image_hint",
                        "showcase-pick-image",
                        "showcase.open_image",
                        self.showcase_picked_file
                            .clone()
                            .unwrap_or_else(|| no_selection.clone()),
                        0,
                    ))
                    .child(path_line(
                        "showcase.choose_folder",
                        "showcase.choose_folder_hint",
                        "showcase-pick-folder",
                        "showcase.choose_folder",
                        self.showcase_picked_folder
                            .clone()
                            .unwrap_or_else(|| no_selection.clone()),
                        1,
                    ))
                    .child(path_line(
                        "showcase.open_files",
                        "showcase.open_files_hint",
                        "showcase-pick-files",
                        "showcase.open_files",
                        picked_files,
                        2,
                    ))
                    .child(path_line(
                        "showcase.save_file_as",
                        "showcase.save_file_hint",
                        "showcase-save-file",
                        "showcase.save_file_as",
                        self.showcase_saved_path
                            .clone()
                            .unwrap_or_else(|| no_selection.clone()),
                        3,
                    )),
            );

        let icon_tiles: [(Icon, &'static str); 16] = [
            (Icon::House, "House"),
            (Icon::Download, "Download"),
            (Icon::RefreshCw, "RefreshCw"),
            (Icon::Settings, "Settings"),
            (Icon::FolderOpen, "FolderOpen"),
            (Icon::FileText, "FileText"),
            (Icon::Save, "Save"),
            (Icon::Search, "Search"),
            (Icon::Blocks, "Blocks"),
            (Icon::HardDrive, "HardDrive"),
            (Icon::Package, "Package"),
            (Icon::Palette, "Palette"),
            (Icon::Rocket, "Rocket"),
            (Icon::Wrench, "Wrench"),
            (Icon::TriangleAlert, "TriangleAlert"),
            (Icon::CircleCheck, "CircleCheck"),
        ];
        let kit_card = widgets::card(&theme)
            .child(heading(crate::i18n::t(lang, "showcase.kit_title"), &theme))
            .child(caption(
                crate::i18n::t(lang, "showcase.kit_caption"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, "showcase.kbd_hint")),
                    )
                    .child(kbd::badge("Ctrl+K", &theme))
                    .child(kbd::badge("Esc", &theme))
                    .child(kbd::badge("Ctrl+1…6", &theme)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .child(widgets::icon_button(
                        "showcase-icon-search",
                        Icon::Search,
                        crate::i18n::t(lang, "search.menu"),
                        &theme,
                    ))
                    .child(widgets::icon_button(
                        "showcase-icon-bell",
                        Icon::Bell,
                        crate::i18n::t(lang, "title.notifications"),
                        &theme,
                    ))
                    .child(widgets::icon_button(
                        "showcase-icon-settings",
                        Icon::Settings,
                        crate::i18n::t(lang, "title.settings"),
                        &theme,
                    ))
                    .child(widgets::icon_button(
                        "showcase-icon-refresh",
                        Icon::RefreshCw,
                        crate::i18n::t(lang, "common.refresh"),
                        &theme,
                    ))
                    .child(widgets::icon_button(
                        "showcase-icon-copy",
                        Icon::Copy,
                        crate::i18n::t(lang, "context.copy"),
                        &theme,
                    )),
            );

        let icons_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "showcase.icons_title"),
                &theme,
            ))
            .child(caption(
                crate::i18n::t(lang, "showcase.icons_caption"),
                &theme,
            ))
            .child(div().flex().flex_row().flex_wrap().gap(px(8.)).children(
                icon_tiles.into_iter().map(|(icon_value, label)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w(px(126.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(theme.r(8.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.surface)
                        .child(icon(icon_value, 18., theme.accent))
                        .child(div().text_size(px(11.)).text_color(theme.text).child(label))
                }),
            ));

        let accordion_item = |index: usize,
                              title_key: &'static str,
                              subtitle_key: Option<&'static str>,
                              body_key: &'static str| {
            let open = self.showcase_accordion == Some(index);
            let mut item = widgets::card(&theme)
                .child(
                    div()
                        .id(("showcase-accordion", index))
                        .role(Role::Button)
                        .aria_expanded(open)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.showcase_accordion = if this.showcase_accordion == Some(index) {
                                None
                            } else {
                                Some(index)
                            };
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(crate::i18n::t(lang, title_key)),
                                )
                                .when_some(subtitle_key, |style, key| {
                                    style.child(caption(crate::i18n::t(lang, key), &theme))
                                }),
                        )
                        .child(icon(
                            if open {
                                Icon::ChevronDown
                            } else {
                                Icon::ChevronRight
                            },
                            15.,
                            theme.muted,
                        )),
                )
                .when(open, |style| {
                    style.child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, body_key)),
                    )
                });
            let _ = &mut item;
            item
        };
        let accordion_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "showcase.accordion_title"),
                &theme,
            ))
            .child(accordion_item(
                0,
                "showcase.accordion_q1",
                Some("showcase.accordion_q1_sub"),
                "showcase.accordion_a1",
            ))
            .child(accordion_item(
                1,
                "showcase.accordion_q2",
                None,
                "showcase.accordion_a2",
            ));

        let loading_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "showcase.loading_title"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .flex_1()
                            .min_w(px(220.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(Icon::RefreshCw, 14., theme.accent))
                                    .child(
                                        div().text_size(px(12.)).text_color(theme.text).child(
                                            crate::i18n::t(lang, "showcase.loading_spinner"),
                                        ),
                                    ),
                            )
                            .children([1.0_f32, 0.82, 0.92, 0.6].into_iter().enumerate().map(
                                |(index, fraction)| {
                                    div()
                                        .w(relative(fraction))
                                        .h(px(10.))
                                        .rounded(theme.r(5.))
                                        .bg(theme.surface_hover)
                                        .id(("showcase-skeleton", index))
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(6.))
                            .flex_1()
                            .min_w(px(220.))
                            .p(px(16.))
                            .rounded(theme.r(10.))
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.surface)
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child(crate::i18n::t(lang, "showcase.empty_title")),
                            )
                            .child(caption(crate::i18n::t(lang, "showcase.empty_desc"), &theme))
                            .child(
                                widgets::secondary_button(
                                    "showcase-empty-action",
                                    crate::i18n::t(lang, "showcase.try_action"),
                                    &theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.showcase_toast(
                                            ToastKind::Info,
                                            crate::i18n::t(lang, "showcase.toast_info_msg"),
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .flex_1()
                            .min_w(px(220.))
                            .p(px(14.))
                            .rounded(theme.r(10.))
                            .bg(theme.danger_bg())
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.danger)
                                    .child(crate::i18n::t(lang, "showcase.error_title")),
                            )
                            .child(caption(crate::i18n::t(lang, "showcase.error_desc"), &theme))
                            .child(
                                widgets::secondary_button(
                                    "showcase-error-retry",
                                    crate::i18n::t(lang, "showcase.retry"),
                                    &theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.showcase_toast(
                                            ToastKind::Warning,
                                            crate::i18n::t(lang, "showcase.toast_warning_msg"),
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    ),
            );

        let avatar = |initial: &'static str, size: f32, bg: Hsla| {
            div()
                .size(px(size))
                .rounded(theme.r(999.))
                .bg(bg)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(if size > 32. { 13. } else { 11. }))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.on_accent)
                .child(initial)
        };
        let identity_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "showcase.identity_title"),
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(avatar("A", 28., theme.accent))
                    .child(avatar("G", 36., theme.success))
                    .child(avatar("L", 44., theme.accent))
                    .child(widgets::badge(
                        crate::i18n::t(lang, "showcase.badge_accent"),
                        theme.accent,
                        theme.accent_bg(),
                        &theme,
                    ))
                    .child(widgets::badge(
                        crate::i18n::t(lang, "showcase.badge_success"),
                        theme.success,
                        theme.success_bg(),
                        &theme,
                    ))
                    .child(
                        div()
                            .id("showcase-chip-remove")
                            .role(Role::Button)
                            .aria_label(crate::i18n::t(lang, "showcase.chip_removed"))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(theme.r(999.))
                            .bg(theme.warning_bg())
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_toast(
                                    ToastKind::Warning,
                                    crate::i18n::t(lang, "showcase.chip_removed"),
                                    cx,
                                );
                            }))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.warning)
                                    .child(crate::i18n::t(lang, "showcase.badge_warning")),
                            )
                            .child(icon(Icon::X, 11., theme.warning)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(div().flex_1().h(px(1.)).bg(theme.border))
                    .child(caption(
                        crate::i18n::t(lang, "showcase.section_break"),
                        &theme,
                    ))
                    .child(div().flex_1().h(px(1.)).bg(theme.border)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(28.))
                    .child(caption("Left", &theme))
                    .child(div().w(px(1.)).h_full().bg(theme.border))
                    .child(caption("Right", &theme)),
            );

        let nav_card = widgets::card(&theme)
            .child(heading(crate::i18n::t(lang, "showcase.nav_title"), &theme))
            .child(
                div().flex().items_center().gap(px(6.)).children(
                    ["nav.overview", "nav.downloads", "nav.components"]
                        .iter()
                        .enumerate()
                        .flat_map(|(index, key)| {
                            let is_current = index == 2;
                            let mut items = Vec::new();
                            if index > 0 {
                                items.push(
                                    icon(Icon::ChevronRight, 13., theme.muted).into_any_element(),
                                );
                            }
                            items.push(
                                div()
                                    .text_size(px(12.))
                                    .text_color(if is_current { theme.text } else { theme.muted })
                                    .child(crate::i18n::t(lang, key))
                                    .into_any_element(),
                            );
                            items
                        }),
                ),
            )
            .child({
                let current_page = self.showcase_page;
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .children((1..=5_u32).map(|page| {
                        let active = current_page == page;
                        div()
                            .id(("showcase-page", page as usize))
                            .role(Role::Button)
                            .aria_selected(active)
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .rounded(theme.r(6.))
                            .cursor_pointer()
                            .border_1()
                            .border_color(if active { theme.accent } else { theme.border })
                            .bg(if active { theme.accent } else { theme.surface })
                            .text_size(px(12.))
                            .text_color(if active { theme.on_accent } else { theme.text })
                            .child(page.to_string())
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.showcase_page = page;
                                cx.notify();
                            }))
                    }))
            })
            .child(caption(
                crate::i18n::t(lang, "showcase.page_current").replacen(
                    "{}",
                    &self.showcase_page.to_string(),
                    1,
                ),
                &theme,
            ));

        let progress_card = widgets::card(&theme)
            .child(heading(
                crate::i18n::t(lang, "showcase.progress_title"),
                &theme,
            ))
            .child({
                let current_step = self.showcase_step;
                let steps = [
                    "showcase.step_account",
                    "showcase.step_profile",
                    "showcase.step_done",
                ];
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().flex().flex_row().flex_wrap().gap(px(8.)).children(
                        steps.iter().enumerate().map(|(index, key)| {
                            let active = current_step == index;
                            let done = index < current_step;
                            div()
                                .id(("showcase-step", index))
                                .role(Role::Button)
                                .aria_selected(active)
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(theme.r(8.))
                                .cursor_pointer()
                                .border_1()
                                .border_color(if active || done {
                                    theme.accent
                                } else {
                                    theme.border
                                })
                                .bg(if active {
                                    theme.accent
                                } else if done {
                                    theme.accent_bg()
                                } else {
                                    theme.surface
                                })
                                .text_color(if active {
                                    theme.on_accent
                                } else if done {
                                    theme.accent
                                } else {
                                    theme.muted
                                })
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.showcase_step = index;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(if done {
                                            "✓".to_string()
                                        } else {
                                            (index + 1).to_string()
                                        }),
                                )
                                .child(div().text_size(px(12.)).child(crate::i18n::t(lang, key)))
                        }),
                    ))
                    .child(caption(
                        crate::i18n::t(lang, "showcase.step_current").replacen(
                            "{}",
                            &(current_step + 1).to_string(),
                            1,
                        ),
                        &theme,
                    ))
            })
            .child(
                div().flex().flex_col().gap(px(8.)).children(
                    [
                        (
                            "showcase.timeline_created",
                            "showcase.timeline_created_desc",
                            "10:00",
                            theme.success,
                        ),
                        (
                            "showcase.timeline_building",
                            "showcase.timeline_building_desc",
                            "10:05",
                            theme.accent,
                        ),
                        (
                            "showcase.timeline_failed",
                            "showcase.timeline_failed_desc",
                            "10:06",
                            theme.danger,
                        ),
                    ]
                    .into_iter()
                    .map(|(title, desc, time, color)| {
                        div()
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .child(
                                div()
                                    .mt(px(3.))
                                    .size(px(8.))
                                    .rounded(theme.r(999.))
                                    .bg(color),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .flex_1()
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(theme.text)
                                            .child(crate::i18n::t(lang, title)),
                                    )
                                    .child(caption(crate::i18n::t(lang, desc), &theme)),
                            )
                            .child(caption(time, &theme))
                    }),
                ),
            )
            .child({
                let rating = self.showcase_rating;
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "showcase.rating")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .children((1..=5_u8).map(|star| {
                                let active = star <= rating;
                                div()
                                    .id(("showcase-star", star as usize))
                                    .role(Role::Button)
                                    .cursor_pointer()
                                    .text_size(px(18.))
                                    .text_color(if active { theme.warning } else { theme.muted })
                                    .child(if active { "★" } else { "☆" })
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _window, cx| {
                                            this.showcase_rating = star;
                                            cx.notify();
                                        },
                                    ))
                            })),
                    )
            });

        let grid_demo_card = {
            let catalog = [
                ("doc-1", "TERMS.md", "Document", 4_200u64, "Ready"),
                ("doc-2", "SECURITY.md", "Document", 3_800u64, "Ready"),
                (
                    "pkg-1",
                    "tm-gpui-0.1.0.exe",
                    "Installer",
                    14_500_000u64,
                    "Signed",
                ),
                (
                    "pkg-2",
                    "update-manifest.json",
                    "Metadata",
                    1_120u64,
                    "Verified",
                ),
                ("log-1", "runtime-2026-12.log", "Log", 28_400u64, "Active"),
            ];
            let mut rows: Vec<_> = self
                .grid_demo_order
                .iter()
                .filter_map(|id| catalog.iter().copied().find(|row| row.0 == *id))
                .collect();
            let sort_col = self.grid_demo_sort.map(|(k, _)| k);
            let sort_dir = self
                .grid_demo_sort
                .map(|(_, d)| d)
                .unwrap_or(grid_list::SortDirection::None);
            if let Some(col) = sort_col {
                if sort_dir != grid_list::SortDirection::None {
                    rows.sort_by(|a, b| {
                        let ord = match col {
                            "name" => a.1.cmp(b.1),
                            "kind" => a.2.cmp(b.2),
                            "size" => a.3.cmp(&b.3),
                            _ => a.4.cmp(b.4),
                        };
                        if sort_dir == grid_list::SortDirection::Desc {
                            ord.reverse()
                        } else {
                            ord
                        }
                    });
                }
            }
            let dir_for = |key: &'static str| {
                if sort_col == Some(key) {
                    sort_dir
                } else {
                    grid_list::SortDirection::None
                }
            };
            let columns = vec![
                grid_list::GridColumn::new("name", "Name").sortable(dir_for("name")),
                grid_list::GridColumn::new("kind", "Type")
                    .width(100.)
                    .sortable(dir_for("kind")),
                grid_list::GridColumn::new("size", "Size")
                    .width(96.)
                    .sortable(dir_for("size")),
                grid_list::GridColumn::new("status", "Status").width(90.),
            ];
            let items: Vec<grid_list::GridListItem> =
                rows.into_iter()
                    .enumerate()
                    .map(|(row_idx, (id, name, kind, size_b, status))| {
                        let selected = self.grid_demo_selected.contains(id);
                        let id_s: SharedString = id.into();
                        grid_list::GridListItem {
                            id: id_s,
                            drag_label: name.into(),
                            selected,
                            cells: vec![
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(name)
                                    .into_any_element(),
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.muted)
                                    .child(kind)
                                    .into_any_element(),
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.muted)
                                    .child(widgets::format_bytes(size_b))
                                    .into_any_element(),
                                widgets::badge(status, theme.accent, theme.accent_soft(), &theme)
                                    .into_any_element(),
                            ],
                            card: div()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(name),
                                )
                                .child(
                                    div().text_size(px(11.)).text_color(theme.muted).child(
                                        format!("{kind} · {}", widgets::format_bytes(size_b)),
                                    ),
                                )
                                .child(widgets::badge(
                                    status,
                                    theme.accent,
                                    theme.accent_soft(),
                                    &theme,
                                ))
                                .into_any_element(),
                            actions: Some(
                                row_actions::bar(vec![widgets::icon_button(
                                    ("grid-demo-copy", row_idx),
                                    Icon::Copy,
                                    "Copy",
                                    &theme,
                                )
                                .into_any_element()])
                                .into_any_element(),
                            ),
                        }
                    })
                    .collect();
            let mut props = grid_list::GridListProps::new("showcase-grid-list", columns, items);
            props.view_mode = self.grid_demo_mode;
            props.selectable = true;
            props.draggable = true;
            props.grid_columns = 3;

            let entity_mode = cx.entity().clone();
            let entity_sort = cx.entity().clone();
            let entity_all = cx.entity().clone();
            let entity_item = cx.entity().clone();
            let entity_reorder = cx.entity().clone();
            let entity_ctx = cx.entity().clone();
            widgets::card(&theme)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(heading("GridList (List / Grid / DnD / Context Menu)", &theme))
                                .child(caption(
                                    "Drag grip handles to reorder, sort by column, right-click any row/card.",
                                    &theme,
                                )),
                        )
                        .child(view_mode_toggle::render(
                            "showcase-view-toggle",
                            self.grid_demo_mode,
                            &theme,
                            move |mode, _w, cx| {
                                entity_mode.update(cx, |this, cx| {
                                    this.grid_demo_mode = mode;
                                    cx.notify();
                                });
                            },
                        )),
                )
                .child(grid_list::render(
                    props,
                    &theme,
                    grid_list::GridListCallbacks {
                        on_sort: Some(std::rc::Rc::new(move |key, _w, cx| {
                            entity_sort.update(cx, |this, cx| {
                                let next = match this.grid_demo_sort {
                                    Some((cur, d)) if cur == key => d.next(),
                                    _ => grid_list::SortDirection::Asc,
                                };
                                this.grid_demo_sort = if next == grid_list::SortDirection::None {
                                    None
                                } else {
                                    Some((key, next))
                                };
                                cx.notify();
                            });
                        })),
                        on_toggle_all: Some(std::rc::Rc::new(move |select_all, _w, cx| {
                            entity_all.update(cx, |this, cx| {
                                if select_all {
                                    for id in this.grid_demo_order.clone() {
                                        this.grid_demo_selected.insert(id.to_string());
                                    }
                                } else {
                                    this.grid_demo_selected.clear();
                                }
                                cx.notify();
                            });
                        })),
                        on_toggle_item: Some(std::rc::Rc::new(move |id, _w, cx| {
                            entity_item.update(cx, |this, cx| {
                                let key = id.to_string();
                                if !this.grid_demo_selected.remove(&key) {
                                    this.grid_demo_selected.insert(key);
                                }
                                cx.notify();
                            });
                        })),
                        on_reorder: Some(std::rc::Rc::new(move |from, to, _w, cx| {
                            entity_reorder.update(cx, |this, cx| {
                                if grid_list::reorder_by_id(
                                    &mut this.grid_demo_order,
                                    from.as_ref(),
                                    to.as_ref(),
                                    |s| s,
                                ) {
                                    this.grid_demo_sort = None;
                                    cx.notify();
                                }
                            });
                        })),
                        on_context_menu: Some(std::rc::Rc::new(move |id, pos, _w, cx| {
                            entity_ctx.update(cx, |this, cx| {
                                this.context_menu = Some(pos);
                                this.push_toast(
                                    ToastKind::Info,
                                    format!("Context menu: {id}"),
                                );
                                cx.notify();
                            });
                        })),
                    },
                ))
        };

        let tree_demo_card = {
            let entity_sel = cx.entity().clone();
            let entity_exp = cx.entity().clone();
            let entity_move = cx.entity().clone();
            let entity_ctx = cx.entity().clone();
            widgets::card(&theme)
                .child(heading("TreeMenu (Drag & Drop Reorder)", &theme))
                .child(caption(
                    "Expand/collapse folders, click to select, drag grip handles to reorder, right-click for menu.",
                    &theme,
                ))
                .child(tree_menu::render(
                    "showcase-tree-menu",
                    &self.tree_demo_nodes,
                    &self.tree_demo_expanded,
                    self.tree_demo_selected.as_deref(),
                    true,
                    &theme,
                    tree_menu::TreeMenuCallbacks {
                        on_select: Some(std::rc::Rc::new(move |id, _w, cx| {
                            entity_sel.update(cx, |this, cx| {
                                this.tree_demo_selected = Some(id);
                                cx.notify();
                            });
                        })),
                        on_toggle_expand: Some(std::rc::Rc::new(move |id, _w, cx| {
                            entity_exp.update(cx, |this, cx| {
                                if !this.tree_demo_expanded.remove(&id) {
                                    this.tree_demo_expanded.insert(id);
                                }
                                cx.notify();
                            });
                        })),
                        on_move: Some(std::rc::Rc::new(move |from, to, _w, cx| {
                            entity_move.update(cx, |this, cx| {
                                if tree_menu::move_node(&mut this.tree_demo_nodes, &from, &to, false) {
                                    cx.notify();
                                }
                            });
                        })),
                        on_context_menu: Some(std::rc::Rc::new(move |id, pos, _w, cx| {
                            entity_ctx.update(cx, |this, cx| {
                                this.context_menu = Some(pos);
                                this.push_toast(
                                    ToastKind::Info,
                                    format!("Tree menu: {id}"),
                                );
                                cx.notify();
                            });
                        })),
                    },
                ))
        };

        let alerts_demo_card = widgets::card(&theme)
            .child(heading("Alerts & Empty State", &theme))
            .child(alert::banner(
                alert::AlertKind::Info,
                Some("Info".into()),
                "Visual style, accent color and overlay tokens are shared across all components.",
                &theme,
            ))
            .child(alert::banner(
                alert::AlertKind::Success,
                Some("Success".into()),
                "Ed25519 manifest signature verified successfully.",
                &theme,
            ))
            .child(alert::banner(
                alert::AlertKind::Warning,
                Some("Warning".into()),
                "Cache usage is approaching the configured quota.",
                &theme,
            ))
            .child(alert::banner(
                alert::AlertKind::Danger,
                Some("Danger".into()),
                "Could not verify the downloaded package hash.",
                &theme,
            ))
            .child(empty_state::view(
                Icon::Package,
                "No items yet",
                "Reuse empty_state::view across downloads, tasks and notifications.",
                None,
                &theme,
            ));

        let bento_demo_card = widgets::card(&theme)
            .child(heading("BentoGrid", &theme))
            .child(caption(
                "Equal-width card grid with automatic row spacers.",
                &theme,
            ))
            .child(bento_grid::render(
                3,
                vec![
                    widgets::card(&theme)
                        .child(heading("6 Visual Styles", &theme))
                        .child(caption(
                            "Minimal, Glass, Metro, Elevated, Soft, Contrast.",
                            &theme,
                        ))
                        .into_any_element(),
                    widgets::card(&theme)
                        .child(heading("20 Tailwind Colors", &theme))
                        .child(caption(
                            "Red through Rose plus Slate, Zinc and Stone.",
                            &theme,
                        ))
                        .into_any_element(),
                    widgets::card(&theme)
                        .child(heading("Overlay Tokens", &theme))
                        .child(caption(
                            "Sticky header, scrollable body and sticky footer.",
                            &theme,
                        ))
                        .into_any_element(),
                ],
            ));

        let select_options = vec![
            select::SelectOption::new("overview", "Overview"),
            select::SelectOption::new("downloads", "Downloads"),
            select::SelectOption::new("updates", "Updates"),
            select::SelectOption::new("resources", "Resources"),
            select::SelectOption::new("settings", "Settings"),
            select::SelectOption::new("components", "Components"),
        ];
        let selected_option_label = select_options
            .get(self.showcase_select_index)
            .map(|option| option.label.clone());
        let entity_select_toggle = cx.entity().clone();
        let entity_select_pick = cx.entity().clone();
        let entity_date_prev = cx.entity().clone();
        let entity_date_next = cx.entity().clone();
        let entity_date_pick = cx.entity().clone();
        let entity_color_pick = cx.entity().clone();
        let month_names = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let month_index = self.showcase_date_month.saturating_sub(1).min(11) as usize;
        let month_label = format!("{} {}", month_names[month_index], self.showcase_date_year);
        let color_presets = [
            color_picker::ColorPreset {
                name: "Accent",
                color: theme.accent,
            },
            color_picker::ColorPreset {
                name: "Success",
                color: theme.success,
            },
            color_picker::ColorPreset {
                name: "Warning",
                color: theme.warning,
            },
            color_picker::ColorPreset {
                name: "Danger",
                color: theme.danger,
            },
            color_picker::ColorPreset {
                name: "Indigo",
                color: gpui::hsla(235. / 360., 0.56, 0.62, 1.),
            },
            color_picker::ColorPreset {
                name: "Emerald",
                color: gpui::hsla(152. / 360., 0.55, 0.46, 1.),
            },
            color_picker::ColorPreset {
                name: "Amber",
                color: gpui::hsla(38. / 360., 0.9, 0.55, 1.),
            },
            color_picker::ColorPreset {
                name: "Rose",
                color: gpui::hsla(345. / 360., 0.72, 0.58, 1.),
            },
        ];
        let advanced_forms_card = widgets::card(&theme)
            .child(heading("Select, DatePicker, ColorPicker", &theme))
            .child(caption(
                "Controlled form components with hover, selected and focus states.",
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(16.))
                    .items_start()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .w(px(220.))
                            .child(caption("Select / Combobox", &theme))
                            .child(select::render(
                                "showcase-select",
                                selected_option_label,
                                "Choose a screen",
                                self.showcase_select_open,
                                &select_options,
                                &theme,
                                move |_ev, _w, cx| {
                                    entity_select_toggle.update(cx, |this, cx| {
                                        this.showcase_select_open = !this.showcase_select_open;
                                        cx.notify();
                                    });
                                },
                                std::rc::Rc::new(move |id, _ev, _w, cx| {
                                    let index = match id.as_ref() {
                                        "overview" => 0,
                                        "downloads" => 1,
                                        "updates" => 2,
                                        "resources" => 3,
                                        "settings" => 4,
                                        "components" => 5,
                                        _ => 0,
                                    };
                                    entity_select_pick.update(cx, |this, cx| {
                                        this.showcase_select_index = index;
                                        this.showcase_select_open = false;
                                        cx.notify();
                                    });
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(caption("DatePicker", &theme))
                            .child(date_picker::render(
                                month_label,
                                self.showcase_date_year,
                                self.showcase_date_month,
                                self.showcase_date_day,
                                &theme,
                                move |_ev, _w, cx| {
                                    entity_date_prev.update(cx, |this, cx| {
                                        if this.showcase_date_month <= 1 {
                                            this.showcase_date_month = 12;
                                            this.showcase_date_year -= 1;
                                        } else {
                                            this.showcase_date_month -= 1;
                                        }
                                        this.showcase_date_day = None;
                                        cx.notify();
                                    });
                                },
                                move |_ev, _w, cx| {
                                    entity_date_next.update(cx, |this, cx| {
                                        if this.showcase_date_month >= 12 {
                                            this.showcase_date_month = 1;
                                            this.showcase_date_year += 1;
                                        } else {
                                            this.showcase_date_month += 1;
                                        }
                                        this.showcase_date_day = None;
                                        cx.notify();
                                    });
                                },
                                std::rc::Rc::new(move |day, _ev, _w, cx| {
                                    entity_date_pick.update(cx, |this, cx| {
                                        this.showcase_date_day = Some(day);
                                        cx.notify();
                                    });
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .flex_1()
                            .min_w(px(220.))
                            .child(caption("ColorPicker", &theme))
                            .child(color_picker::render(
                                &color_presets,
                                self.showcase_color_index,
                                &theme,
                                std::rc::Rc::new(move |index, _ev, _w, cx| {
                                    entity_color_pick.update(cx, |this, cx| {
                                        this.showcase_color_index = index;
                                        cx.notify();
                                    });
                                }),
                            )),
                    ),
            );
        let file_items = vec![
            file_preview::FilePreviewItem::new(
                "README.md",
                "Document",
                "# TM System Manager\n\nDesktop shell built on GPUI.",
            ),
            file_preview::FilePreviewItem::new(
                "settings.json",
                "Config",
                "{\n  \"theme\": \"dark\",\n  \"language\": \"vi\"\n}",
            ),
            file_preview::FilePreviewItem::new(
                "release-notes.txt",
                "Text",
                "v0.1.0 - initial desktop build",
            ),
        ];
        let entity_file_pick = cx.entity().clone();
        let advanced_data_card = widgets::card(&theme)
            .child(heading("CodeBlock & FilePreview", &theme))
            .child(caption(
                "Read-only code viewer with copy action and a selectable file preview.",
                &theme,
            ))
            .child(code_block::render(
                "sample.rs",
                "Rust",
                "fn main() {\n    let items = vec![1, 2, 3];\n    println!(\"items: {:?}\", items);\n}",
                &theme,
            ))
            .child(file_preview::render(
                &file_items,
                self.showcase_file_index,
                &theme,
                std::rc::Rc::new(move |index, _ev, _w, cx| {
                    entity_file_pick.update(cx, |this, cx| {
                        this.showcase_file_index = index;
                        cx.notify();
                    });
                }),
            ));
        let advanced_feedback_card = widgets::card(&theme)
            .child(heading("ProgressRing", &theme))
            .child(caption(
                "Circular progress drawn with GPUI canvas for compact status tiles.",
                &theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(18.))
                    .child(progress_ring::render(
                        0.32,
                        72.,
                        theme.success,
                        progress_ring::percent_label(0.32),
                    ))
                    .child(progress_ring::render(
                        0.72,
                        88.,
                        theme.accent,
                        progress_ring::percent_label(0.72),
                    ))
                    .child(progress_ring::render(
                        0.91,
                        72.,
                        theme.warning,
                        progress_ring::percent_label(0.91),
                    )),
            );
        let carousel_slides = vec![
            carousel::CarouselSlide::new(
                "Unified desktop shell",
                "One GPUI window with sidebar, titlebar, status bar and overlays.",
            ),
            carousel::CarouselSlide::new(
                "Shared component library",
                "Buttons, forms, data views, feedback states and overlays.",
            ),
            carousel::CarouselSlide::new(
                "Safe by default",
                "Sensitive actions ask for confirmation before running.",
            ),
        ];
        let entity_carousel = cx.entity().clone();
        let advanced_overlays_card = widgets::card(&theme)
            .child(heading("Carousel", &theme))
            .child(caption(
                "Controlled slides with previous/next buttons and dot navigation.",
                &theme,
            ))
            .child(carousel::render(
                &carousel_slides,
                self.showcase_carousel_index,
                &theme,
                std::rc::Rc::new(move |index, _ev, _w, cx| {
                    entity_carousel.update(cx, |this, cx| {
                        this.showcase_carousel_index = index;
                        cx.notify();
                    });
                }),
            ));

        let page = self.component_page;
        let body = match page {
            ComponentPage::Actions => div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(buttons_card)
                .child(kit_card)
                .child(badges_card)
                .child(identity_card)
                .child(icons_card),
            ComponentPage::Forms => div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(input_card)
                .child(form_fields_card)
                .child(file_dialogs_card)
                .child(advanced_forms_card),
            ComponentPage::Data => div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(grid_demo_card)
                .child(tree_demo_card)
                .child(bento_demo_card)
                .child(cards_card)
                .child(advanced_data_card),
            ComponentPage::Feedback => div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(alerts_demo_card)
                .child(progress_card)
                .child(advanced_feedback_card)
                .child(loading_card)
                .child(state_card),
            ComponentPage::Overlays => div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(overlays_card)
                .child(advanced_overlays_card)
                .child(accordion_card)
                .child(nav_card),
        };
        let home_ent = cx.entity().clone();
        base_page::render(
            base_page::BasePageProps::new(crate::i18n::t(lang, page.label_key()))
                .breadcrumbs(vec![
                    breadcrumb::BreadcrumbItem::link(
                        crate::i18n::t(lang, "nav.group.components"),
                        move |_ev, _w, cx| {
                            home_ent.update(cx, |this, cx| {
                                this.go_to_component(ComponentPage::Actions, cx);
                            });
                        },
                    ),
                    breadcrumb::BreadcrumbItem::label(crate::i18n::t(lang, page.label_key())),
                ])
                .subtitle(crate::i18n::t(lang, page.desc_key())),
            &theme,
            body,
        )
    }

    fn slideover_body(
        &mut self,
        kind: SlideoverKind,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match kind {
            SlideoverKind::Storage => self.storage_slideover_body(theme, cx),
            SlideoverKind::Demo => self.demo_slideover_body(theme),
            SlideoverKind::Notifications => self.notifications_slideover_body(theme, cx),
            SlideoverKind::Account => self.account_slideover_body(theme, cx),
            SlideoverKind::Settings => {
                let lang = self.settings.language;
                div()
                    .w_full()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(caption(
                        crate::i18n::t(lang, "settings.save_caption"),
                        theme,
                    ))
                    .child(self.settings_screen(theme, cx))
                    .into_any_element()
            }
            SlideoverKind::YtDlpTools => self.ytdlp_tools_slideover_body(theme, cx),
            SlideoverKind::YtDlpHistory => self.ytdlp_history_slideover_body(theme, cx),
            SlideoverKind::AppManagerConfig => self.app_manager_config_slideover_body(theme, cx),
            SlideoverKind::AppManagerProcesses => {
                self.app_manager_processes_slideover_body(theme, cx)
            }
            SlideoverKind::AppManagerHistory => {
                self.app_manager_history_slideover_body(theme, cx)
            }
            SlideoverKind::DataManagerConfig => self.data_manager_config_slideover_body(theme, cx),
            SlideoverKind::WindowsCareConfig => self.windows_care_config_slideover_body(theme),
            SlideoverKind::WindowsCareHistory => self.windows_care_history_slideover_body(theme),
            SlideoverKind::LicenseCenterConfig => self.license_center_config_slideover_body(theme, cx),
        }
    }

    fn info_kv_card(label: SharedString, value: SharedString, theme: &Theme) -> AnyElement {
        widgets::card(theme)
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(12.))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(label),
            )
            .child(div().text_size(px(11.)).text_color(theme.text).child(value))
            .into_any_element()
    }

    fn app_manager_processes_slideover_body(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().w_full().flex().flex_col().gap(px(10.));

        let running_runs: Vec<_> = self
            .app_mgr_runs
            .iter()
            .rev()
            .filter(|r| matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running))
            .collect();

        if running_runs.is_empty() {
            body = body.child(
                widgets::card(&theme).p(px(14.)).child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child("Không có tiến trình nào đang chạy."),
                ),
            );
            return body.into_any_element();
        }

        for r in running_runs {
            let (ic, color, label) = match &r.status {
                crate::modules::app_manager::ProcessRunStatus::Running => match r.kind {
                    crate::modules::app_manager::ProcessRunKind::Dev => {
                        (Icon::Rocket, theme.accent, crate::i18n::t(lang, "app_mgr.running_dev"))
                    }
                    crate::modules::app_manager::ProcessRunKind::Prod => (
                        Icon::ShieldCheck,
                        theme.success,
                        crate::i18n::t(lang, "app_mgr.running_prod"),
                    ),
                    crate::modules::app_manager::ProcessRunKind::BuildDeploy => (
                        Icon::Package,
                        theme.warning,
                        crate::i18n::t(lang, "app_mgr.building_deploy"),
                    ),
                },
                crate::modules::app_manager::ProcessRunStatus::Success => (
                    Icon::CircleCheck,
                    theme.success,
                    "Success",
                ),
                crate::modules::app_manager::ProcessRunStatus::Error(_) => (
                    Icon::CircleX,
                    theme.danger,
                    "Error",
                ),
            };
            let lp = r.log_path.clone();
            let lt = format!("{} ({})", r.app_name, r.kind.label());
            let log_btn = widgets::icon_button(
                format!("am-sl-log-{}", r.id),
                Icon::FileText,
                crate::i18n::t(lang, "app_mgr.open_log"),
                &theme,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, _cx| {
                let shell = crate::services::shell::resolve_shell(
                    &this.settings.preferred_shell,
                    &this.detected_shells,
                );
                crate::services::shell::open_log_tail_window(shell.as_ref(), &lp, &lt);
            }));

            let stop_btn_opt = if matches!(
                r.status,
                crate::modules::app_manager::ProcessRunStatus::Running
            ) {
                r.pid.map(|pid| {
                    let run_id = r.id;
                    widgets::icon_button(
                        format!("am-sl-stop-{}", r.id),
                        Icon::CircleX,
                        crate::i18n::t(lang, "app_mgr.stop_proc"),
                        &theme,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        let res = crate::modules::app_manager::kill_process_tree(pid);
                        if let Some(rec) = this.app_mgr_runs.iter_mut().find(|x| x.id == run_id) {
                            rec.finished_at =
                                Some(crate::modules::license_center::utc_now_iso8601());
                            rec.pid = None;
                            rec.status = crate::modules::app_manager::ProcessRunStatus::Success;
                        }
                        if let Some(p) = &this.paths {
                            crate::modules::app_manager::save_running_procs(
                                &p.data,
                                &this.app_mgr_runs,
                            );
                        }
                        match res {
                            Ok(()) => this.showcase_toast(
                                ToastKind::Info,
                                crate::i18n::t(this.settings.language, "app_mgr.stopped")
                                    .replace("{}", &pid.to_string()),
                                cx,
                            ),
                            Err(err) => this.showcase_toast(ToastKind::Danger, err, cx),
                        }
                        cx.notify();
                    }))
                })
            } else {
                None
            };

            let child_details = if matches!(
                r.status,
                crate::modules::app_manager::ProcessRunStatus::Running
            ) {
                r.pid
                    .map(crate::modules::app_manager::query_process_tree_details)
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let meta_line = match r.pid {
                Some(pid) => {
                    let ram_total: u64 = child_details.iter().map(|d| d.memory_bytes).sum();
                    let ram = if ram_total > 0 {
                        format!(
                            " · RAM {}",
                            crate::modules::windows_care::format_bytes(ram_total, false)
                        )
                    } else {
                        String::new()
                    };
                    format!("{} · PID {pid}{ram} · {}", r.kind.label(), r.started_at)
                }
                None => format!("{} · {}", r.kind.label(), r.started_at),
            };

            let mut card = widgets::card(&theme)
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(icon(ic, 14.0, color))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(r.app_name.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(color)
                                .child(label),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(theme.muted)
                        .child(meta_line),
                );
            if !child_details.is_empty() {
                let mut tree = div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .p(px(6.))
                    .bg(theme.bg_alt)
                    .rounded(theme.r(6.));
                for ch in &child_details {
                    tree = tree.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.))
                            .text_color(theme.muted)
                            .child(format!("{} (PID {})", ch.name, ch.pid))
                            .child(crate::modules::windows_care::format_bytes(
                                ch.memory_bytes,
                                false,
                            )),
                    );
                }
                card = card.child(tree);
            }
            let open_browser_opt = if matches!(
                r.status,
                crate::modules::app_manager::ProcessRunStatus::Running
            ) {
                let dev_port = self
                    .app_mgr_deploy_configs
                    .get(&r.app_key)
                    .and_then(|c| c.dev_port)
                    .or_else(|| {
                        self.app_mgr_projects
                            .iter()
                            .find(|p| p.path.display().to_string() == r.app_key)
                            .and_then(|p| crate::modules::app_manager::suggested_dev_port(&p.stacks))
                    });
                let port = match r.kind {
                    crate::modules::app_manager::ProcessRunKind::Dev => dev_port,
                    crate::modules::app_manager::ProcessRunKind::Prod => {
                        crate::modules::app_manager::effective_prod_port(
                            dev_port,
                            self.app_mgr_ws.prod_port_offset,
                        )
                    }
                    crate::modules::app_manager::ProcessRunKind::BuildDeploy => None,
                };
                port.map(|p| {
                    widgets::icon_button(
                        format!("am-sl-open-{}", r.id),
                        Icon::Globe,
                        format!("Mở http://localhost:{p}"),
                        &theme,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        if let Err(err) = crate::modules::app_manager::open_localhost_port(p) {
                            this.showcase_toast(ToastKind::Danger, err, cx);
                        }
                        cx.notify();
                    }))
                })
            } else {
                None
            };

            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .when_some(open_browser_opt, |d, b| d.child(b))
                    .when_some(stop_btn_opt, |d, b| d.child(b))
                    .child(log_btn),
            );
            body = body.child(card);
        }

        body.into_any_element()
    }

    fn app_manager_history_slideover_body(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut body = div().w_full().flex().flex_col().gap(px(10.));

        let finished: Vec<_> = self
            .app_mgr_runs
            .iter()
            .rev()
            .filter(|r| !matches!(r.status, crate::modules::app_manager::ProcessRunStatus::Running))
            .collect();

        if finished.is_empty() {
            body = body.child(
                widgets::card(&theme).p(px(14.)).child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child("Chưa có lịch sử tiến trình."),
                ),
            );
            return body.into_any_element();
        }

        for r in finished {
            let (ic, color, label) = match &r.status {
                crate::modules::app_manager::ProcessRunStatus::Success => {
                    (Icon::CircleCheck, theme.success, "Success")
                }
                crate::modules::app_manager::ProcessRunStatus::Error(_) => {
                    (Icon::CircleX, theme.danger, "Error")
                }
                crate::modules::app_manager::ProcessRunStatus::Running => continue,
            };
            let lp = r.log_path.clone();
            let lt = format!("{} ({})", r.app_name, r.kind.label());
            let log_btn = widgets::icon_button(
                format!("am-h-log-{}", r.id),
                Icon::FileText,
                crate::i18n::t(lang, "app_mgr.open_log"),
                &theme,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, _cx| {
                let shell = crate::services::shell::resolve_shell(
                    &this.settings.preferred_shell,
                    &this.detected_shells,
                );
                crate::services::shell::open_log_tail_window(shell.as_ref(), &lp, &lt);
            }));

            body = body.child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(icon(ic, 14.0, color))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(r.app_name.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(color)
                                    .child(label),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted)
                            .child(format!("{} · {}", r.kind.label(), r.started_at)),
                    )
                    .child(log_btn),
            );
        }

        body.into_any_element()
    }

    fn app_manager_config_slideover_body(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let snap = &self.app_manager;
        let reg = snap
            .registry_file
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "—".to_string());
        let set = snap
            .settings_file
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "—".to_string());

        let policy_label = snap
            .settings
            .as_ref()
            .map(|s| crate::modules::app_manager::port_conflict_label(s.ports.conflict_behavior))
            .unwrap_or("NextFree");
        let has_settings = snap.settings.is_some();

        let toggle_policy_btn = widgets::icon_button(
            "app-mgr-toggle-policy",
            Icon::RefreshCw,
            crate::i18n::t(lang, "app_mgr.port_conflict_toggle"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            let mut settings = match this.app_manager.settings.clone() {
                Some(s) => s,
                None => match crate::modules::app_manager::default_native_settings() {
                    Ok(s) => s,
                    Err(err) => {
                        this.showcase_toast(ToastKind::Danger, err, cx);
                        return;
                    }
                },
            };
            settings.ports.conflict_behavior =
                crate::modules::app_manager::toggle_port_conflict(settings.ports.conflict_behavior);
            this.app_manager.settings = Some(settings);
            cx.notify();
        }));

        let save_settings_btn = widgets::icon_button(
            "app-mgr-save-settings",
            Icon::Save,
            crate::i18n::t(lang, "app_mgr.save_settings"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            let settings = match this.app_manager.settings.clone() {
                Some(s) => s,
                None => match crate::modules::app_manager::default_native_settings() {
                    Ok(s) => s,
                    Err(err) => {
                        this.showcase_toast(ToastKind::Danger, err, cx);
                        return;
                    }
                },
            };
            match crate::modules::app_manager::save_native_settings(&settings) {
                Ok(path) => {
                    this.app_manager.settings = Some(settings);
                    this.app_manager.settings_file = Some(path);
                    this.showcase_toast(
                        ToastKind::Success,
                        crate::i18n::t(this.settings.language, "app_mgr.settings_saved"),
                        cx,
                    );
                }
                Err(err) => {
                    this.showcase_toast(ToastKind::Danger, err, cx);
                }
            }
            cx.notify();
        }));

        let mut policy_card = widgets::card(&theme)
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, "app_mgr.port_conflict")),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.accent)
                            .child(policy_label),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(toggle_policy_btn)
                    .child(save_settings_btn),
            );
        if !has_settings {
            policy_card = policy_card.child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "app_mgr.no_settings")),
            );
        }

        let ws_root_text = if self.app_mgr_ws.workspace_root.is_empty() {
            "—".to_string()
        } else {
            self.app_mgr_ws.workspace_root.clone()
        };
        let prod_root_text = if self.app_mgr_ws.default_prod_root.is_empty() {
            "—".to_string()
        } else {
            self.app_mgr_ws.default_prod_root.clone()
        };

        let pick_ws_btn = widgets::icon_button(
            "app-mgr-pick-ws-root",
            Icon::FolderOpen,
            crate::i18n::t(lang, "app_mgr.pick_folder"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(crate::i18n::t(this.settings.language, "app_mgr.ws_root").into()),
            });
            cx.spawn(async move |this, cx| {
                let Ok(Ok(Some(paths))) = receiver.await else {
                    return;
                };
                let Some(dir) = paths.into_iter().next() else {
                    return;
                };
                let dir_clone = dir.clone();
                let projects = cx
                    .background_executor()
                    .spawn(async move {
                        crate::modules::app_manager::discover_workspace(&dir_clone)
                            .unwrap_or_default()
                    })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.app_mgr_ws.workspace_root = dir.display().to_string();
                    if let Some(p) = &view.paths {
                        let _ = view.app_mgr_ws.save(&p.data);
                    }
                    view.app_mgr_projects = projects;
                    cx.notify();
                });
            })
            .detach();
        }));

        let pick_prod_btn = widgets::icon_button(
            "app-mgr-pick-prod-root",
            Icon::FolderOpen,
            crate::i18n::t(lang, "app_mgr.pick_folder"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(crate::i18n::t(this.settings.language, "app_mgr.prod_root").into()),
            });
            cx.spawn(async move |this, cx| {
                let Ok(Ok(Some(paths))) = receiver.await else {
                    return;
                };
                let Some(dir) = paths.into_iter().next() else {
                    return;
                };
                let _ = this.update(cx, |view, cx| {
                    view.app_mgr_ws.default_prod_root = dir.display().to_string();
                    if let Some(p) = &view.paths {
                        let _ = view.app_mgr_ws.save(&p.data);
                    }
                    cx.notify();
                });
            })
            .detach();
        }));

        let roots_card = widgets::card(&theme)
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child(crate::i18n::t(lang, "app_mgr.ws_root")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text)
                                    .child(ws_root_text),
                            ),
                    )
                    .child(pick_ws_btn),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child(crate::i18n::t(lang, "app_mgr.prod_root")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text)
                                    .child(prod_root_text),
                            ),
                    )
                    .child(pick_prod_btn),
            );

        let hide_label = crate::i18n::t(lang, "app_mgr.hide_cmd");
        let hide_toggle = widgets::checkbox(
            "app-mgr-hide-cmd",
            self.app_mgr_ws.hide_cmd,
            false,
            hide_label,
            &theme,
        )
        .label(hide_label)
        .on_click(cx.listener(|this, checked: &bool, _window, cx| {
            this.app_mgr_ws.hide_cmd = *checked;
            if let Some(p) = &this.paths {
                let _ = this.app_mgr_ws.save(&p.data);
            }
            cx.notify();
        }));

        let mut offset_pills = div().flex().items_center().gap(px(6.));
        for off in [100u16, 1000u16, 2000u16] {
            let active = self.app_mgr_ws.prod_port_offset == off;
            offset_pills = offset_pills.child(
                div()
                    .id(format!("am-port-off-{off}"))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(theme.r(6.))
                    .bg(if active { theme.accent } else { theme.bg_alt })
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { theme.text } else { theme.muted })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.app_mgr_ws.prod_port_offset = off;
                        if let Some(p) = &this.paths {
                            let _ = this.app_mgr_ws.save(&p.data);
                        }
                        cx.notify();
                    }))
                    .child(format!("+{off} ({})", 3000u16 + off)),
            );
        }

        let exec_card = widgets::card(&theme)
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(12.))
            .child(hide_toggle)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, "app_mgr.prod_port_offset")),
                    )
                    .child(offset_pills),
            );

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(roots_card)
            .child(exec_card)
            .child(policy_card)
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "app_mgr.registry_path").into(),
                reg.into(),
                &theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "app_mgr.settings_path").into(),
                set.into(),
                &theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "info.schema").into(),
                format!("v{}", snap.schema_version).into(),
                &theme,
            ))
            .into_any_element()
    }

    fn app_mgr_port_modal_view(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let Some((app_key, app_name, app_cfg)) = self.app_mgr_port_modal.clone() else {
            return div().into_any_element();
        };
        let offset = self.app_mgr_ws.prod_port_offset;
        let preview_prod = self
            .app_mgr_port_input
            .read(cx)
            .content()
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|&p| p > 0)
            .map(|p| format!("Prod :{} (offset +{offset})", p.saturating_add(offset)))
            .unwrap_or_else(|| format!("Prod offset: +{offset}"));

        let cancel_btn = widgets::secondary_button(
            "am-port-cancel",
            crate::i18n::t(lang, "data_mgr.add_modal_close"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.app_mgr_port_modal = None;
            cx.notify();
        }));

        let save_btn = widgets::icon_button(
            "am-port-save",
            Icon::Save,
            crate::i18n::t(lang, "app_mgr.save_settings"),
            &theme,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            let raw = this.app_mgr_port_input.read(cx).content().trim().to_string();
            let Ok(port) = raw.parse::<u16>() else {
                this.showcase_toast(
                    ToastKind::Danger,
                    crate::i18n::t(this.settings.language, "app_mgr.port_invalid"),
                    cx,
                );
                return;
            };
            if port == 0 {
                this.showcase_toast(
                    ToastKind::Danger,
                    crate::i18n::t(this.settings.language, "app_mgr.port_invalid"),
                    cx,
                );
                return;
            }
            let mut next = app_cfg.clone();
            next.dev_port = Some(port);
            this.app_mgr_deploy_configs.insert(app_key.clone(), next);
            if let Some(p) = &this.paths {
                let _ = crate::modules::app_manager::save_deploy_configs(
                    &p.data,
                    &this.app_mgr_deploy_configs,
                );
            }
            let prod_port = port.saturating_add(this.app_mgr_ws.prod_port_offset);
            this.app_mgr_port_modal = None;
            this.showcase_toast(
                ToastKind::Success,
                crate::i18n::t(this.settings.language, "app_mgr.port_saved")
                    .replacen("{}", &port.to_string(), 1)
                    .replacen("{}", &prod_port.to_string(), 1),
                cx,
            );
            cx.notify();
        }));

        let minus_btn = widgets::icon_button("am-port-dec", Icon::Minus, "-1", &theme).on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| {
                let cur = this
                    .app_mgr_port_input
                    .read(cx)
                    .content()
                    .trim()
                    .parse::<u16>()
                    .unwrap_or(3000);
                let next = cur.saturating_sub(1).max(1);
                this.app_mgr_port_input
                    .update(cx, |i, cx| i.set_content(&next.to_string(), window, cx));
                cx.notify();
            }),
        );
        let plus_btn = widgets::icon_button("am-port-inc", Icon::Plus, "+1", &theme).on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| {
                let cur = this
                    .app_mgr_port_input
                    .read(cx)
                    .content()
                    .trim()
                    .parse::<u16>()
                    .unwrap_or(3000);
                let next = cur.saturating_add(1);
                this.app_mgr_port_input
                    .update(cx, |i, cx| i.set_content(&next.to_string(), window, cx));
                cx.notify();
            }),
        );

        let card = div()
            .id("am-port-modal-card")
            .w(px(380.))
            .max_w_full()
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .rounded(theme.r(12.))
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(
                                crate::i18n::t(lang, "app_mgr.port_modal_title")
                                    .replace("{}", &app_name),
                            ),
                    )
                    .child(
                        widgets::icon_button("am-port-x", Icon::X, "Close", &theme).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.app_mgr_port_modal = None;
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(minus_btn)
                    .child(div().flex_1().child(self.app_mgr_port_input.clone()))
                    .child(plus_btn),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(preview_prod),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(cancel_btn)
                    .child(save_btn),
            );

        deferred(
            div()
                .id("am-port-modal-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::hsla(0., 0., 0., 0.55))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                        this.app_mgr_port_modal = None;
                        cx.notify();
                    }),
                )
                .child(card),
        )
        .with_priority(900)
        .into_any_element()
    }

    fn dm_restore_picker_modal(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let Some((mp, target_env)) = self.dm_restore_target.clone() else {
            return div().into_any_element();
        };
        let mongo_root = self.dm_backup.effective_root();
        let backups = crate::modules::data_manager::list_mongo_backups(
            &mongo_root,
            &mp.project_name,
            self.dm_restore_source,
        );

        let mut source_pills = div().flex().items_center().gap(px(6.));
        for env in ["Atlas", "Local"] {
            let active = self.dm_restore_source == env;
            source_pills = source_pills.child(
                div()
                    .id(format!("dm-rsrc-{env}"))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(theme.r(6.))
                    .bg(if active { theme.accent } else { theme.bg_alt })
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { theme.text } else { theme.muted })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.dm_restore_source = env;
                        cx.notify();
                    }))
                    .child(format!("Source: {env}")),
            );
        }

        let mut list = div()
            .id("dm-restore-list")
            .flex()
            .flex_col()
            .gap(px(6.))
            .max_h(px(320.))
            .overflow_y_scroll();
        if backups.is_empty() {
            list = list.child(
                div()
                    .p(px(12.))
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "data_mgr.mongo_restore_empty")),
            );
        } else {
            for b in backups {
                let db_dir_name = if self.dm_restore_source == "Atlas" {
                    mp.atlas_db.clone()
                } else {
                    mp.local_db.clone()
                };
                let candidate = b.path.join(&db_dir_name);
                let backup_folder = if candidate.is_dir() {
                    candidate
                } else {
                    b.path.clone()
                };
                let mp_click = mp.clone();
                let size_str = crate::modules::windows_care::format_bytes(b.size_bytes, false);
                let label = b.label.clone();
                list = list.child(
                    div()
                        .id(format!("dm-rpick-{}", b.label))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(theme.r(6.))
                        .bg(theme.bg_alt)
                        .hover(|s| s.border_1().border_color(theme.accent))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.dm_restore_target = None;
                            if target_env == "Atlas" {
                                this.dm_pending_atlas_restore =
                                    Some((mp_click.clone(), backup_folder.clone()));
                                let body = format!(
                                    "Project: {}\nTarget DB: {}\nBackup: {}",
                                    mp_click.project_name, mp_click.atlas_db, label
                                );
                                this.open_confirm_dialog(
                                    DialogKind::ConfirmMongoRestoreAtlas,
                                    "data_mgr.mongo_restore_atlas_title",
                                    body,
                                    "data_mgr.mongo_restore_atlas_confirm",
                                    true,
                                    cx,
                                );
                            } else {
                                if this.dm_mongo_tools.mongorestore.is_none() {
                                    this.showcase_toast(
                                        ToastKind::Danger,
                                        crate::i18n::t(
                                            this.settings.language,
                                            "data_mgr.mongo_tools_missing",
                                        ),
                                        cx,
                                    );
                                    cx.notify();
                                    return;
                                }
                                let body = format!(
                                    "{} (Local: {})\n\n{}",
                                    mp_click.project_name,
                                    mp_click.local_db,
                                    crate::i18n::t(
                                        this.settings.language,
                                        "dialog.dm_restore_local.body",
                                    )
                                );
                                this.dm_pending_local_restore =
                                    Some((mp_click.clone(), backup_folder.clone()));
                                this.open_confirm_dialog(
                                    DialogKind::ConfirmMongoRestoreLocal,
                                    "dialog.dm_restore_local.title",
                                    body,
                                    "dialog.dm_restore_local.confirm",
                                    true,
                                    cx,
                                );
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(b.label),
                        )
                        .child(div().text_size(px(11.)).text_color(theme.muted).child(size_str)),
                );
            }
        }

        let card = div()
            .id("dm-restore-picker-card")
            .w(px(460.))
            .max_w_full()
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .rounded(theme.r(12.))
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if target_env == "Atlas" {
                                theme.warning
                            } else {
                                theme.text
                            })
                            .child(
                                crate::i18n::t(lang, "data_mgr.mongo_restore_heading")
                                    .replace("{}", &format!("{} -> {target_env}", mp.project_name)),
                            ),
                    )
                    .child(
                        widgets::icon_button("dm-rpick-x", Icon::X, "Close", &theme).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.dm_restore_target = None;
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(source_pills)
            .child(list);

        deferred(
            div()
                .id("dm-restore-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::hsla(0., 0., 0., 0.55))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                        this.dm_restore_target = None;
                        cx.notify();
                    }),
                )
                .child(card),
        )
        .with_priority(900)
        .into_any_element()
    }

    fn dm_add_connection_modal(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;

        let mut provider_pills = div().flex().flex_wrap().items_center().gap(px(6.));
        for p_opt in crate::modules::data_manager::EXTERNAL_PROVIDERS {
            let active = self.dm_new_provider == p_opt;
            provider_pills = provider_pills.child(
                div()
                    .id(format!("dm-prov-pill-{}", p_opt.as_str()))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(theme.r(6.))
                    .bg(if active { theme.accent } else { theme.bg_alt })
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { theme.text } else { theme.muted })
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        let (def_name, def_endpoint) = p_opt.default_local_fields();
                        this.dm_new_provider = p_opt;
                        this.dm_name_input
                            .update(cx, |i, cx| i.set_content(def_name, window, cx));
                        this.dm_endpoint_input
                            .update(cx, |i, cx| i.set_content(def_endpoint, window, cx));
                        cx.notify();
                    }))
                    .child(p_opt.display_name()),
            );
        }

        let is_mongo = self.dm_new_provider == crate::modules::data_manager::ProviderId::Mongodb;
        let mut env_pills = div().flex().flex_wrap().items_center().gap(px(6.));
        for env_opt in crate::modules::data_manager::ALL_ENVIRONMENTS {
            let active = self.dm_new_env == env_opt;
            env_pills = env_pills.child(
                div()
                    .id(format!("dm-env-pill-{}", env_opt.label()))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(theme.r(6.))
                    .bg(if active { theme.accent } else { theme.bg_alt })
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { theme.text } else { theme.muted })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.dm_new_env = env_opt;
                        cx.notify();
                    }))
                    .child(env_opt.label()),
            );
        }

        let cancel_btn = widgets::secondary_button(
            "dm-modal-cancel",
            crate::i18n::t(lang, "data_mgr.add_modal_close"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.dm_add_modal_open = false;
            cx.notify();
        }));

        let save_btn = widgets::icon_button(
            "dm-modal-save",
            Icon::Save,
            crate::i18n::t(lang, "data_mgr.add_btn"),
            &theme,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            if this.dm_new_provider == crate::modules::data_manager::ProviderId::Mongodb {
                let mode = this.dm_mongo_mode;
                let pname = this.dm_mongo_name_input.read(cx).content().trim().to_string();
                let l_uri = if mode.includes_local() {
                    this.dm_mongo_local_uri_input.read(cx).content().trim().to_string()
                } else {
                    String::new()
                };
                let l_db = if mode.includes_local() {
                    this.dm_mongo_local_db_input.read(cx).content().trim().to_string()
                } else {
                    String::new()
                };
                let a_uri = if mode.includes_cloud() {
                    this.dm_mongo_atlas_uri_input.read(cx).content().trim().to_string()
                } else {
                    String::new()
                };
                let a_db = if mode.includes_cloud() {
                    this.dm_mongo_atlas_db_input.read(cx).content().trim().to_string()
                } else {
                    String::new()
                };
                let missing_required = pname.is_empty()
                    || (mode.includes_local() && l_uri.is_empty())
                    || (mode.includes_cloud() && a_uri.is_empty());
                if missing_required {
                    this.showcase_toast(
                        ToastKind::Danger,
                        "Nhập tên dự án và đầy đủ URI cho chế độ đã chọn.",
                        cx,
                    );
                    cx.notify();
                    return;
                }
                let final_l_db = if !mode.includes_local() {
                    String::new()
                } else if l_db.is_empty() {
                    pname.clone()
                } else {
                    l_db
                };
                let final_a_db = if !mode.includes_cloud() {
                    String::new()
                } else if a_db.is_empty() {
                    if !final_l_db.is_empty() {
                        final_l_db.clone()
                    } else {
                        pname.clone()
                    }
                } else {
                    a_db
                };
                if let Some(edit_id) = this.dm_edit_mongo_id.take() {
                    if let Some(existing) = this
                        .dm_mongo_projects
                        .iter_mut()
                        .find(|p| p.id == edit_id)
                    {
                        existing.project_name = pname;
                        existing.local_uri = l_uri;
                        existing.local_db = final_l_db;
                        existing.atlas_uri = a_uri;
                        existing.atlas_db = final_a_db;
                    }
                } else {
                    this.dm_mongo_projects.push(crate::modules::data_manager::MongoProjectPair {
                        id: format!("mongo-{stamp}"),
                        project_name: pname,
                        local_uri: l_uri,
                        local_db: final_l_db,
                        atlas_uri: a_uri,
                        atlas_db: final_a_db,
                    });
                }
                if let Some(paths) = &this.paths {
                    let _ = crate::modules::data_manager::save_mongo_projects(
                        &paths.data,
                        &this.dm_mongo_projects,
                    );
                }
                this.dm_mongo_name_input.update(cx, |i, cx| i.clear(window, cx));
                this.dm_mongo_local_db_input.update(cx, |i, cx| i.clear(window, cx));
                this.dm_mongo_atlas_uri_input.update(cx, |i, cx| i.clear(window, cx));
                this.dm_mongo_atlas_db_input.update(cx, |i, cx| i.clear(window, cx));
                this.dm_add_modal_open = false;
                this.showcase_toast(
                    ToastKind::Success,
                    crate::i18n::t(this.settings.language, "data_mgr.mongo_saved"),
                    cx,
                );
                cx.notify();
                return;
            }
            let name = this.dm_name_input.read(cx).content().to_string();
            let endpoint = this.dm_endpoint_input.read(cx).content().to_string();
            let secret = this.dm_secret_input.read(cx).content().to_string();
            let edit_prof_id = this.dm_edit_profile_id.take();
            let profile = crate::modules::data_manager::ConnectionProfile {
                id: edit_prof_id
                    .clone()
                    .unwrap_or_else(|| format!("{}-{stamp}", this.dm_new_provider.as_str())),
                name,
                provider_id: this.dm_new_provider,
                environment: this.dm_new_env,
                endpoint_hint: endpoint,
                secret_ref: (!secret.trim().is_empty()).then_some(secret),
            };
            let save_res = if let Some(eid) = edit_prof_id {
                if let Some(pos) = this.data_manager.profiles.iter().position(|p| p.id == eid) {
                    this.data_manager.profiles[pos] = profile;
                    Ok(())
                } else {
                    crate::modules::data_manager::add_profile(
                        &mut this.data_manager.profiles,
                        profile,
                    )
                }
            } else {
                crate::modules::data_manager::add_profile(
                    &mut this.data_manager.profiles,
                    profile,
                )
            };
            match save_res {
                Ok(()) => {
                    if let Some(paths) = &this.paths {
                        if let Err(err) = crate::modules::data_manager::save_profiles(
                            &paths.data,
                            &this.data_manager.profiles,
                        ) {
                            this.showcase_toast(ToastKind::Danger, err, cx);
                            cx.notify();
                            return;
                        }
                    }
                    this.dm_name_input.update(cx, |i, cx| i.clear(window, cx));
                    this.dm_endpoint_input.update(cx, |i, cx| i.clear(window, cx));
                    this.dm_secret_input.update(cx, |i, cx| i.clear(window, cx));
                    this.dm_add_modal_open = false;
                    this.showcase_toast(
                        ToastKind::Success,
                        crate::i18n::t(this.settings.language, "data_mgr.added"),
                        cx,
                    );
                }
                Err(err) => {
                    this.showcase_toast(ToastKind::Danger, err, cx);
                }
            }
            cx.notify();
        }));

        let card = div()
            .id("dm-add-connection-modal")
            .w(px(460.))
            .max_w_full()
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .rounded(theme.r(12.))
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(format!(
                                "{} · {}",
                                crate::i18n::t(lang, "data_mgr.add_heading"),
                                self.dm_new_provider.display_name()
                            )),
                    )
                    .child(
                        widgets::icon_button("dm-modal-x", Icon::X, "Close", &theme).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.dm_add_modal_open = false;
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "data_mgr.add_note")),
            )
            .child(provider_pills)
            .when(!is_mongo, |d| {
                d.child(env_pills)
                    .child(self.dm_name_input.clone())
                    .child(self.dm_endpoint_input.clone())
                    .child(self.dm_secret_input.clone())
            })
            .when(is_mongo, |d| {
                let mode = self.dm_mongo_mode;
                let mut mode_pills = div().flex().flex_wrap().items_center().gap(px(6.));
                for m in crate::modules::data_manager::TargetMode::ALL {
                    let active = mode == m;
                    mode_pills = mode_pills.child(
                        div()
                            .id(format!("dm-mongo-mode-{}", m.label()))
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .text_size(px(11.))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .bg(if active { theme.accent } else { theme.bg_alt })
                            .text_color(if active {
                                theme.on_accent
                            } else {
                                theme.text
                            })
                            .border_1()
                            .border_color(if active { theme.accent } else { theme.border })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.dm_mongo_mode = m;
                                cx.notify();
                            }))
                            .child(m.label()),
                    );
                }
                d.child(mode_pills)
                    .child(self.dm_mongo_name_input.clone())
                    .when(mode.includes_local(), |x| {
                        x.child(self.dm_mongo_local_uri_input.clone())
                            .child(self.dm_mongo_local_db_input.clone())
                    })
                    .when(mode.includes_cloud(), |x| {
                        x.child(self.dm_mongo_atlas_uri_input.clone())
                            .child(self.dm_mongo_atlas_db_input.clone())
                    })
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(cancel_btn)
                    .child(save_btn),
            );

        deferred(
            div()
                .id("dm-add-modal-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::hsla(0., 0., 0., 0.55))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                        this.dm_add_modal_open = false;
                        cx.notify();
                    }),
                )
                .child(card),
        )
        .with_priority(900)
        .into_any_element()
    }

    fn data_manager_config_slideover_body(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let snap = &self.data_manager;
        let dir = snap
            .data_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "—".to_string());
        let db = snap
            .db_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "—".to_string());

        let enable_label = crate::i18n::t(lang, "data_mgr.backup_enable");
        let enable_toggle = widgets::checkbox(
            "dm-backup-enable",
            self.dm_backup.enabled,
            false,
            enable_label,
            &theme,
        )
        .label(enable_label)
        .on_click(cx.listener(|this, checked: &bool, _window, cx| {
            this.dm_backup.enabled = *checked;
            cx.notify();
        }));

        let mut interval_pills = div().flex().items_center().gap(px(6.));
        for opt in ["daily", "weekly", "manual"] {
            let active = self.dm_backup.interval == opt;
            let opt_str = opt.to_string();
            interval_pills = interval_pills.child(
                div()
                    .id(format!("dm-backup-int-{opt}"))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(theme.r(6.))
                    .bg(if active { theme.accent } else { theme.bg_alt })
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { theme.text } else { theme.muted })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.dm_backup.interval = opt_str.clone();
                        cx.notify();
                    }))
                    .child(opt),
            );
        }

        let pick_folder_btn = widgets::icon_button(
            "dm-backup-folder",
            Icon::FolderOpen,
            crate::i18n::t(lang, "data_mgr.backup_folder"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(
                    crate::i18n::t(this.settings.language, "data_mgr.backup_folder").into(),
                ),
            });
            cx.spawn(async move |this, cx| {
                let Ok(Ok(Some(paths))) = receiver.await else {
                    return;
                };
                let Some(dir) = paths.into_iter().next() else {
                    return;
                };
                let _ = this.update(cx, |view, cx| {
                    view.dm_backup.target_dir = dir.display().to_string();
                    if let Some(paths) = &view.paths {
                        if let Err(err) = view.dm_backup.save(&paths.data) {
                            view.showcase_toast(ToastKind::Danger, err, cx);
                            cx.notify();
                            return;
                        }
                    }
                    view.showcase_toast(
                        ToastKind::Success,
                        crate::i18n::t(view.settings.language, "data_mgr.storage_root_saved"),
                        cx,
                    );
                    cx.notify();
                });
            })
            .detach();
        }));

        let save_sched_btn = widgets::icon_button(
            "dm-backup-save",
            Icon::Save,
            crate::i18n::t(lang, "data_mgr.backup_save"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if let Some(paths) = &this.paths {
                if let Err(err) = this.dm_backup.save(&paths.data) {
                    this.showcase_toast(ToastKind::Danger, err, cx);
                    cx.notify();
                    return;
                }
            }
            this.showcase_toast(
                ToastKind::Success,
                crate::i18n::t(this.settings.language, "data_mgr.backup_saved"),
                cx,
            );
            cx.notify();
        }));

        let folder_text = self.dm_backup.effective_root().display().to_string();

        let mut retention_pills = div().flex().items_center().gap(px(6.));
        for keep_opt in [0usize, 3usize, 5usize, 10usize] {
            let active = self.dm_backup.keep_last_n == keep_opt;
            let label = if keep_opt == 0 {
                crate::i18n::t(lang, "data_mgr.backup_keep_all").to_string()
            } else {
                keep_opt.to_string()
            };
            retention_pills = retention_pills.child(
                div()
                    .id(format!("dm-backup-keep-{keep_opt}"))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(theme.r(6.))
                    .bg(if active { theme.accent } else { theme.bg_alt })
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { theme.text } else { theme.muted })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.dm_backup.keep_last_n = keep_opt;
                        cx.notify();
                    }))
                    .child(label),
            );
        }

        let backup_card = widgets::card(&theme)
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(12.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(crate::i18n::t(lang, "data_mgr.backup_heading")),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "data_mgr.backup_note")),
            )
            .child(enable_toggle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, "data_mgr.backup_interval")),
                    )
                    .child(interval_pills),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, "data_mgr.backup_retention")),
                    )
                    .child(retention_pills),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(folder_text),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(pick_folder_btn)
                    .child(save_sched_btn),
            );

        let dump_text = self
            .dm_mongo_tools
            .mongodump
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Missing".to_string());
        let restore_text = self
            .dm_mongo_tools
            .mongorestore
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Missing".to_string());
        let mongo_tools_card = widgets::card(&theme)
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(12.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(crate::i18n::t(lang, "data_mgr.mongo_tools_heading")),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(if self.dm_mongo_tools.mongodump.is_some() {
                        theme.success
                    } else {
                        theme.warning
                    })
                    .child(format!("mongodump: {dump_text}")),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(if self.dm_mongo_tools.mongorestore.is_some() {
                        theme.success
                    } else {
                        theme.warning
                    })
                    .child(format!("mongorestore: {restore_text}")),
            );

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(mongo_tools_card)
            .child(backup_card)
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "data_mgr.sqlite_single").into(),
                db.into(),
                &theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "data_mgr.data_dir").into(),
                dir.into(),
                &theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "info.security").into(),
                crate::i18n::t(lang, "data_mgr.secrets_note").into(),
                &theme,
            ))
            .into_any_element()
    }

    fn windows_care_history_slideover_body(&self, theme: &Theme) -> AnyElement {
        if self.wc_history.is_empty() {
            return widgets::card(theme)
                .p(px(14.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child("Chưa có lịch sử thao tác nào trong phiên này."),
                )
                .into_any_element();
        }
        let mut col = div().flex().flex_col().gap(px(8.));
        for h in &self.wc_history {
            col = col.child(
                widgets::card(theme).p(px(10.)).child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .flex_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(icon(
                                            if h.ok {
                                                Icon::CircleCheck
                                            } else {
                                                Icon::CircleX
                                            },
                                            12.0,
                                            if h.ok {
                                                theme.success
                                            } else {
                                                theme.danger
                                            },
                                        ))
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if h.ok {
                                                    theme.text
                                                } else {
                                                    theme.danger
                                                })
                                                .child(h.title.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(if h.ok {
                                            theme.muted
                                        } else {
                                            theme.warning
                                        })
                                        .child(h.detail.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(10.))
                                .text_color(theme.muted)
                                .child(h.timestamp.clone()),
                        ),
                ),
            );
        }
        col.into_any_element()
    }

    fn windows_care_config_slideover_body(&self, theme: &Theme) -> AnyElement {
        let lang = self.settings.language;
        let snap = &self.windows_care;
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "win_care.platform").into(),
                format!("{} · {}", snap.os, snap.arch).into(),
                theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "win_care.host").into(),
                format!("{} ({})", snap.hostname, snap.username).into(),
                theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "info.safety").into(),
                crate::i18n::t(lang, "info.safety_body").into(),
                theme,
            ))
            .into_any_element()
    }

    fn license_center_config_slideover_body(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let snap = &self.license_center;
        let sync_busy = self.license_sync_busy;
        let sync_status = self
            .license_sync_status
            .clone()
            .or_else(|| self.license_config.last_sync_status.clone());
        let last_sync_at = self.license_config.last_sync_at.clone();
        let current_url = self.license_webhook_input.read(cx).content().to_string();
        let insecure_http =
            crate::modules::license_center::is_insecure_http_url(&current_url);

        let clear_btn = widgets::icon_button(
            "license-webhook-clear",
            Icon::Trash2,
            crate::i18n::t(lang, "license.sync.clear"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.license_webhook_input.update(cx, |input, cx| {
                input.clear(window, cx);
            });
            this.license_config.webhook_url.clear();
            if let Some(paths) = &this.paths {
                let _ = this.license_config.save(&paths.data);
            }
            this.license_sync_status = None;
            this.showcase_toast(
                ToastKind::Info,
                crate::i18n::t(this.settings.language, "license.sync.cleared"),
                cx,
            );
            cx.notify();
        }));

        let save_btn = widgets::icon_button(
            "license-webhook-save",
            Icon::Save,
            crate::i18n::t(lang, "license.sync.save"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            let raw = this.license_webhook_input.read(cx).content().to_string();
            match crate::modules::license_center::validate_webhook_url(&raw) {
                Ok(cleaned) => {
                    this.license_config.webhook_url = cleaned;
                    if let Some(paths) = &this.paths {
                        if let Err(err) = this.license_config.save(&paths.data) {
                            this.license_sync_status = Some(err.clone());
                            this.showcase_toast(ToastKind::Danger, err, cx);
                            cx.notify();
                            return;
                        }
                    }
                    this.license_sync_status = None;
                    this.showcase_toast(
                        ToastKind::Success,
                        crate::i18n::t(this.settings.language, "license.sync.saved"),
                        cx,
                    );
                }
                Err(err) => {
                    this.license_sync_status = Some(err.clone());
                    this.showcase_toast(ToastKind::Danger, err, cx);
                }
            }
            cx.notify();
        }));

        let sync_label = if sync_busy {
            crate::i18n::t(lang, "license.sync.busy")
        } else {
            crate::i18n::t(lang, "license.sync.btn")
        };
        let sync_btn = widgets::loading_icon_button(
            "license-webhook-sync",
            Icon::RefreshCw,
            sync_label,
            sync_busy,
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if this.license_sync_busy {
                return;
            }
            let raw = this.license_webhook_input.read(cx).content().to_string();
            let url = match crate::modules::license_center::validate_webhook_url(&raw) {
                Ok(u) if !u.is_empty() => u,
                Ok(_) => {
                    let msg =
                        crate::i18n::t(this.settings.language, "license.sync.empty_error")
                            .to_string();
                    this.license_sync_status = Some(msg.clone());
                    this.showcase_toast(ToastKind::Danger, msg, cx);
                    cx.notify();
                    return;
                }
                Err(err) => {
                    this.license_sync_status = Some(err.clone());
                    this.showcase_toast(ToastKind::Danger, err, cx);
                    cx.notify();
                    return;
                }
            };
            this.license_config.webhook_url = url.clone();
            if let Some(paths) = &this.paths {
                let _ = this.license_config.save(&paths.data);
            }
            let snap = this.license_center.clone();
            let host = this.windows_care.hostname.clone();
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let secret_pin = this.license_pin_input.read(cx).content().to_string();
            let payload = crate::modules::license_center::build_masked_inventory_payload(
                &snap,
                &host,
                &format!("req-{stamp}"),
                &format!("scan-{stamp}"),
                &secret_pin,
            );
            this.license_sync_busy = true;
            this.license_sync_status = None;
            cx.notify();

            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        crate::modules::license_center::sync_masked_inventory(&url, &payload)
                    })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.license_sync_busy = false;
                    let ts = crate::modules::license_center::utc_now_iso8601();
                    match result {
                        Ok(msg) => {
                            view.license_config.last_sync_at = Some(ts);
                            view.license_config.last_sync_status = Some(msg.clone());
                            if let Some(paths) = &view.paths {
                                let _ = view.license_config.save(&paths.data);
                            }
                            view.license_sync_status = Some(msg);
                            view.showcase_toast(
                                ToastKind::Success,
                                crate::i18n::t(view.settings.language, "license.sync.ok"),
                                cx,
                            );
                        }
                        Err(err) => {
                            view.license_config.last_sync_at = Some(ts);
                            view.license_config.last_sync_status = Some(err.clone());
                            if let Some(paths) = &view.paths {
                                let _ = view.license_config.save(&paths.data);
                            }
                            view.license_sync_status = Some(err.clone());
                            view.showcase_toast(ToastKind::Danger, err, cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }));

        let mut sync_card = widgets::card(&theme)
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(crate::i18n::t(lang, "license.sync.heading")),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "license.sync.note")),
            )
            .child(self.license_webhook_input.clone())
            .child(self.license_pin_input.clone())
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(save_btn)
                    .child(sync_btn)
                    .child(clear_btn),
            );
        if insecure_http {
            sync_card = sync_card.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.warning)
                    .child(crate::i18n::t(lang, "license.sync.http_warning")),
            );
        }
        if let Some(at) = last_sync_at {
            sync_card = sync_card.child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "license.sync.last_sync").replace("{}", &at)),
            );
        }
        if let Some(status) = sync_status {
            sync_card = sync_card.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .child(status),
            );
        }

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "info.source").into(),
                snap.activation_source.into(),
                &theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "info.policy").into(),
                crate::i18n::t(lang, "info.policy_body").into(),
                &theme,
            ))
            .child(sync_card)
            .into_any_element()
    }

    fn ytdlp_tools_slideover_body(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let snap = self.ytdlp.snapshot();
        let ver_text = snap
            .version
            .clone()
            .unwrap_or_else(|| crate::i18n::t(lang, "ytdlp.not_found").to_string());

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .p(px(12.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, "ytdlp.version_label")),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if snap.version.is_some() {
                                theme.accent
                            } else {
                                theme.warning
                            })
                            .child(ver_text),
                    ),
            )
            .child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, "ytdlp.binary_path")),
                    )
                    .child(
                        div().text_size(px(11.)).text_color(theme.text).child(
                            snap.configured_binary_path
                                .as_ref()
                                .or(snap.binary_path.as_ref())
                                .unwrap_or(&snap.default_binary_path)
                                .display()
                                .to_string(),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id("ytdlp-slide-choose-binary")
                                    .role(Role::Button)
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .h(px(26.))
                                    .flex()
                                    .items_center()
                                    .bg(theme.surface_hover)
                                    .text_size(px(11.))
                                    .text_color(theme.text)
                                    .child(crate::i18n::t(lang, "ytdlp.choose_binary"))
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        let options = PathPromptOptions {
                                            files: true,
                                            directories: false,
                                            multiple: false,
                                            prompt: Some(
                                                crate::i18n::t(
                                                    this.settings.language,
                                                    "ytdlp.prompt_binary",
                                                )
                                                .into(),
                                            ),
                                        };
                                        let rx = cx.prompt_for_paths(options);
                                        cx.spawn(async move |this, cx| {
                                            if let Ok(Ok(Some(selected))) = rx.await {
                                                if let Some(first) = selected.into_iter().next() {
                                                    let _ = this.update(cx, |this, cx| {
                                                        this.ytdlp.set_binary_path(Some(first));
                                                        cx.notify();
                                                    });
                                                }
                                            }
                                        })
                                        .detach();
                                    })),
                            )
                            .child(
                                div()
                                    .id("ytdlp-slide-choose-folder")
                                    .role(Role::Button)
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .h(px(26.))
                                    .flex()
                                    .items_center()
                                    .bg(theme.surface_hover)
                                    .text_size(px(11.))
                                    .text_color(theme.text)
                                    .child(crate::i18n::t(lang, "ytdlp.choose_folder"))
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        let options = PathPromptOptions {
                                            files: false,
                                            directories: true,
                                            multiple: false,
                                            prompt: Some(
                                                crate::i18n::t(
                                                    this.settings.language,
                                                    "ytdlp.prompt_folder",
                                                )
                                                .into(),
                                            ),
                                        };
                                        let rx = cx.prompt_for_paths(options);
                                        cx.spawn(async move |this, cx| {
                                            if let Ok(Ok(Some(selected))) = rx.await {
                                                if let Some(dir) = selected.into_iter().next() {
                                                    let exe_name = if cfg!(target_os = "windows") {
                                                        "yt-dlp.exe"
                                                    } else {
                                                        "yt-dlp"
                                                    };
                                                    let _ = this.update(cx, |this, cx| {
                                                        this.ytdlp.set_binary_path(Some(
                                                            dir.join(exe_name),
                                                        ));
                                                        cx.notify();
                                                    });
                                                }
                                            }
                                        })
                                        .detach();
                                    })),
                            )
                            .when(snap.configured_binary_path.is_some(), |el| {
                                el.child(
                                    div()
                                        .id("ytdlp-slide-reset-binary")
                                        .role(Role::Button)
                                        .cursor_pointer()
                                        .px(px(10.))
                                        .h(px(26.))
                                        .flex()
                                        .items_center()
                                        .bg(theme.surface_hover)
                                        .text_size(px(11.))
                                        .text_color(theme.muted)
                                        .child(crate::i18n::t(lang, "ytdlp.reset_binary"))
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, _window, cx| {
                                                this.ytdlp.set_binary_path(None);
                                                cx.notify();
                                            },
                                        )),
                                )
                            }),
                    ),
            )
            .when_some(snap.update_status.clone(), |el, msg| {
                let pct = snap.update_progress_pct;
                el.child(
                    widgets::card(&theme)
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .p(px(10.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(if snap.update_busy {
                                    theme.accent
                                } else {
                                    theme.muted
                                })
                                .child(msg),
                        )
                        .when_some(pct, |card, p| {
                            card.child(
                                div().w_full().h(px(4.)).bg(theme.surface_hover).child(
                                    div()
                                        .h_full()
                                        .w(relative((p / 100.0).clamp(0.0, 1.0)))
                                        .bg(theme.accent),
                                ),
                            )
                        }),
                )
            })
            .child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(crate::i18n::t(lang, "ytdlp.ffmpeg_label")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if snap.ffmpeg_path.is_some() {
                                        theme.success
                                    } else {
                                        theme.warning
                                    })
                                    .child(format!(
                                        "ffmpeg: {}",
                                        snap.ffmpeg_version.as_deref().unwrap_or(
                                            if snap.ffmpeg_path.is_some() {
                                                crate::i18n::t(lang, "common.installed")
                                            } else {
                                                crate::i18n::t(lang, "common.missing")
                                            }
                                        )
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if snap.ffprobe_path.is_some() {
                                        theme.success
                                    } else {
                                        theme.warning
                                    })
                                    .child(format!(
                                        "ffprobe: {}",
                                        snap.ffprobe_version.as_deref().unwrap_or(
                                            if snap.ffprobe_path.is_some() {
                                                crate::i18n::t(lang, "common.installed")
                                            } else {
                                                crate::i18n::t(lang, "common.missing")
                                            }
                                        )
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .children(crate::modules::ytdlp::FfmpegSource::ALL.iter().copied().map(
                                |src| {
                                    let active = snap.ffmpeg_source == src;
                                    div()
                                        .id(("ytdlp-ffmpeg-src", src as usize))
                                        .role(Role::Button)
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .h(px(24.))
                                        .flex()
                                        .items_center()
                                        .bg(if active {
                                            theme.accent_bg()
                                        } else {
                                            theme.surface
                                        })
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if active { theme.accent } else { theme.muted })
                                        .child(src.label())
                                        .on_click(cx.listener(
                                            move |this, _: &ClickEvent, _window, cx| {
                                                this.ytdlp.set_ffmpeg_source(src);
                                                cx.notify();
                                            },
                                        ))
                                },
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted)
                            .child(snap.ffmpeg_source.download_url()),
                    )
                    .child(
                        div()
                            .id("ytdlp-slide-download-ffmpeg")
                            .role(Role::Button)
                            .cursor_pointer()
                            .self_start()
                            .px(px(10.))
                            .h(px(26.))
                            .flex()
                            .items_center()
                            .bg(theme.surface_hover)
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(crate::i18n::t(lang, "ytdlp.ffmpeg_download"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                let lang = this.settings.language;
                                this.open_confirm_dialog(
                                    DialogKind::DownloadFfmpeg,
                                    "dialog.download_ffmpeg.title",
                                    crate::i18n::t(lang, "dialog.download_ffmpeg.body").to_string(),
                                    "dialog.download_ffmpeg.confirm",
                                    false,
                                    cx,
                                );
                            })),
                    )
                    .when_some(snap.ffmpeg_status.clone(), |el, msg| {
                        let pct = snap.ffmpeg_progress_pct;
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(if snap.ffmpeg_busy {
                                            theme.accent
                                        } else {
                                            theme.muted
                                        })
                                        .child(msg),
                                )
                                .when_some(pct, |wrap, p| {
                                    wrap.child(
                                        div().w_full().h(px(4.)).bg(theme.surface_hover).child(
                                            div()
                                                .h_full()
                                                .w(relative((p / 100.0).clamp(0.0, 1.0)))
                                                .bg(theme.accent),
                                        ),
                                    )
                                }),
                        )
                    }),
            )
            .child(
                widgets::card(&theme)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child("Download Options"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .min_w(px(0.))
                                    .flex_1()
                                    .text_size(px(10.))
                                    .text_color(theme.muted)
                                    .child(format!("Output: {}", snap.output_dir.display())),
                            )
                            .child(
                                div()
                                    .id("ytdlp-slide-output-dir")
                                    .role(Role::Button)
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .h(px(22.))
                                    .flex()
                                    .items_center()
                                    .bg(theme.surface_hover)
                                    .text_size(px(10.))
                                    .text_color(theme.text)
                                    .child(crate::i18n::t(lang, "ytdlp.choose_folder"))
                                    .on_click(cx.listener(|_this, _: &ClickEvent, _window, cx| {
                                        let options = PathPromptOptions {
                                            files: false,
                                            directories: true,
                                            multiple: false,
                                            prompt: Some("Select output folder".into()),
                                        };
                                        let rx = cx.prompt_for_paths(options);
                                        cx.spawn(async move |this, cx| {
                                            if let Ok(Ok(Some(selected))) = rx.await {
                                                if let Some(dir) = selected.into_iter().next() {
                                                    let _ = this.update(cx, |this, cx| {
                                                        this.ytdlp.set_output_dir(dir);
                                                        cx.notify();
                                                    });
                                                }
                                            }
                                        })
                                        .detach();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(
                                crate::components::checkbox::render(
                                    "ytdlp-opt-restrict",
                                    "ASCII filenames",
                                    snap.options.restrict_filenames,
                                    &theme,
                                )
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.ytdlp.update_options(|o| {
                                        o.restrict_filenames = !o.restrict_filenames;
                                    });
                                    cx.notify();
                                })),
                            )
                            .child(
                                crate::components::checkbox::render(
                                    "ytdlp-opt-overwrite",
                                    "Overwrite existing files",
                                    snap.options.overwrite_existing,
                                    &theme,
                                )
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.ytdlp.update_options(|o| {
                                        o.overwrite_existing = !o.overwrite_existing;
                                    });
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted)
                                    .child("Encoding:"),
                            )
                            .children(crate::modules::ytdlp::OUTPUT_ENCODINGS.iter().enumerate().map(
                                |(idx, enc)| {
                                    let active = snap.options.encoding == *enc;
                                    let enc_owned = (*enc).to_string();
                                    div()
                                        .id(("ytdlp-opt-enc", idx))
                                        .role(Role::Button)
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .h(px(22.))
                                        .flex()
                                        .items_center()
                                        .bg(if active {
                                            theme.accent_bg()
                                        } else {
                                            theme.surface
                                        })
                                        .text_size(px(10.))
                                        .text_color(if active { theme.accent } else { theme.muted })
                                        .child(*enc)
                                        .on_click(cx.listener(
                                            move |this, _: &ClickEvent, _window, cx| {
                                                let val = enc_owned.clone();
                                                this.ytdlp.update_options(|o| o.encoding = val);
                                                cx.notify();
                                            },
                                        ))
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted)
                    .child(format!(
                        "{}: {}",
                        crate::i18n::t(lang, "ytdlp.source_label"),
                        crate::modules::ytdlp::DEFAULT_YTDLP_RELEASE_URL
                    )),
            )
            .into_any_element()
    }

    fn slideover_footer(
        &mut self,
        kind: SlideoverKind,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match kind {
            SlideoverKind::YtDlpTools => {
                let lang = self.settings.language;
                let theme = *theme;
                let snap = self.ytdlp.snapshot();
                let action_label = if snap.binary_path.is_some() {
                    crate::i18n::t(lang, "ytdlp.check_update")
                } else {
                    crate::i18n::t(lang, "ytdlp.download_now")
                };
                Some(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            widgets::icon_button(
                                "ytdlp-footer-refresh",
                                Icon::RefreshCw,
                                crate::i18n::t(lang, "common.refresh"),
                                &theme,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.ytdlp.refresh_binary();
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            div()
                                .id("ytdlp-footer-action")
                                .role(Role::Button)
                                .cursor_pointer()
                                .px(px(12.))
                                .h(px(30.))
                                .flex()
                                .items_center()
                                .bg(theme.accent)
                                .text_color(theme.on_accent)
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(action_label)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    let lang = this.settings.language;
                                    this.open_confirm_dialog(
                                        DialogKind::InstallYtDlpTools,
                                        "dialog.ytdlp_tools.title",
                                        crate::i18n::t(lang, "dialog.ytdlp_tools.body").to_string(),
                                        "dialog.ytdlp_tools.confirm",
                                        false,
                                        cx,
                                    );
                                })),
                        )
                        .into_any_element(),
                )
            }
            SlideoverKind::Settings => {
                let lang = self.settings.language;
                let theme = *theme;
                Some(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            widgets::ghost_button(
                                "settings-cancel",
                                crate::i18n::t(lang, "common.cancel"),
                                &theme,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, window, cx| {
                                    this.cancel_settings_slideover(window, cx);
                                },
                            )),
                        )
                        .child(
                            widgets::button_with_icon(
                                "settings-save",
                                Icon::Save,
                                crate::i18n::t(lang, "common.save"),
                                &theme,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.save_settings_slideover(cx);
                                },
                            )),
                        )
                        .into_any_element(),
                )
            }
            SlideoverKind::WindowsCareHistory => {
                let theme = *theme;
                let log_file_opt = self
                    .paths
                    .as_ref()
                    .map(|p| p.data.join("logs").join("wc-history.log"));
                let has_history = !self.wc_history.is_empty();
                Some(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.muted)
                                .child(format!("{} bản ghi gần nhất", self.wc_history.len())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .when_some(log_file_opt, |d, lf| {
                                    d.child(
                                        widgets::icon_button(
                                            "wc-hist-open-log",
                                            Icon::FileText,
                                            "Mở file log wc-history.log",
                                            &theme,
                                        )
                                        .on_click(cx.listener(
                                            move |this, _: &ClickEvent, _, _| {
                                                let shell = crate::services::shell::resolve_shell(
                                                    &this.settings.preferred_shell,
                                                    &this.detected_shells,
                                                );
                                                crate::services::shell::open_log_tail_window(
                                                    shell.as_ref(),
                                                    &lf,
                                                    "Windows Care History",
                                                );
                                            },
                                        )),
                                    )
                                })
                                .when(has_history, |d| {
                                    d.child(
                                        widgets::icon_button(
                                            "wc-hist-clear",
                                            Icon::Trash2,
                                            "Xóa lịch sử tạm",
                                            &theme,
                                        )
                                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                            this.wc_history.clear();
                                            cx.notify();
                                        })),
                                    )
                                }),
                        )
                        .into_any_element(),
                )
            }
            SlideoverKind::AppManagerProcesses | SlideoverKind::AppManagerHistory => {
                let theme = *theme;
                let lang = self.settings.language;
                let is_proc = matches!(kind, SlideoverKind::AppManagerProcesses);
                let running_count = self
                    .app_mgr_runs
                    .iter()
                    .filter(|r| {
                        matches!(
                            r.status,
                            crate::modules::app_manager::ProcessRunStatus::Running
                        )
                    })
                    .count();
                let history_count = self.app_mgr_runs.len().saturating_sub(running_count);
                let proc_tab = div()
                    .id("am-footer-tab-processes")
                    .role(Role::Tab)
                    .flex_1()
                    .h(px(32.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .bg(if is_proc { theme.accent } else { theme.surface })
                    .text_color(if is_proc {
                        theme.on_accent
                    } else {
                        theme.muted
                    })
                    .when(is_proc, |s| s.font_weight(FontWeight::SEMIBOLD))
                    .when(!is_proc, |s| s.hover(|h| h.bg(theme.surface_hover)))
                    .child(icon(
                        Icon::Rocket,
                        14.0,
                        if is_proc {
                            theme.on_accent
                        } else {
                            theme.muted
                        },
                    ))
                    .child(format!(
                        "{} ({running_count})",
                        crate::i18n::t(lang, "app_mgr.proc_summary")
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.slideover = Some(SlideoverKind::AppManagerProcesses);
                        cx.notify();
                    }));
                let hist_tab = div()
                    .id("am-footer-tab-history")
                    .role(Role::Tab)
                    .flex_1()
                    .h(px(32.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .bg(if !is_proc { theme.accent } else { theme.surface })
                    .text_color(if !is_proc {
                        theme.on_accent
                    } else {
                        theme.muted
                    })
                    .when(!is_proc, |s| s.font_weight(FontWeight::SEMIBOLD))
                    .when(is_proc, |s| s.hover(|h| h.bg(theme.surface_hover)))
                    .child(icon(
                        Icon::List,
                        14.0,
                        if !is_proc {
                            theme.on_accent
                        } else {
                            theme.muted
                        },
                    ))
                    .child(format!("Lịch sử ({history_count})"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.slideover = Some(SlideoverKind::AppManagerHistory);
                        cx.notify();
                    }));
                let tabs = div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .items_center()
                    .border_1()
                    .border_color(theme.border_strong)
                    .overflow_hidden()
                    .child(proc_tab)
                    .child(div().w(px(1.)).h(px(32.)).bg(theme.border_strong))
                    .child(hist_tab);
                let action_btn = if is_proc {
                    let btn = widgets::icon_button(
                        "am-footer-stop-all",
                        Icon::CircleX,
                        "Đóng toàn bộ",
                        &theme,
                    );
                    if running_count > 0 {
                        btn.on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            let lang = this.settings.language;
                            this.open_confirm_dialog(
                                DialogKind::StopAllAppProcesses,
                                "dialog.app_mgr_stop_all.title",
                                crate::i18n::t(lang, "dialog.app_mgr_stop_all.body").to_string(),
                                "dialog.app_mgr_stop_all.confirm",
                                true,
                                cx,
                            );
                        }))
                        .into_any_element()
                    } else {
                        div().opacity(0.45).child(btn).into_any_element()
                    }
                } else {
                    let btn = widgets::icon_button(
                        "am-footer-clear-history",
                        Icon::Trash2,
                        crate::i18n::t(lang, "app_mgr.clear_runs"),
                        &theme,
                    );
                    if history_count > 0 {
                        btn.on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            let lang = this.settings.language;
                            this.open_confirm_dialog(
                                DialogKind::ClearAppProcessHistory,
                                "dialog.app_mgr_clear_history.title",
                                crate::i18n::t(lang, "dialog.app_mgr_clear_history.body")
                                    .to_string(),
                                "dialog.app_mgr_clear_history.confirm",
                                true,
                                cx,
                            );
                        }))
                        .into_any_element()
                    } else {
                        div().opacity(0.45).child(btn).into_any_element()
                    }
                };
                Some(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(tabs)
                        .child(action_btn)
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    fn storage_slideover_body(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut column = div().flex().flex_col().gap(px(12.));

        if let Some(report) = &self.cleanup_report {
            let ok = report.errors.is_empty();
            column = column.child(
                widgets::card(&theme)
                    .child(heading(
                        crate::i18n::t(lang, "resources.last_cleanup"),
                        &theme,
                    ))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(if ok { theme.success } else { theme.warning })
                            .child(
                                crate::i18n::t(lang, "resources.last_cleanup_summary")
                                    .replacen("{}", &report.removed.to_string(), 1)
                                    .replacen("{}", &widgets::format_bytes(report.total_bytes), 1)
                                    .replacen("{}", &report.total_files.to_string(), 1)
                                    .replacen(
                                        "{}",
                                        if ok {
                                            ""
                                        } else {
                                            crate::i18n::t(lang, "resources.some_failed")
                                        },
                                        1,
                                    ),
                            ),
                    )
                    .children(report.errors.iter().take(4).map(|err| {
                        div()
                            .text_size(px(11.))
                            .text_color(theme.danger)
                            .child(widgets::truncate(err, 110))
                    })),
            );
        } else if let Some(preview) = &self.cleanup_preview {
            column = column.child(
                widgets::card(&theme)
                    .child(heading(
                        crate::i18n::t(lang, "storage.preview_title"),
                        &theme,
                    ))
                    .child(caption(
                        crate::i18n::t(lang, "storage.preview_summary")
                            .replacen("{}", &preview.entries.len().to_string(), 1)
                            .replacen("{}", &widgets::format_bytes(preview.total_bytes), 1)
                            .replacen("{}", &preview.total_files.to_string(), 1),
                        &theme,
                    )),
            );
        }

        column = column
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        widgets::secondary_button(
                            "slideover-rescan",
                            crate::i18n::t(lang, "resources.rescan"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.rescan_storage_action(cx);
                            },
                        )),
                    )
                    .child(
                        widgets::secondary_button(
                            "slideover-preview",
                            crate::i18n::t(lang, "storage.preview"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.preview_cleanup(cx);
                            },
                        )),
                    )
                    .child(
                        widgets::danger_button(
                            "slideover-cleanup",
                            crate::i18n::t(lang, "resources.cleanup"),
                            &theme,
                        )
                        .when(self.paths.is_none(), |style| style.opacity(0.5))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.request_cleanup(cx);
                            },
                        )),
                    ),
            )
            .child(caption(crate::i18n::t(lang, "storage.caption"), &theme));
        if self.paths.is_none() {
            column = column.child(card::status_row(
                crate::i18n::t(lang, "settings.paths"),
                crate::i18n::t(lang, "resources.dir_unavailable"),
                &theme,
            ));
        }
        for usage in &self.storage_usage {
            column = column.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(card::status_row(
                        usage.category.label(),
                        crate::i18n::t(lang, "storage.usage_row")
                            .replacen("{}", &widgets::format_bytes(usage.bytes), 1)
                            .replacen("{}", &usage.files.to_string(), 1)
                            .replacen(
                                "{}",
                                if usage.exists {
                                    ""
                                } else {
                                    crate::i18n::t(lang, "resources.not_created")
                                },
                                1,
                            ),
                        &theme,
                    ))
                    .child(div().px(px(4.)).child(caption(
                        widgets::truncate(&usage.path.display().to_string(), 56),
                        &theme,
                    ))),
            );
        }
        column.into_any_element()
    }

    fn notifications_slideover_body(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut column = div().flex().flex_col().gap(px(8.));
        column = column.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(
                            crate::i18n::t(lang, "notifications.summary")
                                .replacen("{}", &self.notifications.len().to_string(), 1)
                                .replacen("{}", &self.unread_notification_count().to_string(), 1),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            widgets::ghost_button_with_icon(
                                "notifications-read",
                                Icon::Check,
                                crate::i18n::t(lang, "common.mark_all_read"),
                                &theme,
                            )
                            .when(self.unread_notification_count() == 0, |style| {
                                style.opacity(0.5)
                            })
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.mark_all_notifications_read();
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            widgets::ghost_button_with_icon(
                                "notifications-clear",
                                Icon::Trash2,
                                crate::i18n::t(lang, "notifications.clear"),
                                &theme,
                            )
                            .when(self.notifications.is_empty(), |style| style.opacity(0.5))
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    let lang = this.settings.language;
                                    this.open_confirm_dialog(
                                        DialogKind::ClearNotifications,
                                        "dialog.clear_notifications.title",
                                        crate::i18n::t(lang, "dialog.clear_notifications.body")
                                            .to_string(),
                                        "common.clear",
                                        true,
                                        cx,
                                    );
                                },
                            )),
                        ),
                ),
        );
        for (index, notification) in self.notifications.clone().into_iter().enumerate() {
            let read = notification.read;
            column = column.child(
                div()
                    .id(("notification", index))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .p(px(8.))
                    .rounded_md()
                    .bg(if read {
                        theme.surface_hover
                    } else {
                        theme.surface
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        if let Some(item) = this.notifications.get_mut(index) {
                            item.read = true;
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(notification.title),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted)
                            .child(notification.detail),
                    ),
            );
        }
        if self.notifications.is_empty() {
            column = column.child(
                div()
                    .py(px(12.))
                    .flex()
                    .justify_center()
                    .child(caption(crate::i18n::t(lang, "notifications.empty"), &theme)),
            );
        }
        column.into_any_element()
    }

    fn account_slideover_body(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let signed_in = self.account.is_signed_in();
        let has_account = self.account.account().is_some();
        let tab = match self.account_tab {
            AccountTab::Profile if signed_in => AccountTab::Profile,
            AccountTab::Password if signed_in => AccountTab::Password,
            AccountTab::Login if !signed_in => AccountTab::Login,
            AccountTab::Register if !signed_in => AccountTab::Register,
            _ => {
                if signed_in {
                    AccountTab::Profile
                } else if has_account {
                    AccountTab::Login
                } else {
                    AccountTab::Register
                }
            }
        };
        let field = |label: &'static str, input: Entity<TextInput>| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .w_full()
                .min_w(px(0.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(crate::i18n::t(lang, label)),
                )
                .child(input)
        };
        let error_line = |error: &Option<String>| {
            error.as_ref().map(|err| {
                div()
                    .text_size(px(11.))
                    .text_color(theme.danger)
                    .child(err.clone())
            })
        };
        let mut root = div().flex().flex_col().gap(px(12.)).w_full().min_w(px(0.));

        if signed_in {
            if let Some(account) = self.account.account() {
                let initial = account
                    .display_name
                    .chars()
                    .next()
                    .and_then(|ch| ch.to_uppercase().next())
                    .unwrap_or('?');
                root =
                    root.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .size(px(40.))
                                    .rounded(theme.r(999.))
                                    .bg(theme.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.on_accent)
                                    .child(initial.to_string()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(account.display_name.clone()),
                                    )
                                    .child(div().text_size(px(11.)).text_color(theme.muted).child(
                                        format!("@{} · {}", account.username, account.email),
                                    )),
                            ),
                    );
            }
        }

        root = root.child(caption(crate::i18n::t(lang, "account.local_note"), &theme));

        let mut tabs = Vec::new();
        if signed_in {
            tabs.push((AccountTab::Profile, "account.tab.profile"));
            tabs.push((AccountTab::Password, "account.tab.password"));
        } else if has_account {
            tabs.push((AccountTab::Login, "account.tab.login"));
        } else {
            tabs.push((AccountTab::Register, "account.tab.register"));
            tabs.push((AccountTab::Login, "account.tab.login"));
        }
        root = root.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .flex_wrap()
                .children(
                    tabs.into_iter()
                        .enumerate()
                        .map(|(index, (tab_kind, label))| {
                            segment_button(
                                ("account-tab", index),
                                crate::i18n::t(lang, label),
                                tab == tab_kind,
                                &theme,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    this.set_account_tab(tab_kind, cx);
                                },
                            ))
                        }),
                ),
        );

        let form = match tab {
            AccountTab::Login => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .w_full()
                .min_w(px(0.))
                .child(field(
                    "account.username",
                    self.account_login_username.clone(),
                ))
                .child(field(
                    "account.password",
                    self.account_login_password.clone(),
                ))
                .children(error_line(&self.account_error))
                .child(
                    widgets::button(
                        "account-login-submit",
                        crate::i18n::t(lang, "account.tab.login"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            this.account_login(window, cx);
                        },
                    )),
                ),
            AccountTab::Register => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .w_full()
                .min_w(px(0.))
                .child(field("account.username", self.account_reg_username.clone()))
                .child(field(
                    "account.display_name",
                    self.account_reg_display_name.clone(),
                ))
                .child(field("account.email", self.account_reg_email.clone()))
                .child(field("account.password", self.account_reg_password.clone()))
                .child(caption(
                    crate::i18n::t(lang, "account.err.password"),
                    &theme,
                ))
                .child(field(
                    "account.confirm_password",
                    self.account_reg_confirm.clone(),
                ))
                .children(error_line(&self.account_error))
                .child(
                    widgets::button(
                        "account-register-submit",
                        crate::i18n::t(lang, "account.register"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            this.account_register(window, cx);
                        },
                    )),
                ),
            AccountTab::Profile => {
                let username = self
                    .account
                    .account()
                    .map(|a| a.username.clone())
                    .unwrap_or_default();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .w_full()
                    .min_w(px(0.))
                    .child(card::status_row(
                        crate::i18n::t(lang, "account.username"),
                        username,
                        &theme,
                    ))
                    .child(field(
                        "account.display_name",
                        self.account_profile_name.clone(),
                    ))
                    .child(field("account.email", self.account_profile_email.clone()))
                    .children(error_line(&self.account_error))
                    .child(
                        widgets::button(
                            "account-profile-save",
                            crate::i18n::t(lang, "account.save_profile"),
                            &theme,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.account_save_profile(window, cx);
                            },
                        )),
                    )
            }
            AccountTab::Password => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .w_full()
                .min_w(px(0.))
                .child(field(
                    "account.current_password",
                    self.account_current_password.clone(),
                ))
                .child(field(
                    "account.new_password",
                    self.account_new_password.clone(),
                ))
                .child(field(
                    "account.confirm_password",
                    self.account_confirm_password.clone(),
                ))
                .children(error_line(&self.account_error))
                .child(
                    widgets::button(
                        "account-password-submit",
                        crate::i18n::t(lang, "account.change_password"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            this.account_change_password(window, cx);
                        },
                    )),
                ),
        };
        root = root.child(form);

        if signed_in {
            root = root.child(
                div().pt(px(4.)).child(
                    widgets::ghost_button(
                        "account-logout",
                        crate::i18n::t(lang, "account.logout"),
                        &theme,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            let lang = this.settings.language;
                            this.open_confirm_dialog(
                                DialogKind::AccountLogout,
                                "dialog.logout.title",
                                crate::i18n::t(lang, "dialog.logout.body").to_string(),
                                "dialog.logout.confirm",
                                true,
                                cx,
                            );
                        },
                    )),
                ),
            );
        }

        root.into_any_element()
    }

    fn demo_slideover_body(&self, theme: &Theme) -> AnyElement {
        let theme = *theme;
        let lang = self.settings.language;
        let mut column = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(lang, "demo.body")),
            )
            .child(card::status_row(
                crate::i18n::t(lang, "demo.layer_priority"),
                crate::i18n::t(lang, "demo.layer_priority_value"),
                &theme,
            ))
            .child(card::status_row(
                crate::i18n::t(lang, "demo.width"),
                crate::i18n::t(lang, "demo.width_value"),
                &theme,
            ))
            .child(card::status_row(
                crate::i18n::t(lang, "demo.dismiss"),
                crate::i18n::t(lang, "demo.dismiss_value"),
                &theme,
            ));
        for index in 1..=4 {
            column = column.child(card::status_row(
                crate::i18n::t(lang, "demo.row").replacen("{}", &index.to_string(), 1),
                crate::i18n::t(lang, "demo.row_detail"),
                &theme,
            ));
        }
        column.into_any_element()
    }
}

fn heading(text: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    typography::heading(text, theme)
}

fn caption(text: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    typography::caption(text, theme)
}

fn palette_item(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    item_id: &'static str,
    theme: &Theme,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let theme = *theme;
    div()
        .id(id)
        .role(Role::Button)
        .h(px(32.))
        .px(px(10.))
        .rounded(theme.r(8.))
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(theme.text)
        .hover(move |style| style.bg(theme.surface_hover))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.select_palette_item(item_id, window, cx);
        }))
        .child(label.into())
}

fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

fn current_version() -> Version {
    Version::parse(APP_VERSION).unwrap_or(Version {
        major: 0,
        minor: 1,
        patch: 0,
        prerelease: None,
    })
}

fn screen_icon(screen: Screen) -> Icon {
    match screen {
        Screen::Overview => Icon::House,
        Screen::AppManager => Icon::Package,
        Screen::DataManager => Icon::HardDrive,
        Screen::WindowsCare => Icon::Wrench,
        Screen::LicenseCenter => Icon::ShieldCheck,
        Screen::TelegramDrive => Icon::HardDrive,
        Screen::YtDlp => Icon::Rocket,
        Screen::Updates => Icon::RefreshCw,
        Screen::Resources => Icon::FolderOpen,
        Screen::Settings => Icon::Settings,
        Screen::Components => Icon::Blocks,
    }
}

fn screen_i18n_key(screen: Screen) -> &'static str {
    crate::modules::module_meta(screen.module_id()).nav_i18n_key
}

fn task_status_color(status: &crate::services::task::TaskState, theme: &Theme) -> Hsla {
    match status {
        crate::services::task::TaskState::Queued => theme.muted,
        crate::services::task::TaskState::Running { .. } => theme.accent,
        crate::services::task::TaskState::Completed => theme.success,
        crate::services::task::TaskState::Cancelled => theme.muted,
        crate::services::task::TaskState::Failed(_) => theme.danger,
    }
}

fn task_status_label(status: &crate::services::task::TaskState, lang: Language) -> &'static str {
    match status {
        crate::services::task::TaskState::Queued => crate::i18n::t(lang, "task.status.queued"),
        crate::services::task::TaskState::Running { .. } => {
            crate::i18n::t(lang, "task.status.running")
        }
        crate::services::task::TaskState::Completed => {
            crate::i18n::t(lang, "task.status.completed")
        }
        crate::services::task::TaskState::Cancelled => {
            crate::i18n::t(lang, "task.status.cancelled")
        }
        crate::services::task::TaskState::Failed(_) => crate::i18n::t(lang, "task.status.failed"),
    }
}

fn task_progress(status: &crate::services::task::TaskState) -> f32 {
    match status {
        crate::services::task::TaskState::Queued => 0.0,
        crate::services::task::TaskState::Running { progress } => *progress,
        crate::services::task::TaskState::Completed => 1.0,
        crate::services::task::TaskState::Cancelled => 0.0,
        crate::services::task::TaskState::Failed(_) => 0.0,
    }
}

fn update_phase_color(phase: UpdatePhase, theme: &Theme) -> Hsla {
    match phase {
        UpdatePhase::Idle | UpdatePhase::UpToDate | UpdatePhase::Deferred => theme.muted,
        UpdatePhase::Checking
        | UpdatePhase::UpdateAvailable
        | UpdatePhase::Downloading
        | UpdatePhase::Verifying
        | UpdatePhase::ReadyToInstall => theme.accent,
        UpdatePhase::WaitingForRestart | UpdatePhase::Installing | UpdatePhase::Relaunching => {
            theme.warning
        }
        UpdatePhase::CheckFailed
        | UpdatePhase::DownloadFailed
        | UpdatePhase::VerificationFailed
        | UpdatePhase::InstallFailed => theme.danger,
    }
}

fn segment_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    theme: &Theme,
) -> gpui_kit::component::button::Button {
    form::segment_button(id, label, active, theme)
}

fn setting_switch_row(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    switch: impl IntoElement,
    theme: &Theme,
) -> impl IntoElement {
    let theme = *theme;
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.))
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(title.into()),
                )
                .child(caption(description, &theme)),
        )
        .child(switch)
}

fn task_job_actions(
    job: &crate::services::task::TaskSnapshot,
    theme: &Theme,
    lang: Language,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let theme = *theme;
    let id = job.id;
    let mut actions = div().flex().items_center().gap(px(6.));
    match &job.state {
        crate::services::task::TaskState::Queued
        | crate::services::task::TaskState::Running { .. } => {
            actions = actions.child(
                widgets::icon_button(
                    ("task-cancel", id),
                    Icon::X,
                    crate::i18n::t(lang, "common.cancel"),
                    &theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.open_cancel_task_dialog(id, cx);
                })),
            );
        }
        _ => {}
    }
    actions
}

fn progress_row(
    title: impl Into<gpui::SharedString>,
    status: impl Into<gpui::SharedString>,
    progress: f32,
    color: gpui::Hsla,
    theme: &crate::components::theme::Theme,
) -> gpui::Div {
    let theme = *theme;
    gpui::div()
        .flex()
        .flex_col()
        .gap(gpui::px(4.))
        .child(
            gpui::div()
                .text_size(gpui::px(12.))
                .text_color(theme.text)
                .child(title.into()),
        )
        .child(
            gpui::div()
                .text_size(gpui::px(10.))
                .text_color(theme.muted)
                .child(status.into()),
        )
        .child(crate::components::widgets::progress_bar(
            "progress-row",
            progress,
            color,
            theme.surface,
            &theme,
        ))
}