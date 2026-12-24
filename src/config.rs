use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SidebarMode {
    Hidden,
    Autohide,
    Compact,
    Expanded,
}

impl Default for SidebarMode {
    fn default() -> Self {
        SidebarMode::Expanded
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    #[serde(default)]
    pub sidebar_mode: SidebarMode,
    #[serde(default = "default_homepage")]
    pub homepage: String,
    #[serde(default = "default_homepage")]
    pub new_tab_url: String,
    #[serde(default = "default_search_engine")]
    pub search_engine: String,
    #[serde(default = "default_true")]
    pub restore_session: bool,
    #[serde(default = "default_true")]
    pub show_bookmarks_bar: bool,
    #[serde(default = "default_bookmarks_bar_mode")]
    pub bookmarks_bar_mode: String,
    #[serde(default = "default_true")]
    pub show_other_bookmarks: bool,
    #[serde(default)]
    pub devtools_bottom: bool,
    #[serde(default = "default_devtools_width")]
    pub devtools_width: f32,
    #[serde(default = "default_devtools_height")]
    pub devtools_height: f32,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_true")]
    pub auto_download_updates: bool,
    #[serde(default)]
    pub last_seen_version: String,
}

fn default_devtools_width() -> f32 {
    460.0
}

fn default_devtools_height() -> f32 {
    310.0
}

fn default_bookmarks_bar_mode() -> String {
    "newtab".to_string()
}

fn default_homepage() -> String {
    "ixo://start".to_string()
}

fn default_search_engine() -> String {
    "https://search.brave.com/search?q={}".to_string()
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            sidebar_mode: SidebarMode::default(),
            homepage: default_homepage(),
            new_tab_url: default_homepage(),
            search_engine: default_search_engine(),
            restore_session: true,
            show_bookmarks_bar: true,
            bookmarks_bar_mode: default_bookmarks_bar_mode(),
            show_other_bookmarks: true,
            devtools_bottom: false,
            devtools_width: default_devtools_width(),
            devtools_height: default_devtools_height(),
            onboarding_completed: false,
            auto_check_updates: true,
            auto_download_updates: true,
            last_seen_version: String::new(),
        }
    }
}

fn default_sidebar_expanded_width() -> f32 {
    224.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidebarConfig {
    #[serde(default)]
    pub expand_on_hover: bool,
    #[serde(default)]
    pub position_right: bool,
    #[serde(default)]
    pub horizontal_rail_open: bool,
    #[serde(default = "default_sidebar_expanded_width")]
    pub expanded_width: f32,
    #[serde(default = "default_true")]
    pub show_bookmarks: bool,
    #[serde(default = "default_true")]
    pub show_history: bool,
    #[serde(default = "default_true")]
    pub show_passwords: bool,
    #[serde(default = "default_true")]
    pub show_downloads: bool,
    #[serde(default = "default_true")]
    pub show_web_panels: bool,
    #[serde(default = "default_true")]
    pub show_scratchpad: bool,
    #[serde(default = "default_true")]
    pub show_ai: bool,
    #[serde(default = "default_true")]
    pub show_reminders: bool,
    #[serde(default = "default_true")]
    pub compact_tools_menu: bool,
    #[serde(default = "default_true")]
    pub utilities_in_topbar: bool,
}

impl Default for SidebarConfig {
    fn default() -> Self {
        Self {
            expand_on_hover: false,
            position_right: false,
            horizontal_rail_open: false,
            expanded_width: default_sidebar_expanded_width(),
            show_bookmarks: true,
            show_history: true,
            show_passwords: true,
            show_downloads: true,
            show_web_panels: true,
            show_scratchpad: true,
            show_ai: true,
            show_reminders: true,
            compact_tools_menu: true,
            utilities_in_topbar: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchEngineEntry {
    pub name: String,
    pub keyword: String,
    pub url_template: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

pub fn default_search_engines() -> Vec<SearchEngineEntry> {
    vec![
        SearchEngineEntry {
            name: "Brave Search".to_string(),
            keyword: "@brave".to_string(),
            url_template: "https://search.brave.com/search?q={}".to_string(),
            enabled: true,
        },
        SearchEngineEntry {
            name: "Google".to_string(),
            keyword: "@google".to_string(),
            url_template: "https://www.google.com/search?q={}".to_string(),
            enabled: true,
        },
        SearchEngineEntry {
            name: "DuckDuckGo".to_string(),
            keyword: "@ddg".to_string(),
            url_template: "https://duckduckgo.com/?q={}".to_string(),
            enabled: true,
        },
        SearchEngineEntry {
            name: "Bing".to_string(),
            keyword: "@bing".to_string(),
            url_template: "https://www.bing.com/search?q={}".to_string(),
            enabled: true,
        },
        SearchEngineEntry {
            name: "Perplexity".to_string(),
            keyword: "@perplexity".to_string(),
            url_template: "https://www.perplexity.ai/search?q={}".to_string(),
            enabled: true,
        },
        SearchEngineEntry {
            name: "Wikipedia".to_string(),
            keyword: "@wiki".to_string(),
            url_template: "https://en.wikipedia.org/wiki/Special:Search?search={}".to_string(),
            enabled: true,
        },
    ]
}

fn default_two() -> usize {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartpageConfig {
    #[serde(default = "default_wallpaper")]
    pub wallpaper: String,
    #[serde(default)]
    pub custom_wallpapers: Vec<String>,
    #[serde(default = "default_true")]
    pub show_logo: bool,
    #[serde(default = "default_true")]
    pub show_search: bool,
    #[serde(default = "default_true")]
    pub show_shortcuts: bool,
    #[serde(default = "default_two")]
    pub shortcut_rows: usize,
    #[serde(default)]
    pub show_recent_activity: bool,
    #[serde(default = "default_true")]
    pub recent_visited: bool,
    #[serde(default = "default_true")]
    pub recent_bookmarks: bool,
    #[serde(default = "default_true")]
    pub recent_download: bool,
}

fn default_wallpaper() -> String {
    "bg2".to_string()
}

impl Default for StartpageConfig {
    fn default() -> Self {
        Self {
            wallpaper: default_wallpaper(),
            custom_wallpapers: Vec::new(),
            show_logo: true,
            show_search: true,
            show_shortcuts: true,
            shortcut_rows: 2,
            show_recent_activity: false,
            recent_visited: true,
            recent_bookmarks: true,
            recent_download: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchConfig {
    #[serde(default = "default_search_engines")]
    pub engines: Vec<SearchEngineEntry>,
    #[serde(default = "default_true")]
    pub suggest_history: bool,
    #[serde(default = "default_true")]
    pub suggest_bookmarks: bool,
    #[serde(default = "default_true")]
    pub suggest_open_tabs: bool,
    #[serde(default = "default_true")]
    pub suggest_shortcuts: bool,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            engines: default_search_engines(),
            suggest_history: true,
            suggest_bookmarks: true,
            suggest_open_tabs: true,
            suggest_shortcuts: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceConfig {
    #[serde(default = "default_max_active_tabs")]
    pub max_active_tabs: usize,
    #[serde(default = "default_hibernate_after_minutes")]
    pub hibernate_after_minutes: u64,
    #[serde(default = "default_true")]
    pub keep_audio_awake: bool,
    #[serde(default = "default_true")]
    pub keep_pinned_awake: bool,
    #[serde(default = "default_true")]
    pub hardware_acceleration: bool,
    #[serde(default = "default_true")]
    pub zero_copy_gpu: bool,
    #[serde(default = "default_true")]
    pub smooth_scrolling: bool,
    #[serde(
        default = "default_scroll_speed",
        deserialize_with = "deserialize_scroll_speed"
    )]
    pub scroll_speed: f32,
    #[serde(default)]
    pub eco_mode: bool,
    #[serde(default = "default_true")]
    pub auto_eco_on_battery: bool,
    #[serde(default)]
    pub low_ram_shared_renderer: bool,
    #[serde(default)]
    pub never_hibernate_hosts: Vec<String>,
}

pub const SCROLL_SPEED_MIN: f32 = 0.5;
pub const SCROLL_SPEED_MAX: f32 = 2.0;
pub const SCROLL_SPEED_DEFAULT: f32 = 1.0;

pub fn clamp_scroll_speed(speed: f32) -> f32 {
    if !speed.is_finite() {
        SCROLL_SPEED_DEFAULT
    } else {
        speed.clamp(SCROLL_SPEED_MIN, SCROLL_SPEED_MAX)
    }
}

fn default_scroll_speed() -> f32 {
    SCROLL_SPEED_DEFAULT
}

fn deserialize_scroll_speed<'de, D>(deserializer: D) -> Result<f32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = f32::deserialize(deserializer)?;
    Ok(clamp_scroll_speed(value))
}

fn default_max_active_tabs() -> usize {
    3
}

fn default_hibernate_after_minutes() -> u64 {
    3
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            max_active_tabs: default_max_active_tabs(),
            hibernate_after_minutes: default_hibernate_after_minutes(),
            keep_audio_awake: true,
            keep_pinned_awake: true,
            hardware_acceleration: true,
            zero_copy_gpu: true,
            smooth_scrolling: true,
            scroll_speed: default_scroll_speed(),
            eco_mode: false,
            auto_eco_on_battery: true,
            low_ram_shared_renderer: false,
            never_hibernate_hosts: Vec::new(),
        }
    }
}

fn default_tracking_protection() -> String {
    "standard".to_string()
}

fn default_history_mode() -> String {
    "remember".to_string()
}

fn default_doh_mode() -> String {
    "cloudflare".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyConfig {
    #[serde(default = "default_true")]
    pub adblock_enabled: bool,
    #[serde(default = "default_tracking_protection")]
    pub tracking_protection: String,
    #[serde(default = "default_true")]
    pub send_dnt_gpc: bool,
    #[serde(default)]
    pub https_only: bool,
    #[serde(default)]
    pub clear_cookies_on_close: bool,
    #[serde(default = "default_history_mode")]
    pub history_mode: String,
    #[serde(default = "default_doh_mode")]
    pub doh_mode: String,
    #[serde(default)]
    pub doh_custom_url: String,
    #[serde(default = "default_true")]
    pub ask_save_passwords: bool,
    #[serde(default = "default_true")]
    pub autofill_passwords: bool,
    #[serde(default)]
    pub never_save_origins: Vec<String>,
    #[serde(default)]
    pub primary_password_hash: String,
    #[serde(default = "default_true")]
    pub enable_drm: bool,
    /// Warn before opening sites on the public phishing / malware blocklists.
    #[serde(default = "default_true")]
    pub threat_protection: bool,
    /// Check finished downloads for malware.
    #[serde(default = "default_true")]
    pub scan_downloads: bool,
    /// The user's own VirusTotal API key. Empty means local checks only.
    #[serde(default)]
    pub virustotal_api_key: String,
}

impl Default for PrivacyConfig {
    fn default() -> Self {
        Self {
            adblock_enabled: true,
            tracking_protection: default_tracking_protection(),
            send_dnt_gpc: true,
            https_only: false,
            clear_cookies_on_close: false,
            history_mode: default_history_mode(),
            doh_mode: default_doh_mode(),
            doh_custom_url: String::new(),
            ask_save_passwords: true,
            autofill_passwords: true,
            never_save_origins: Vec::new(),
            primary_password_hash: String::new(),
            enable_drm: true,
            threat_protection: true,
            scan_downloads: true,
            virustotal_api_key: String::new(),
        }
    }
}

fn default_website_color_scheme() -> String {
    "dark".to_string()
}

fn default_accent_color() -> String {
    "#f97316".to_string()
}

fn default_density() -> String {
    "standard".to_string()
}

fn default_min_font_size() -> i32 {
    12
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppearanceConfig {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_font")]
    pub font: String,
    #[serde(default = "default_border_radius")]
    pub border_radius: String,
    #[serde(default = "default_blur_effect")]
    pub blur_effect: bool,
    #[serde(default)]
    pub default_zoom: f64,
    #[serde(default = "default_website_color_scheme")]
    pub website_color_scheme: String,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default = "default_density")]
    pub density: String,
    #[serde(default = "default_min_font_size")]
    pub min_font_size: i32,
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_font() -> String {
    "Inter".to_string()
}

fn default_border_radius() -> String {
    "12px".to_string()
}

fn default_blur_effect() -> bool {
    true
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            font: default_font(),
            border_radius: default_border_radius(),
            blur_effect: default_blur_effect(),
            default_zoom: 0.0,
            website_color_scheme: default_website_color_scheme(),
            accent_color: default_accent_color(),
            density: default_density(),
            min_font_size: default_min_font_size(),
        }
    }
}

fn default_turbo_segments() -> u8 {
    8
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadsConfig {
    #[serde(default)]
    pub directory: String,
    #[serde(default)]
    pub ask_where_to_save: bool,
    #[serde(default)]
    pub clear_on_exit: bool,
    #[serde(default = "default_true")]
    pub open_pdf_internally: bool,
    #[serde(default = "default_true")]
    pub turbo_download: bool,
    #[serde(default = "default_turbo_segments")]
    pub turbo_segments: u8,
}

impl Default for DownloadsConfig {
    fn default() -> Self {
        Self {
            directory: String::new(),
            ask_where_to_save: false,
            clear_on_exit: false,
            open_pdf_internally: true,
            turbo_download: true,
            turbo_segments: 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TabLayout {
    #[default]
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContainerProfile {
    pub id: String,
    pub name: String,
    pub color_hex: String,
    pub icon: String,
}

pub fn default_containers() -> Vec<ContainerProfile> {
    vec![
        ContainerProfile {
            id: "personal".to_string(),
            name: "Personal".to_string(),
            color_hex: "#3b82f6".to_string(),
            icon: "fingerprint".to_string(),
        },
        ContainerProfile {
            id: "work".to_string(),
            name: "Work".to_string(),
            color_hex: "#f97316".to_string(),
            icon: "briefcase".to_string(),
        },
        ContainerProfile {
            id: "banking".to_string(),
            name: "Banking".to_string(),
            color_hex: "#10b981".to_string(),
            icon: "dollar".to_string(),
        },
        ContainerProfile {
            id: "shopping".to_string(),
            name: "Shopping".to_string(),
            color_hex: "#d946ef".to_string(),
            icon: "cart".to_string(),
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabsConfig {
    #[serde(default)]
    pub tab_layout: TabLayout,
    #[serde(default = "default_true")]
    pub show_tab_hover_preview: bool,
    #[serde(default = "default_true")]
    pub switch_to_new_tab: bool,
    #[serde(default)]
    pub open_next_to_active: bool,
    #[serde(default)]
    pub ctrl_tab_mru: bool,
    #[serde(default = "default_true")]
    pub middle_click_close: bool,
    #[serde(default)]
    pub confirm_close_multiple: bool,
    #[serde(default)]
    pub confirm_quit: bool,
    #[serde(default)]
    pub mute_inactive_tabs: bool,
    #[serde(default = "default_containers")]
    pub containers: Vec<ContainerProfile>,
    #[serde(default)]
    pub select_container_on_new_tab: bool,
    #[serde(default)]
    pub exclude_external_links_from_containers: bool,
}

impl Default for TabsConfig {
    fn default() -> Self {
        Self {
            tab_layout: TabLayout::Vertical,
            show_tab_hover_preview: true,
            switch_to_new_tab: true,
            open_next_to_active: false,
            ctrl_tab_mru: false,
            middle_click_close: true,
            confirm_close_multiple: false,
            confirm_quit: false,
            mute_inactive_tabs: false,
            containers: default_containers(),
            select_container_on_new_tab: false,
            exclude_external_links_from_containers: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeybindingsConfig {
    #[serde(default = "default_cmd_palette")]
    pub command_palette: String,
    #[serde(default = "default_new_tab")]
    pub new_tab: String,
    #[serde(default = "default_close_tab")]
    pub close_tab: String,
    #[serde(default = "default_toggle_sidebar")]
    pub toggle_sidebar: String,
    #[serde(default = "default_next_tab")]
    pub next_tab: String,
    #[serde(default = "default_prev_tab")]
    pub prev_tab: String,
}

fn default_cmd_palette() -> String {
    "Ctrl+K".to_string()
}

fn default_new_tab() -> String {
    "Ctrl+T".to_string()
}

fn default_close_tab() -> String {
    "Ctrl+W".to_string()
}

fn default_toggle_sidebar() -> String {
    "Ctrl+B".to_string()
}

fn default_next_tab() -> String {
    "Ctrl+Tab".to_string()
}

fn default_prev_tab() -> String {
    "Ctrl+Shift+Tab".to_string()
}

impl Default for KeybindingsConfig {
    fn default() -> Self {
        Self {
            command_palette: default_cmd_palette(),
            new_tab: default_new_tab(),
            close_tab: default_close_tab(),
            toggle_sidebar: default_toggle_sidebar(),
            next_tab: default_next_tab(),
            prev_tab: default_prev_tab(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutConfig {
    pub name: String,
    pub url: String,
}

pub fn default_shortcuts() -> Vec<ShortcutConfig> {
    vec![
        ShortcutConfig {
            name: "GitHub".to_string(),
            url: "https://github.com".to_string(),
        },
        ShortcutConfig {
            name: "YouTube".to_string(),
            url: "https://www.youtube.com".to_string(),
        },
        ShortcutConfig {
            name: "Reddit".to_string(),
            url: "https://reddit.com".to_string(),
        },
        ShortcutConfig {
            name: "Linear".to_string(),
            url: "https://linear.app".to_string(),
        },
        ShortcutConfig {
            name: "Figma".to_string(),
            url: "https://www.figma.com".to_string(),
        },
        ShortcutConfig {
            name: "Rust Docs".to_string(),
            url: "https://doc.rust-lang.org/std/".to_string(),
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebPanelConfig {
    pub title: String,
    pub url: String,
}

fn default_web_panel_width() -> f32 {
    420.0
}

fn default_ai_provider() -> String {
    "gemini".to_string()
}

fn default_true_ai() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiSkillConfig {
    pub command: String,
    pub label: String,
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiConfig {
    /// Strictly opt-in: disabled by default until the user configures a provider or local Ollama.
    #[serde(default)]
    pub enabled: bool,
    /// Provider preset: `"gemini"`, `"ollama"`, `"groq"`, `"openrouter"`, `"openai"`, `"deepseek"`, `"custom"`.
    #[serde(default = "default_ai_provider")]
    pub provider: String,
    /// Optional custom OpenAI-compatible `/chat/completions` URL (blank = use provider preset).
    #[serde(default)]
    pub endpoint: String,
    /// Optional model override (blank = use provider preset default model).
    #[serde(default)]
    pub model: String,
    /// Include active tab's visible text/selection when sending prompts.
    #[serde(default = "default_true_ai")]
    pub include_page_context: bool,
    /// Optional `ntfy.sh` topic name for 0-server scheduled phone push notifications on reminders.
    #[serde(default)]
    pub ntfy_topic: String,
    /// Optional user-defined slash prompt skills.
    #[serde(default)]
    pub custom_skills: Vec<AiSkillConfig>,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: default_ai_provider(),
            endpoint: String::new(),
            model: String::new(),
            include_page_context: true,
            ntfy_topic: String::new(),
            custom_skills: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub sidebar: SidebarConfig,
    #[serde(default)]
    pub startpage: StartpageConfig,
    #[serde(default)]
    pub search: SearchConfig,
    #[serde(default)]
    pub performance: PerformanceConfig,
    #[serde(default)]
    pub privacy: PrivacyConfig,
    #[serde(default)]
    pub appearance: AppearanceConfig,
    #[serde(default)]
    pub downloads: DownloadsConfig,
    #[serde(default)]
    pub tabs: TabsConfig,
    #[serde(default)]
    pub keybindings: KeybindingsConfig,
    #[serde(default = "default_shortcuts")]
    pub shortcuts: Vec<ShortcutConfig>,
    #[serde(default)]
    pub web_panels: Vec<WebPanelConfig>,
    #[serde(default = "default_web_panel_width")]
    pub web_panel_width: f32,
    #[serde(default)]
    pub ai: AiConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            sidebar: SidebarConfig::default(),
            startpage: StartpageConfig::default(),
            search: SearchConfig::default(),
            performance: PerformanceConfig::default(),
            privacy: PrivacyConfig::default(),
            appearance: AppearanceConfig::default(),
            downloads: DownloadsConfig::default(),
            tabs: TabsConfig::default(),
            keybindings: KeybindingsConfig::default(),
            shortcuts: default_shortcuts(),
            web_panels: Vec::new(),
            web_panel_width: default_web_panel_width(),
            ai: AiConfig::default(),
        }
    }
}

impl Config {
    /// Resolves the default configuration file location (`~/.config/ixo/config.toml`).
    pub fn default_config_path() -> PathBuf {
        #[cfg(target_os = "windows")]
        let base_dir = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));

        #[cfg(target_os = "macos")]
        let base_dir = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library/Application Support"))
            .unwrap_or_else(|| PathBuf::from("."));

        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let base_dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));

        base_dir.join("ixo").join("config.toml")
    }

    /// Loads the configuration from the default path or falls back to standard defaults.
    pub fn load() -> Self {
        let path = Self::default_config_path();
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                match toml::from_str::<Config>(&content) {
                    Ok(config) => return config,
                    Err(_) => Self::preserve_unreadable_config(&path, &content),
                }
            }
        }
        Config::default()
    }

    /// Loads configuration from a given file path.
    pub fn from_file(path: &PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        let content = fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    /// Serializes and writes the current configuration to the default config path.
    /// Keeps a copy of a config file that no longer parses (e.g. truncated by a crash on an
    /// older build) before defaults are used and later saved over it, so the user's settings
    /// can still be recovered by hand. Only one copy per distinct content is kept.
    fn preserve_unreadable_config(path: &std::path::Path, content: &str) {
        if content.trim().is_empty() {
            return;
        }
        let backup = path.with_extension("toml.unreadable");
        let already_saved = fs::read_to_string(&backup)
            .map(|prev| prev == content)
            .unwrap_or(false);
        if !already_saved {
            let _ = crate::storage::atomic_write(&backup, content.as_bytes());
        }
    }

    pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let path = Self::default_config_path();
        self.save_to_file(&path)
    }

    /// Serializes and writes the current configuration to a given file path.
    pub fn save_to_file(&self, path: &PathBuf) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        crate::storage::atomic_write(path, content.as_bytes())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_values() {
        let config = Config::default();
        assert_eq!(config.general.sidebar_mode, SidebarMode::Expanded);
        assert_eq!(config.general.homepage, "ixo://start");
        assert!(config.sidebar.show_ai);
        assert!(config.sidebar.show_reminders);
        assert!(config.sidebar.compact_tools_menu);
        assert!(config.sidebar.utilities_in_topbar);
        assert_eq!(config.performance.max_active_tabs, 3);
        assert_eq!(config.performance.hibernate_after_minutes, 3);
        assert_eq!(config.appearance.theme, "dark");
        assert_eq!(config.appearance.blur_effect, true);
        assert_eq!(config.keybindings.command_palette, "Ctrl+K");
    }

    #[test]
    fn test_toml_serialization_roundtrip() {
        let original = Config::default();
        let toml_str = toml::to_string_pretty(&original).expect("Failed to serialize to TOML");
        let parsed: Config = toml::from_str(&toml_str).expect("Failed to deserialize TOML");

        assert_eq!(parsed.general.sidebar_mode, original.general.sidebar_mode);
        assert_eq!(parsed.sidebar.show_ai, original.sidebar.show_ai);
        assert_eq!(parsed.sidebar.show_reminders, original.sidebar.show_reminders);
        assert_eq!(parsed.performance.max_active_tabs, original.performance.max_active_tabs);
        assert_eq!(parsed.keybindings.command_palette, original.keybindings.command_palette);
    }

    #[test]
    fn test_partial_toml_uses_defaults() {
        let partial_toml = r#"
            [general]
            sidebar_mode = "compact"
            
            [performance]
            max_active_tabs = 5
        "#;

        let parsed: Config = toml::from_str(partial_toml).expect("Failed to parse partial TOML");
        assert_eq!(parsed.general.sidebar_mode, SidebarMode::Compact);
        assert_eq!(parsed.general.homepage, "ixo://start");
        assert!(parsed.sidebar.show_ai);
        assert!(parsed.sidebar.show_reminders);
        assert_eq!(parsed.performance.max_active_tabs, 5);
        assert_eq!(parsed.performance.hibernate_after_minutes, 3);
        assert_eq!(parsed.performance.scroll_speed, SCROLL_SPEED_DEFAULT);
        assert_eq!(parsed.appearance.theme, "dark");
    }

    #[test]
    fn test_sidebar_ai_and_reminders_flags_deserialize() {
        let parsed: Config = toml::from_str(
            r#"
            [sidebar]
            show_ai = false
            show_reminders = false
            "#,
        )
        .expect("Failed to parse sidebar toggles");
        assert!(!parsed.sidebar.show_ai);
        assert!(!parsed.sidebar.show_reminders);
    }

    #[test]
    fn test_scroll_speed_roundtrip_and_clamping() {
        let mut cfg = Config::default();
        assert_eq!(cfg.performance.scroll_speed, 1.0);

        cfg.performance.scroll_speed = 1.4;
        let toml_str = toml::to_string_pretty(&cfg).expect("Failed to serialize config");
        let parsed: Config = toml::from_str(&toml_str).expect("Failed to deserialize config");
        assert!((parsed.performance.scroll_speed - 1.4).abs() < 1e-6);

        let too_low: Config = toml::from_str(
            r#"
            [performance]
            scroll_speed = 0.1
            "#,
        )
        .expect("Failed to parse low scroll_speed");
        assert_eq!(too_low.performance.scroll_speed, SCROLL_SPEED_MIN);

        let too_high: Config = toml::from_str(
            r#"
            [performance]
            scroll_speed = 5.0
            "#,
        )
        .expect("Failed to parse high scroll_speed");
        assert_eq!(too_high.performance.scroll_speed, SCROLL_SPEED_MAX);

        assert_eq!(clamp_scroll_speed(f32::NAN), SCROLL_SPEED_DEFAULT);
        assert_eq!(clamp_scroll_speed(f32::INFINITY), SCROLL_SPEED_DEFAULT);
        assert_eq!(clamp_scroll_speed(-1.0), SCROLL_SPEED_MIN);
        assert_eq!(clamp_scroll_speed(3.5), SCROLL_SPEED_MAX);
        assert_eq!(clamp_scroll_speed(1.2), 1.2);
    }

    #[test]
    fn test_low_ram_shared_renderer_default_and_roundtrip() {
        let mut cfg = Config::default();
        assert!(!cfg.performance.low_ram_shared_renderer);

        // Round-trip when enabled.
        cfg.performance.low_ram_shared_renderer = true;
        let toml_enabled = toml::to_string_pretty(&cfg).expect("Failed to serialize config");
        let parsed_enabled: Config =
            toml::from_str(&toml_enabled).expect("Failed to deserialize config");
        assert!(parsed_enabled.performance.low_ram_shared_renderer);

        // Round-trip when disabled.
        cfg.performance.low_ram_shared_renderer = false;
        let toml_disabled = toml::to_string_pretty(&cfg).expect("Failed to serialize config");
        let parsed_disabled: Config =
            toml::from_str(&toml_disabled).expect("Failed to deserialize config");
        assert!(!parsed_disabled.performance.low_ram_shared_renderer);

        // Backward compatibility with legacy config files lacking the field.
        let legacy_toml = r#"
            [performance]
            max_active_tabs = 4
            eco_mode = true
        "#;
        let parsed_legacy: Config =
            toml::from_str(legacy_toml).expect("Failed to deserialize legacy config");
        assert!(!parsed_legacy.performance.low_ram_shared_renderer);
        assert!(parsed_legacy.performance.eco_mode);
        assert_eq!(parsed_legacy.performance.max_active_tabs, 4);

        let empty_parsed: Config = toml::from_str("").expect("Failed to parse empty TOML");
        assert!(!empty_parsed.performance.low_ram_shared_renderer);
    }
}
