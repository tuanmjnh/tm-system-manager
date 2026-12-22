use std::time::Duration;

use gpui::{
    actions, anchored, deferred, div, linear_color_stop, linear_gradient, point, prelude::*, px,
    relative, Anchor, AnyElement, ClickEvent, Context, Entity, FocusHandle, Focusable, FontWeight,
    Hsla, MouseButton, MouseDownEvent, PathPromptOptions, Pixels, Point, Render, Role,
    ScrollHandle, SharedString, Subscription, Window, WindowAppearance,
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
            NavTarget::Screen(Screen::WindowsCare),
            NavTarget::Screen(Screen::LicenseCenter),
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
    YtDlp,
    Updates,
    Resources,
    Settings,
    #[allow(dead_code)]
    Components,
}

impl Screen {
    const ALL: [Screen; 10] = [
        Screen::Overview,
        Screen::AppManager,
        Screen::DataManager,
        Screen::WindowsCare,
        Screen::LicenseCenter,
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
    DataManagerConfig,
    WindowsCareConfig,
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
    data_manager: crate::modules::data_manager::DataManagerSnapshot,
    windows_care: crate::modules::windows_care::WindowsCareSnapshot,
    license_center: crate::modules::license_center::LicenseSnapshot,
    paths: Option<AppPaths>,
    settings: Settings,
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
        let update_install_rx = Some(update_service.subscribe_install());

        let window_maximized = window.is_maximized();
        let viewport_width = window.viewport_size().width.as_f32();
        let mut view = Self {
            focus_handle: focus_handle.clone(),
            content_scroll: ScrollHandle::new(),
            slideover_scroll: ScrollHandle::new(),
            slideover_scroll_kind: None,
            screen: Screen::Overview,
            app_manager: crate::modules::app_manager::AppManagerSnapshot::default(),
            data_manager: crate::modules::data_manager::DataManagerSnapshot::default(),
            windows_care: crate::modules::windows_care::WindowsCareSnapshot::default(),
            license_center: crate::modules::license_center::LicenseSnapshot::default(),
            paths,
            settings: settings.clone(),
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
                let mut changed = false;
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
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    (
                        crate::modules::app_manager::AppManagerSnapshot::load_native(),
                        crate::modules::data_manager::DataManagerSnapshot::load_native(),
                        crate::modules::windows_care::WindowsCareSnapshot::load_native(),
                        crate::modules::license_center::LicenseSnapshot::load_native(),
                    )
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.app_manager = loaded.0;
                view.data_manager = loaded.1;
                view.windows_care = loaded.2;
                view.license_center = loaded.3;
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
        if self.doc_modal.is_some() {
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
        self.data_manager = crate::modules::data_manager::DataManagerSnapshot::load_native();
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
        self.push_toast(kind, message);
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
                SlideoverKind::DataManagerConfig => (
                    crate::i18n::t(lang, "nav.data_manager"),
                    crate::i18n::t(lang, "module.settings_subtitle"),
                ),
                SlideoverKind::WindowsCareConfig => (
                    crate::i18n::t(lang, "nav.windows_care"),
                    crate::i18n::t(lang, "module.settings_subtitle"),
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
        crate::layout::status_bar::render(FOOTER_HEIGHT, status_line, &storage_hint, theme)
    }

    fn content(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        match self.screen {
            Screen::Overview => self.overview_screen(theme, cx).into_any_element(),
            Screen::AppManager => self.app_manager_screen(theme, cx).into_any_element(),
            Screen::DataManager => self.data_manager_screen(theme, cx).into_any_element(),
            Screen::WindowsCare => self.windows_care_screen(theme, cx).into_any_element(),
            Screen::LicenseCenter => self.license_center_screen(theme, cx).into_any_element(),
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

        let doctor_btn = widgets::icon_button(
            "app-mgr-doctor",
            Icon::ShieldCheck,
            crate::i18n::t(lang, "app_mgr.doctor_run"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.app_manager.doctor = Some(crate::modules::app_manager::run_native_doctor());
            cx.notify();
        }));

        let refresh_btn = widgets::icon_button(
            "app-mgr-refresh",
            Icon::RefreshCw,
            crate::i18n::t(lang, "common.refresh"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            let prev_doctor = this.app_manager.doctor.take();
            this.app_manager = crate::modules::app_manager::AppManagerSnapshot::load_native();
            this.app_manager.doctor = prev_doctor;
            cx.notify();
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

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(doctor_btn)
            .child(config_btn)
            .child(refresh_btn)
            .into_any_element();

        let reg_text = snap
            .registry_file
            .as_ref()
            .map(|p| widgets::truncate(&p.display().to_string(), 42))
            .unwrap_or_else(|| "—".to_string());
        let set_text = snap
            .settings_file
            .as_ref()
            .map(|p| widgets::truncate(&p.display().to_string(), 42))
            .unwrap_or_else(|| "—".to_string());

        let stat_tile = |label: &'static str, value: SharedString, accent: bool| {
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

        let tiles = vec![
            stat_tile(
                "app_mgr.registered_count",
                format!(
                    "{} ({})",
                    snap.apps.len(),
                    crate::i18n::t(lang, "app_mgr.schema_label")
                        .replace("{}", &snap.schema_version.to_string())
                )
                .into(),
                true,
            ),
            stat_tile("app_mgr.registry_path", reg_text.into(), false),
            stat_tile("app_mgr.settings_path", set_text.into(), false),
        ];

        let mut root = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(header_actions),
            ))
            .child(crate::components::bento_grid::render(3, tiles));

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

        if snap.apps.is_empty() {
            root = root.child(crate::components::empty_state::view(
                Icon::Package,
                crate::i18n::t(lang, "app_mgr.empty_title"),
                crate::i18n::t(lang, "app_mgr.empty_desc"),
                None,
                &theme,
            ));
        } else {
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

        if !snap.ports.is_empty() {
            let port_tiles: Vec<AnyElement> = snap
                .ports
                .iter()
                .map(|probe| {
                    let label = if probe.in_use {
                        crate::i18n::t(lang, "app_mgr.port_in_use")
                    } else {
                        crate::i18n::t(lang, "app_mgr.port_free")
                    };
                    widgets::card(&theme)
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .p(px(12.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(format!(":{}", probe.port)),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if probe.in_use {
                                    theme.warning
                                } else {
                                    theme.success
                                })
                                .child(label),
                        )
                        .into_any_element()
                })
                .collect();
            root = root
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(crate::i18n::t(lang, "app_mgr.ports_heading")),
                )
                .child(crate::components::bento_grid::render(4, port_tiles));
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

    fn data_manager_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(crate::modules::ModuleId::DataManager);
        let snap = &self.data_manager;

        let refresh_btn = widgets::icon_button(
            "data-mgr-refresh",
            Icon::RefreshCw,
            crate::i18n::t(lang, "common.refresh"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.data_manager = crate::modules::data_manager::DataManagerSnapshot::load_native();
            cx.notify();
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

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.))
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

        let stat_tile = |label: &'static str, value: SharedString, accent: bool| {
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

        let tiles = vec![
            stat_tile(
                "data_mgr.providers_count",
                crate::modules::data_manager::BUILT_IN_PROVIDERS
                    .len()
                    .to_string()
                    .into(),
                true,
            ),
            stat_tile("data_mgr.db_status", db_status.into(), false),
            stat_tile("data_mgr.data_dir", dir_text.into(), false),
        ];

        let mut provider_list = div().flex().flex_col().gap(px(8.));
        for p in crate::modules::data_manager::BUILT_IN_PROVIDERS {
            let status_key = if p.native_adapter_ready {
                "data_mgr.adapter_ready"
            } else {
                "data_mgr.adapter_pending"
            };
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
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if p.native_adapter_ready {
                                theme.success
                            } else {
                                theme.muted
                            })
                            .child(crate::i18n::t(lang, status_key)),
                    ),
            );
        }

        let mut root = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(header_actions),
            ))
            .child(crate::components::bento_grid::render(3, tiles))
            .child(provider_list);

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
            root = root.child(section);
        }

        root
    }

    fn windows_care_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(crate::modules::ModuleId::WindowsCare);
        let snap = &self.windows_care;

        let refresh_btn = widgets::icon_button(
            "win-care-refresh",
            Icon::RefreshCw,
            crate::i18n::t(lang, "common.refresh"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.windows_care = crate::modules::windows_care::WindowsCareSnapshot::load_native();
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
            .child(wc_config_btn)
            .child(refresh_btn)
            .into_any_element();

        let stat_tile = |label: &'static str, value: SharedString, accent: bool| {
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

        let tiles = vec![
            stat_tile(
                "win_care.host",
                format!("{} ({})", snap.hostname, snap.username).into(),
                false,
            ),
            stat_tile(
                "win_care.platform",
                format!("{} · {}", snap.os, snap.arch).into(),
                false,
            ),
            stat_tile(
                "win_care.cpu_cores",
                snap.cpu_cores.to_string().into(),
                true,
            ),
        ];

        let mut list = div().flex().flex_col().gap(px(8.)).child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(crate::i18n::t(lang, "win_care.cleanup_preview")),
        );

        for row in &snap.cleanup_preview {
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
                                    .child(row.spec.name),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted)
                                    .child(widgets::truncate(&path_display, 72)),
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
                                    .text_color(if row.spec.requires_admin {
                                        theme.warning
                                    } else {
                                        theme.success
                                    })
                                    .child(privilege_label),
                            )
                            .child(div().text_size(px(10.)).text_color(theme.muted).child(
                                if row.exists {
                                    "exists"
                                } else {
                                    "special / missing"
                                },
                            )),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(wc_header_actions),
            ))
            .child(crate::components::bento_grid::render(3, tiles))
            .child(list)
    }

    fn license_center_screen(&mut self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *theme;
        let lang = self.settings.language;
        let meta = crate::modules::module_meta(crate::modules::ModuleId::LicenseCenter);
        let snap = &self.license_center;

        let refresh_btn = widgets::icon_button(
            "license-refresh",
            Icon::RefreshCw,
            crate::i18n::t(lang, "common.refresh"),
            &theme,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.license_center = crate::modules::license_center::LicenseSnapshot::load_native();
            cx.notify();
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

        let stat_tile = |label: &'static str, value: SharedString, accent: bool| {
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

        let tiles = vec![
            stat_tile("license.edition", snap.windows_product.clone().into(), true),
            stat_tile(
                "license.version",
                snap.windows_version.clone().into(),
                false,
            ),
            stat_tile("license.build", snap.windows_build.clone().into(), false),
        ];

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
            for product in &snap.office_products {
                office_section = office_section.child(
                    widgets::card(&theme).p(px(12.)).child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(product.clone()),
                    ),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(crate::components::page_header::render(
                crate::i18n::t(lang, meta.nav_i18n_key),
                Some(crate::i18n::t(lang, meta.description_i18n_key).into()),
                &theme,
                Some(lic_header_actions),
            ))
            .child(crate::components::bento_grid::render(3, tiles))
            .child(office_section)
            .child(guidance_list)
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
        let storage_bytes: u64 = self.storage_usage.iter().map(|usage| usage.bytes).sum();
        let latest = self.resources.latest();
        let cpu = latest.map(|sample| sample.cpu_percent).unwrap_or(0.0);
        let memory = latest.map(|sample| sample.memory_mb).unwrap_or(0.0);
        let update_detail = match self.updates.release() {
            Some(release) => crate::i18n::t(lang, "overview.updates_available")
                .replacen("{}", &release.version.to_string(), 1)
                .replacen("{}", self.updates.channel().label(), 1),
            None => crate::i18n::t(lang, "overview.updates_channel").replacen(
                "{}",
                self.updates.channel().label(),
                1,
            ),
        };

        let metrics = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(12.))
            .child(card::metric(
                crate::i18n::t(lang, "overview.downloads"),
                crate::i18n::t(lang, "overview.downloads_active").replacen(
                    "{}",
                    &self.downloads.active_count().to_string(),
                    1,
                ),
                crate::i18n::t(lang, "overview.downloads_detail")
                    .replacen("{}", &self.downloads.completed_count().to_string(), 1)
                    .replacen("{}", &self.downloads.jobs().len().to_string(), 1),
                &theme,
            ))
            .child(card::metric(
                crate::i18n::t(lang, "overview.task_queue"),
                crate::i18n::t(lang, "overview.task_running").replacen(
                    "{}",
                    &self.task_running_count().to_string(),
                    1,
                ),
                crate::i18n::t(lang, "overview.task_detail")
                    .replacen(
                        "{:.0}",
                        &format!("{:.0}", self.task_overall_progress() * 100.0),
                        1,
                    )
                    .replacen("{}", &self.task_completed_count().to_string(), 1),
                &theme,
            ))
            .child(card::metric(
                crate::i18n::t(lang, "overview.updates"),
                self.updates.phase().label(),
                update_detail,
                &theme,
            ))
            .child(card::metric(
                crate::i18n::t(lang, "overview.app_storage"),
                widgets::format_bytes(storage_bytes),
                crate::i18n::t(lang, "overview.storage_tracked").replacen(
                    "{}",
                    &self.storage_usage.len().to_string(),
                    1,
                ),
                &theme,
            ))
            .child(card::metric(
                crate::i18n::t(lang, "overview.cpu_demo"),
                format!("{cpu:.0}%"),
                crate::i18n::t(lang, "overview.cpu_detail")
                    .replacen("{:.0}", &format!("{:.0}", self.resources.peak_cpu()), 1)
                    .replacen("{}", &self.resources.cores().to_string(), 1),
                &theme,
            ))
            .child(card::metric(
                crate::i18n::t(lang, "overview.memory_demo"),
                format!("{memory:.0} MB"),
                crate::i18n::t(lang, "overview.memory_detail").replacen(
                    "{:.0}",
                    &format!("{:.0}", self.resources.peak_memory()),
                    1,
                ),
                &theme,
            ));

        let batch_card = self.task_panel(&theme, cx);

        let info_row = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(card::info_panel(
                crate::i18n::t(lang, "overview.info_rust_title"),
                crate::i18n::t(lang, "overview.info_rust_body"),
                &theme,
            ))
            .child(card::info_panel(
                crate::i18n::t(lang, "overview.info_services_title"),
                crate::i18n::t(lang, "overview.info_services_body"),
                &theme,
            ))
            .child(card::info_panel(
                crate::i18n::t(lang, "overview.info_overlays_title"),
                crate::i18n::t(lang, "overview.info_overlays_body"),
                &theme,
            ));

        // Bento layout: a wide task tile next to a stacked info column.
        let bento = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_start()
            .gap(px(12.))
            .child(div().flex_1().min_w(px(420.)).child(batch_card))
            .child(
                div()
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(info_row),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(metrics)
            .child(bento)
    }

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
        let mut section = div().flex().flex_col().gap(px(16.));

        section = section.child(
            div()
                .p(px(12.))
                .rounded(theme.r(10.))
                .bg(theme.warning_bg())
                .border_1()
                .border_color(theme.warning)
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.warning)
                        .child(crate::i18n::t(lang, "resources.demo_title")),
                )
                .child(caption(
                    crate::i18n::t(lang, "resources.demo_caption"),
                    &theme,
                )),
        );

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
                    format!("{memory:.0} MB"),
                    crate::i18n::t(lang, "resources.memory_detail")
                        .replacen(
                            "{:.0}",
                            &format!("{:.0}", self.resources.average_memory()),
                            1,
                        )
                        .replacen("{:.0}", &format!("{:.0}", self.resources.peak_memory()), 1),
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
            storage = storage.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(card::status_row(
                        usage.category.label(),
                        crate::i18n::t(lang, "resources.usage_row")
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
                            )
                            .replacen(
                                "{}",
                                if usage.category.is_cleanup_eligible() {
                                    crate::i18n::t(lang, "resources.cleanup_eligible")
                                } else {
                                    crate::i18n::t(lang, "resources.preserved")
                                },
                                1,
                            ),
                        &theme,
                    ))
                    .child(div().px(px(4.)).child(caption(
                        widgets::truncate(&usage.path.display().to_string(), 72),
                        &theme,
                    ))),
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
            SlideoverKind::AppManagerConfig => self.app_manager_config_slideover_body(theme),
            SlideoverKind::DataManagerConfig => self.data_manager_config_slideover_body(theme),
            SlideoverKind::WindowsCareConfig => self.windows_care_config_slideover_body(theme),
            SlideoverKind::LicenseCenterConfig => self.license_center_config_slideover_body(theme),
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

    fn app_manager_config_slideover_body(&self, theme: &Theme) -> AnyElement {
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
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "app_mgr.registry_path").into(),
                reg.into(),
                theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "app_mgr.settings_path").into(),
                set.into(),
                theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "info.schema").into(),
                format!("v{}", snap.schema_version).into(),
                theme,
            ))
            .into_any_element()
    }

    fn data_manager_config_slideover_body(&self, theme: &Theme) -> AnyElement {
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
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "data_mgr.data_dir").into(),
                dir.into(),
                theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "data_mgr.db_status").into(),
                db.into(),
                theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "info.security").into(),
                crate::i18n::t(lang, "data_mgr.secrets_note").into(),
                theme,
            ))
            .into_any_element()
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

    fn license_center_config_slideover_body(&self, theme: &Theme) -> AnyElement {
        let lang = self.settings.language;
        let snap = &self.license_center;
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "info.source").into(),
                snap.activation_source.into(),
                theme,
            ))
            .child(Self::info_kv_card(
                crate::i18n::t(lang, "info.policy").into(),
                crate::i18n::t(lang, "info.policy_body").into(),
                theme,
            ))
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
