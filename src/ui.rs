use crate::audio::{AppAudioSession, AudioDevice, VolumeState, SUPPORTS_APP_VOLUME};
use crate::config::AppConfig;
use crate::i18n::{self, Lang};
use crate::lyrics::{LyricStatus, SyncConfidence, TrackLyrics};
use crate::media::{MediaCommand, MediaInfo};
use crate::notifications::NotifBanner;
use crate::perf::HardwareProfile;
use crate::renderer::{DecodedArt, NativeRenderer, Rgba, TextAlign};
use crate::system::SystemStats;
use crate::vpn::{SteamCheckStatus, VpnServer, VpnSnapshot, VpnStatus};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const CANVAS_W: f32 = 640.0;
pub const CANVAS_H: f32 = 460.0;
pub const BOTTOM_PAD: f32 = 5.0;

#[derive(Clone, Copy, Debug)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn intersect(&self, other: RectF) -> Option<RectF> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.w).min(other.x + other.w);
        let y1 = (self.y + self.h).min(other.y + other.h);
        if x1 > x0 && y1 > y0 {
            Some(RectF {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
            })
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StudioTab {
    Engine,
    Glass,
    Island,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Debug)]
pub enum SystemHudKind {
    CapsLock(bool),
    NumLock(bool),
    Brightness(u8),
    DeviceConnected(String),
    DeviceDisconnected(String),
    FocusComplete,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExpandedPanel {
    Media,
    Focus,
    Shelf,
    Perf,
    Notifications,
    Vpn,
}

impl ExpandedPanel {
    pub const ALL: [ExpandedPanel; 6] = [
        ExpandedPanel::Media,
        ExpandedPanel::Focus,
        ExpandedPanel::Shelf,
        ExpandedPanel::Perf,
        ExpandedPanel::Notifications,
        ExpandedPanel::Vpn,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::Focus => "focus",
            Self::Shelf => "shelf",
            Self::Perf => "perf",
            Self::Notifications => "notifications",
            Self::Vpn => "vpn",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "media" => Some(Self::Media),
            "focus" => Some(Self::Focus),
            "shelf" => Some(Self::Shelf),
            "perf" => Some(Self::Perf),
            "notifications" | "notif" => Some(Self::Notifications),
            "vpn" => Some(Self::Vpn),
            _ => None,
        }
    }

    pub fn label(self, tr: &i18n::Strings) -> &'static str {
        match self {
            Self::Media => tr.page_name_media,
            Self::Focus => tr.page_name_focus,
            Self::Shelf => tr.page_name_shelf,
            Self::Perf => tr.page_name_perf,
            Self::Notifications => tr.page_name_notifications,
            Self::Vpn => tr.page_name_vpn,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NotifHistoryItem {
    pub banner: NotifBanner,
    pub received_at: Instant,
    pub time_label: String,
    pub unread: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct TaskbarPresence {
    /// True when the Dynamic Island is currently positioned inside a Windows Taskbar band.
    pub docked_in_taskbar: bool,
    /// True when the inspected taskbar currently displays a clock/date widget.
    pub has_clock: bool,
    /// True when the inspected taskbar currently displays a battery/power indicator.
    pub has_battery: bool,
    /// True when the inspected taskbar currently displays a microphone privacy icon.
    pub has_mic_privacy: bool,
    /// True when the inspected taskbar currently displays a camera privacy icon.
    pub has_camera_privacy: bool,
    /// True when the inspected taskbar currently displays CPU/RAM telemetry.
    pub has_sys_stats: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldId {
    TargetFps,
    AnimSpeed,
    LyricsTransSpeed,
    LyricsOffset,
    LyricsBtOffset,
    FontScale,
    FontWeight,
    GlassOpacity,
    Specular,
    Shadow,
    HoverDelay,
    AutoCollapse,
    NotifDuration,
    IslandScale,
    SpotifyClientId,
    FocusDuration,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AudioDrawerTab {
    Output,
    Mixer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SliderId {
    Seek,
    Volume,
    AppVolume(usize),
    AnimSpeed,
    LyricsTransSpeed,
    LyricsOffset,
    LyricsBtOffset,
    FontScale,
    FontWeight,
    GlassOpacity,
    Specular,
    Shadow,
    HoverDelay,
    AutoCollapse,
    NotifDuration,
    IslandScale,
}

#[derive(Clone, Debug)]
pub enum WidgetAction {
    MediaPrev,
    MediaToggle,
    MediaNext,
    MediaShuffle,
    MediaRepeat,
    MediaLike,
    MediaSwitch,
    MediaTabSwitch,
    ToggleMediaLauncher,
    LaunchMediaUrl(&'static str),
    ActivateMediaSource,
    CloseMediaTab,
    ToggleMute,
    ToggleAudioPicker,
    SelectAudioDrawerTab(AudioDrawerTab),
    SelectAudioDevice(String),
    ToggleAppAudioMute(usize),
    RefreshAppAudioSessions,
    OpenSystemMonitor,
    OpenStudio,
    CloseStudio,
    CollapseAll,
    SelectTab(StudioTab),
    ResetConfig,
    SetTargetFpsAuto,
    SetMemoryMode(&'static str),
    ToggleUncap,
    ToggleReduceMotion,
    ToggleShowFps,
    SetFontSharpness(&'static str),
    SetFontFamily(&'static str),
    SetGlassPreset(&'static str),
    ToggleAmbientGlow,
    SetAccent(&'static str),
    SetDockPosition(&'static str),
    ToggleHoverOpen,
    ToggleInstantCollapse,
    ToggleLyrics,
    ToggleLyricsIcon,
    ToggleWebBrowsingMode,
    SetLyricsIdleLines(u8),
    ToggleLyricsDynamicWidth,
    SetLyricsAlign(&'static str),
    SetLyricsTransition(&'static str),
    ToggleAutoBtLyricsOffset,
    NudgeSongLyricOffset(f32),
    SyncToLyricLine(usize),
    ResetSongLyricOffset,
    SetVisualizerStyle(&'static str),
    SetProgressStyle(&'static str),
    SetIslandShape(&'static str),
    ToggleCtrlClickThrough,
    ToggleAutoHideEdge,
    ToggleKeepExpanded,
    ToggleMagneticSnap,
    ToggleSystemHuds,
    ToggleLockPosition,
    SelectExpandedPanel(ExpandedPanel),
    ToggleExpandedPanel(ExpandedPanel),
    MoveExpandedPanelUp(ExpandedPanel),
    MoveExpandedPanelDown(ExpandedPanel),
    ResetExpandedPanels,
    FocusToggleRun,
    FocusReset,
    FocusSetMinutes(u32),
    FocusAdjustSecs(i32),
    ShelfOpenFile(usize),
    ShelfDragFile(usize),
    ShelfRemoveFile(usize),
    ShelfClearAll,
    ToggleClock,
    ToggleClock24h,
    ToggleSysStats,
    ToggleBattery,
    TogglePrivacyDots,
    ToggleNotifications,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    ToggleHideNativeNotifications,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    ToggleHideNativeVolumeFlyout,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    ToggleHideNativeBrightnessFlyout,
    OpenNotif,
    DismissNotif,
    NotifOpenItem(usize),
    NotifRemoveItem(usize),
    NotifClearAll,
    VpnToggleConnect,
    VpnSwitchNow,
    VpnRefresh,
    VpnSteamAction,
    VpnSelectAuto,
    VpnSelectCountry(String),
    VpnCountryPagePrev,
    VpnCountryPageNext,
    VpnPrevServer,
    VpnNextServer,
    ToggleFullscreenHide,
    ToggleGhostMode,
    ToggleStartWithWindows,
    SetLanguage(&'static str),
    SpotifyConnect,
    SpotifyDisconnect,
    CopySpotifyUri,
    FocusField(FieldId),
    DragSlider {
        id: SliderId,
        min: f32,
        max: f32,
    },
}

struct HitItem {
    rect: RectF,
    action: WidgetAction,
}

pub enum UiEffect {
    SaveConfig,
    RepositionWindow,
    SetFocusable(bool),
    MediaCmd(MediaCommand),
    SetVolume(u32),
    AdjustVolume(i32),
    ToggleMute,
    RefreshAudioDevices,
    SetAudioOutputDevice(String),
    RefreshAppAudioSessions,
    SetAppAudioVolume(String, u32),
    SetAppAudioMute(String, bool),
    #[allow(dead_code)]
    ApplyGhostMode(bool),
    ApplyStartWithWindows(bool),
    ActivateNotification {
        target_hwnd: isize,
        app_match_hint: String,
    },
    ClearNotifications,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    RemoveSystemNotification(u32),
    ActivateMediaSource,
    CloseMediaTab,
    OpenFilePath(String),
    OpenSystemMonitor,
    StartFileDragOut(String),
    TrimRam,
    ResetConfig,
    PasteFocusedField,
    #[allow(dead_code)]
    CopyText(String),
    SpotifyConnect,
    SpotifyDisconnect,
    VpnRefresh,
    VpnConnectAuto,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    VpnConnectServer(VpnServer),
    VpnCheckSteam,
    VpnDisconnect,
}

#[derive(Default)]
struct IdleTextMetrics {
    focus_str: Option<String>,
    focus_w: f32,
    clk_str: Option<String>,
    clk_w: f32,
    bat_str: Option<String>,
    bat_txt_w: f32,
    bat_w: f32,
    sys_str: Option<String>,
    sys_w: f32,
    fps_str: Option<String>,
    fps_w: f32,
    priv_w: f32,
    right_total: f32,
}

#[derive(Clone, Default)]
struct WrappedBlock {
    lines: Vec<String>,
    widths: Vec<f32>,
    fit_sz: f32,
}

pub struct UiState {
    pub config: AppConfig,
    pub hardware: HardwareProfile,
    pub media: MediaInfo,
    pub lyrics: TrackLyrics,
    pub volume: VolumeState,
    pub audio_devices: Vec<AudioDevice>,
    pub app_audio_sessions: Vec<AppAudioSession>,
    pub stats: SystemStats,
    pub cpu_history: Vec<u8>,
    pub ram_history: Vec<u8>,

    pub expanded: bool,
    pub settings_open: bool,
    pub audio_picker_open: bool,
    pub audio_drawer_tab: AudioDrawerTab,
    pub media_launcher_open: bool,
    pub picker_scroll_y: f32,
    pub picker_max_scroll: f32,
    pub studio_tab: StudioTab,
    pub hovered: bool,
    pub hover_open_at: Option<Instant>,
    pub collapse_at: Option<Instant>,
    pub volume_hud_until: Option<Instant>,
    pub active_notif: Option<NotifBanner>,
    pub notif_until: Option<Instant>,
    pub notif_history: Vec<NotifHistoryItem>,
    pub notif_scroll_y: f32,
    pub notif_max_scroll: f32,
    pub notif_panel_rect: RectF,
    pub taskbar_presence: TaskbarPresence,
    pub vpn: VpnSnapshot,
    pub vpn_selected_country: String,
    pub vpn_selected_server_idx: usize,
    pub vpn_country_page: usize,
    pub vpn_initialized: bool,
    pub idle_trim_at: Option<Instant>,

    // Animated spring values (logical px)
    pub cur_w: f32,
    pub cur_h: f32,
    pub cur_r: f32,
    pub cur_x: f32,
    pub expand_up: bool,
    pub anchor_align: u8, // 0 = left, 1 = center, 2 = right
    pub eq_phase: f32,
    pub wavy_phase: f32,
    pub spectrum_bands: [f32; 5],
    pub spectrum_beat: f32,
    viz_smooth: [f32; 4],
    viz_live_seen: f32,
    pub ctrl_passthrough: bool,
    pub system_hud: Option<(SystemHudKind, Instant)>,
    pub expanded_panel: ExpandedPanel,
    pub focus_total_secs: u32,
    pub focus_rem_secs: u32,
    pub focus_running: bool,
    pub focus_last_tick: Instant,
    pub idle_measured_w: f32,
    idle_width_sig: u64,
    idle_metrics: IdleTextMetrics,

    // Playback position smooth monotonic clock
    pub display_pos_secs: f64,
    pub last_pos_tick: Instant,
    smtc_anchor: Option<(f64, Instant)>,
    pub seek_hold_until: Option<Instant>,

    // Live synced lyric pill animation & marquee state
    lyric_line_idx: Option<usize>,
    lyric_cur_text: String,
    lyric_prev_text: String,
    lyric_is_real: bool,
    lyric_anim: f32,
    lyric_line_started_at: Instant,
    lyric_cur_w: f32,
    lyric_prev_w: f32,
    lyric_prev_scroll_px: f32,
    lyric_overflow_px: f32,
    lyric_scroll_px: f32,
    lyric_pill_measured_w: f32,
    lyric_pill_w_sig: u64,
    lyric_prev_sublines: u8,
    lyric_active_sublines: u8,
    lyric_next_sublines: u8,
    lyric_cache_prev2: WrappedBlock,
    lyric_cache_prev: WrappedBlock,
    lyric_cache_cur: WrappedBlock,
    lyric_cache_next: WrappedBlock,
    lyric_cache_prev_anim: WrappedBlock,
    lyric_fixed_col_w: f32,
    lyric_fixed_h: f32,
    lyric_fixed_song_key: String,
    title_marquee_secs: f32,
    title_has_overflow: bool,
    np_badge_w_sig: u64,
    np_badge_w: f32,
    np_title_w_sig: u64,
    np_title_w: f32,
    np_artist_w_sig: u64,
    np_artist_w: f32,
    fb_lyr_w_sig: u64,
    fb_lyr_w: f32,
    exp_lyr_sig: u64,
    exp_lyr_prev2: WrappedBlock,
    exp_lyr_prev: WrappedBlock,
    exp_lyr_cur: WrappedBlock,
    exp_lyr_next: WrappedBlock,
    exp_lyr_intro: WrappedBlock,

    // Interaction state
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub active_slider: Option<(SliderId, RectF, f32, f32)>,
    pub focused_field: Option<FieldId>,
    pub edit_buffer: String,
    pub edit_replace_on_type: bool,
    pub scroll_y: f32,
    pub max_scroll: f32,
    pub spotify_connected: bool,
    spotify_uri_copied_until: Option<Instant>,
    edge_reveal_until: Option<Instant>,
    pub spotify_liked_local: Option<bool>,
    was_spotify_track: bool,
    shuffle_local: Option<bool>,
    repeat_local: Option<u8>,

    // Live FPS measurement
    pub live_fps: u32,
    fps_frames: u32,
    fps_last_sample: Instant,

    // Decoded GPU album artwork cache
    pub art_id: u64,
    pub art: Option<DecodedArt>,

    // Per-frame interactive hit widgets
    widgets: Vec<HitItem>,
    lyrics_stage_rect: Option<RectF>,
    pub capsule_rect: RectF,
    pub dirty: bool,
}

const ACCENT_PALETTE: [&str; 8] = [
    "#38bdf8", "#60a5fa", "#a78bfa", "#f472b6", "#34d399", "#fb923c", "#facc15", "#ffffff",
];

impl UiState {
    pub fn new(config: AppConfig, hardware: HardwareProfile) -> Self {
        let init_expanded = config.keep_expanded;
        let init_focus_secs = config.focus_duration_secs.clamp(1, 86_400);
        let init_panel = Self::first_enabled_panel_for(&config);
        let mut s = Self {
            config,
            hardware,
            media: MediaInfo::default(),
            lyrics: TrackLyrics::default(),
            volume: VolumeState::default(),
            audio_devices: Vec::new(),
            app_audio_sessions: Vec::new(),
            stats: SystemStats::default(),
            cpu_history: Vec::with_capacity(24),
            ram_history: Vec::with_capacity(24),
            expanded: init_expanded,
            settings_open: false,
            audio_picker_open: false,
            audio_drawer_tab: AudioDrawerTab::Output,
            media_launcher_open: false,
            picker_scroll_y: 0.0,
            picker_max_scroll: 0.0,
            studio_tab: StudioTab::Engine,
            hovered: false,
            hover_open_at: None,
            collapse_at: None,
            volume_hud_until: None,
            active_notif: None,
            notif_until: None,
            notif_history: Vec::new(),
            notif_scroll_y: 0.0,
            notif_max_scroll: 0.0,
            notif_panel_rect: RectF {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            taskbar_presence: TaskbarPresence::default(),
            vpn: VpnSnapshot::default(),
            vpn_selected_country: "AUTO".to_string(),
            vpn_selected_server_idx: 0,
            vpn_country_page: 0,
            vpn_initialized: false,
            idle_trim_at: None,
            cur_w: 170.0,
            cur_h: 38.0,
            cur_r: 19.0,
            cur_x: (CANVAS_W - 170.0) * 0.5,
            expand_up: false,
            anchor_align: 1,
            eq_phase: 0.0,
            wavy_phase: 0.0,
            spectrum_bands: [0.0; 5],
            spectrum_beat: 0.0,
            viz_smooth: [0.28; 4],
            viz_live_seen: 0.0,
            ctrl_passthrough: false,
            system_hud: None,
            expanded_panel: init_panel,
            focus_total_secs: init_focus_secs,
            focus_rem_secs: init_focus_secs,
            focus_running: false,
            focus_last_tick: Instant::now(),
            idle_measured_w: 170.0,
            idle_width_sig: 0,
            idle_metrics: IdleTextMetrics::default(),
            display_pos_secs: 0.0,
            last_pos_tick: Instant::now(),
            smtc_anchor: None,
            seek_hold_until: None,
            lyric_line_idx: None,
            lyric_cur_text: String::new(),
            lyric_prev_text: String::new(),
            lyric_is_real: false,
            lyric_anim: 1.0,
            lyric_line_started_at: Instant::now(),
            lyric_cur_w: 0.0,
            lyric_prev_w: 0.0,
            lyric_prev_scroll_px: 0.0,
            lyric_overflow_px: 0.0,
            lyric_scroll_px: 0.0,
            lyric_pill_measured_w: 280.0,
            lyric_pill_w_sig: 0,
            lyric_prev_sublines: 1,
            lyric_active_sublines: 1,
            lyric_next_sublines: 1,
            lyric_cache_prev2: WrappedBlock::default(),
            lyric_cache_prev: WrappedBlock::default(),
            lyric_cache_cur: WrappedBlock::default(),
            lyric_cache_next: WrappedBlock::default(),
            lyric_cache_prev_anim: WrappedBlock::default(),
            lyric_fixed_col_w: 0.0,
            lyric_fixed_h: 0.0,
            lyric_fixed_song_key: String::new(),
            title_marquee_secs: 0.0,
            title_has_overflow: false,
            np_badge_w_sig: 0,
            np_badge_w: 0.0,
            np_title_w_sig: 0,
            np_title_w: 0.0,
            np_artist_w_sig: 0,
            np_artist_w: 0.0,
            fb_lyr_w_sig: 0,
            fb_lyr_w: 0.0,
            exp_lyr_sig: 0,
            exp_lyr_prev2: WrappedBlock::default(),
            exp_lyr_prev: WrappedBlock::default(),
            exp_lyr_cur: WrappedBlock::default(),
            exp_lyr_next: WrappedBlock::default(),
            exp_lyr_intro: WrappedBlock::default(),
            mouse_x: -100.0,
            mouse_y: -100.0,
            active_slider: None,
            focused_field: None,
            edit_buffer: String::new(),
            edit_replace_on_type: false,
            scroll_y: 0.0,
            max_scroll: 0.0,
            spotify_connected: crate::spotify_auth::is_connected(),
            spotify_uri_copied_until: None,
            edge_reveal_until: None,
            spotify_liked_local: None,
            was_spotify_track: false,
            shuffle_local: None,
            repeat_local: None,
            live_fps: 0,
            fps_frames: 0,
            fps_last_sample: Instant::now(),
            art_id: 0,
            art: None,
            widgets: Vec::with_capacity(64),
            lyrics_stage_rect: None,
            capsule_rect: RectF {
                x: (CANVAS_W - 170.0) * 0.5,
                y: 12.0,
                w: 170.0,
                h: 38.0,
            },
            dirty: true,
        };
        s.cur_x = s.target_x(s.cur_w);
        s.capsule_rect.x = s.cur_x;
        s.capsule_rect.y = s.capsule_y(s.cur_h);
        s
    }

    pub fn is_notch_mode(&self) -> bool {
        self.config.island_shape == "notch" && !self.expand_up
    }

    /// True when the compact pill would otherwise fall back to the empty/idle state
    /// (no visible media in idle, no lyric pill, and no right-side compact widgets).
    fn is_idle_brand_pill(&self) -> bool {
        !(self.is_lyric_pill_active() || (self.config.show_media_in_idle && self.media.has_session))
            && self.idle_metrics.right_total <= 0.5
    }

    fn is_spotify_active(&self) -> bool {
        self.media.has_session
            && !self.media.is_apple_music
            && (self.was_spotify_track
                || self.media.app_name.eq_ignore_ascii_case("Spotify")
                || self
                    .media
                    .browser_tab_hint
                    .as_ref()
                    .is_some_and(|h| h.is_spotify_web))
    }

    /// True when "Auto-Hide at Top Edge" is active and the Island should tuck into a slim edge lip
    /// directly, skipping the compact pill until expanded or woken by a HUD/notification.
    pub fn is_edge_tucked(&self) -> bool {
        self.config.auto_hide_edge
            && !self.expand_up
            && !self.expanded
            && !self.settings_open
            && !self.show_vol_hud()
            && !self.show_system_hud()
            && !self.show_notif_banner()
    }

    /// Interactive hover hit-box: widens along the top monitor edge while tucked AND bridges the
    /// `0..cap.y` top bezel gap while revealed so holding the cursor at the top edge never falls
    /// into a dead zone and oscillates open/closed!
    pub fn hover_hit_rect(&self) -> RectF {
        if self.config.auto_hide_edge && !self.expand_up {
            let s = self.config.scale.clamp(0.85, 1.25);
            let edge_min_w = (160.0 * s).min(CANVAS_W);
            let cap = self.capsule_rect;
            let cx = cap.x + cap.w * 0.5;
            if cap.h < 18.0 {
                let w = edge_min_w.max(cap.w + 48.0).min(CANVAS_W);
                let x = (cx - w * 0.5).clamp(0.0, (CANVAS_W - w).max(0.0));
                RectF {
                    x,
                    y: 0.0,
                    w,
                    h: 16.0,
                }
            } else {
                let w = cap.w.max(edge_min_w).min(CANVAS_W);
                let x = (cx - w * 0.5).clamp(0.0, (CANVAS_W - w).max(0.0));
                RectF {
                    x,
                    y: 0.0,
                    w,
                    h: (cap.y + cap.h).max(16.0),
                }
            }
        } else {
            self.capsule_rect
        }
    }

    pub fn capsule_y(&self, h: f32) -> f32 {
        if self.expand_up {
            (CANVAS_H - BOTTOM_PAD - h).max(12.0)
        } else {
            let base_y = if self.is_notch_mode() { 0.0 } else { 12.0 };
            if self.config.auto_hide_edge && h < 22.0 {
                let tuck_t = ((22.0 - h) / 17.5).clamp(0.0, 1.0);
                base_y + (2.0 - base_y) * tuck_t
            } else {
                base_y
            }
        }
    }

    pub fn is_bluetooth_output_active(&self) -> bool {
        self.audio_devices
            .iter()
            .any(|d| d.is_default && d.is_bluetooth)
    }

    pub fn active_song_offset_key(&self) -> Option<String> {
        if let Some(vid) = self
            .media
            .browser_tab_hint
            .as_ref()
            .and_then(|h| h.video_id.as_deref())
            .filter(|v| v.len() == 11)
        {
            return Some(format!("yt:{vid}"));
        }
        let title = self.media.title.trim();
        if title.is_empty() {
            return None;
        }
        Some(format!(
            "{}|{}",
            title.to_lowercase(),
            self.media.artist.trim().to_lowercase()
        ))
    }

    pub fn current_song_offset(&self) -> f32 {
        if self.config.song_lyrics_offsets.is_empty() {
            return 0.0;
        }
        if let Some(vid) = self
            .media
            .browser_tab_hint
            .as_ref()
            .and_then(|h| h.video_id.as_deref())
            .filter(|v| v.len() == 11)
        {
            let mut buf = [0u8; 14];
            buf[..3].copy_from_slice(b"yt:");
            buf[3..14].copy_from_slice(vid.as_bytes());
            if let Ok(key) = std::str::from_utf8(&buf) {
                return self
                    .config
                    .song_lyrics_offsets
                    .get(key)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(-60.0, 60.0);
            }
        }
        let title = self.media.title.trim();
        if title.is_empty() {
            return 0.0;
        }
        let artist = self.media.artist.trim();
        if title.is_ascii() && artist.is_ascii() && title.len() + 1 + artist.len() <= 256 {
            let mut buf = [0u8; 256];
            let mut n = 0usize;
            for &b in title.as_bytes() {
                buf[n] = b.to_ascii_lowercase();
                n += 1;
            }
            buf[n] = b'|';
            n += 1;
            for &b in artist.as_bytes() {
                buf[n] = b.to_ascii_lowercase();
                n += 1;
            }
            if let Ok(key) = std::str::from_utf8(&buf[..n]) {
                return self
                    .config
                    .song_lyrics_offsets
                    .get(key)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(-60.0, 60.0);
            }
        }
        self.active_song_offset_key()
            .and_then(|k| self.config.song_lyrics_offsets.get(&k).copied())
            .unwrap_or(0.0)
            .clamp(-60.0, 60.0)
    }

    pub fn base_lyrics_offset(&self) -> f64 {
        if self.config.auto_bt_lyrics_offset && self.is_bluetooth_output_active() {
            self.config.lyrics_bt_offset_secs as f64
        } else {
            self.config.lyrics_offset_secs as f64
        }
    }

    pub fn effective_lyrics_offset(&self) -> f64 {
        self.base_lyrics_offset() + self.current_song_offset() as f64
    }

    fn set_active_song_offset(&mut self, value: f32) -> bool {
        let Some(key) = self.active_song_offset_key() else {
            return false;
        };
        let rounded = (value * 10.0).round() / 10.0;
        let clamped = rounded.clamp(-60.0, 60.0);
        if clamped.abs() < 0.05 {
            self.config.song_lyrics_offsets.remove(&key);
        } else {
            if !self.config.song_lyrics_offsets.contains_key(&key)
                && self.config.song_lyrics_offsets.len() >= 200
            {
                if let Some(first_k) = self.config.song_lyrics_offsets.keys().next().cloned() {
                    self.config.song_lyrics_offsets.remove(&first_k);
                }
            }
            self.config.song_lyrics_offsets.insert(key, clamped);
        }
        self.sync_active_lyric(Instant::now(), 0.0);
        self.dirty = true;
        true
    }

    pub fn show_system_hud(&self) -> bool {
        !self.expanded
            && !self.show_vol_hud()
            && self
                .system_hud
                .as_ref()
                .map(|(_, until)| Instant::now() < *until)
                .unwrap_or(false)
    }

    pub fn on_system_hud(&mut self, kind: SystemHudKind) {
        if !self.config.show_system_huds && !matches!(kind, SystemHudKind::FocusComplete) {
            return;
        }
        let dur_ms = match kind {
            SystemHudKind::FocusComplete
            | SystemHudKind::DeviceConnected(_)
            | SystemHudKind::DeviceDisconnected(_) => 2400,
            SystemHudKind::CapsLock(_)
            | SystemHudKind::NumLock(_)
            | SystemHudKind::Brightness(_) => 1500,
        };
        self.system_hud = Some((
            kind,
            Instant::now() + std::time::Duration::from_millis(dur_ms),
        ));
        self.dirty = true;
    }

    fn ordered_panels_for(config: &AppConfig) -> Vec<ExpandedPanel> {
        let mut out = Vec::with_capacity(ExpandedPanel::ALL.len());
        for raw in &config.expanded_panels_order {
            if let Some(p) = ExpandedPanel::from_key(raw) {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        for p in ExpandedPanel::ALL {
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }

    fn is_panel_disabled_for(config: &AppConfig, panel: ExpandedPanel) -> bool {
        config
            .disabled_expanded_panels
            .iter()
            .any(|k| ExpandedPanel::from_key(k) == Some(panel))
    }

    fn first_enabled_panel_for(config: &AppConfig) -> ExpandedPanel {
        Self::ordered_panels_for(config)
            .into_iter()
            .find(|&p| !Self::is_panel_disabled_for(config, p))
            .unwrap_or(ExpandedPanel::Media)
    }

    pub fn ordered_expanded_panels(&self) -> Vec<ExpandedPanel> {
        Self::ordered_panels_for(&self.config)
    }

    pub fn is_expanded_panel_enabled(&self, panel: ExpandedPanel) -> bool {
        !Self::is_panel_disabled_for(&self.config, panel)
    }

    pub fn enabled_expanded_panels(&self) -> Vec<ExpandedPanel> {
        let enabled: Vec<ExpandedPanel> = self
            .ordered_expanded_panels()
            .into_iter()
            .filter(|&p| self.is_expanded_panel_enabled(p))
            .collect();
        if enabled.is_empty() {
            vec![ExpandedPanel::Media]
        } else {
            enabled
        }
    }

    fn ensure_valid_expanded_panel(&mut self) {
        if !self.is_expanded_panel_enabled(self.expanded_panel) {
            self.expanded_panel = self.enabled_expanded_panels()[0];
        }
    }

    fn is_default_expanded_panels(&self) -> bool {
        self.config.disabled_expanded_panels.is_empty()
            && self.ordered_expanded_panels() == ExpandedPanel::ALL
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn on_files_dropped(&mut self, paths: Vec<String>) -> Vec<UiEffect> {
        let mut valid_count = 0usize;
        let mut changed = false;
        for path in paths {
            let trimmed = path.trim();
            if trimmed.is_empty() {
                continue;
            }
            valid_count += 1;
            let exists = self
                .config
                .pinned_files
                .iter()
                .any(|p| p.eq_ignore_ascii_case(trimmed));
            if !exists {
                self.config.pinned_files.insert(0, trimmed.to_string());
                if self.config.pinned_files.len() > 12 {
                    self.config.pinned_files.truncate(12);
                }
                changed = true;
            }
        }
        if valid_count == 0 {
            return Vec::new();
        }
        self.hover_open_at = None;
        self.expanded = true;
        self.settings_open = false;
        self.audio_picker_open = false;
        self.media_launcher_open = false;
        self.expanded_panel = ExpandedPanel::Shelf;
        // If Explorer drag capture prevented hover tracking (or cursor left on drop), schedule a
        // graceful auto-collapse so the File Shelf NEVER gets permanently stuck expanded!
        if !self.hovered {
            self.collapse_at = Some(Instant::now() + std::time::Duration::from_millis(3500));
        } else {
            self.collapse_at = None;
        }
        self.dirty = true;
        if changed {
            vec![UiEffect::SaveConfig]
        } else {
            Vec::new()
        }
    }

    pub fn wants_live_sys_stats(&self) -> bool {
        self.config.show_sys_stats
            || (self.show_now_playing() && self.expanded_panel == ExpandedPanel::Perf)
    }

    pub fn wants_live_spectrum(&self) -> bool {
        self.media.has_session
            && self.media.is_playing
            && !self.is_edge_tucked()
            && self.config.visualizer_style != "classic"
            && ((self.show_now_playing() && self.expanded_panel == ExpandedPanel::Media)
                || (!self.expanded
                    && !self.show_vol_hud()
                    && !self.show_system_hud()
                    && !self.show_notif_banner()
                    && self.config.show_media_in_idle
                    && !self.is_lyric_pill_active()))
    }

    fn karaoke_progress(&self) -> f32 {
        let Some(idx) = self.lyric_line_idx else {
            return 1.0;
        };
        let Some(cur_line) = self.lyrics.lines.get(idx) else {
            return 1.0;
        };
        let next_time = self
            .lyrics
            .lines
            .iter()
            .skip(idx + 1)
            .find(|l| !l.text.trim().is_empty())
            .map(|l| l.time_secs)
            .unwrap_or(cur_line.time_secs + 4.0);
        let span = (next_time - cur_line.time_secs).clamp(1.0, 12.0);
        let eff_pos = (self.display_pos_secs
            - (crate::lyrics::BASE_LYRIC_DELAY_SECS + self.effective_lyrics_offset()))
        .max(0.0);
        ((eff_pos - cur_line.time_secs) / span).clamp(0.0, 1.0) as f32
    }

    fn is_taskbar_docked(&self) -> bool {
        self.config.dock_position == "taskbar-left"
    }

    fn compact_pill_h(&self, scale: f32) -> f32 {
        if self.is_taskbar_docked() {
            36.0 * scale
        } else {
            38.0 * scale
        }
    }

    pub fn set_anchor(&mut self, expand_up: bool, anchor_align: u8) {
        self.expand_up = expand_up;
        self.anchor_align = anchor_align;
        self.cur_x = self.target_x(self.cur_w);
        self.capsule_rect = RectF {
            x: self.cur_x,
            y: self.capsule_y(self.cur_h),
            w: self.cur_w,
            h: self.cur_h,
        };
        self.dirty = true;
    }

    pub fn on_pill_click(&mut self) {
        if !self.expanded {
            self.volume_hud_until = None;
            self.expanded = true;
            self.dirty = true;
        }
    }

    pub fn show_vol_hud(&self) -> bool {
        !self.expanded
            && self
                .volume_hud_until
                .map(|t| Instant::now() < t)
                .unwrap_or(false)
    }

    pub fn show_notif_banner(&self) -> bool {
        !self.expanded
            && !self.show_vol_hud()
            && !self.show_system_hud()
            && self.active_notif.is_some()
            && self
                .notif_until
                .map(|t| Instant::now() < t || self.hovered)
                .unwrap_or(false)
    }

    pub fn on_notification(&mut self, banner: NotifBanner) {
        if !self.config.show_notifications {
            return;
        }
        let now = Instant::now();
        let viewing_notifs =
            self.show_now_playing() && self.expanded_panel == ExpandedPanel::Notifications;

        let is_dup = self.notif_history.iter().take(4).any(|item| {
            item.banner.app_name == banner.app_name
                && item.banner.title == banner.title
                && item.banner.body == banner.body
                && (banner.silent || now.duration_since(item.received_at) < std::time::Duration::from_secs(2))
        });

        if !is_dup {
            self.notif_history.insert(
                0,
                NotifHistoryItem {
                    banner: banner.clone(),
                    received_at: now,
                    time_label: format_clock_now(self.config.clock_24h),
                    unread: !banner.silent && !viewing_notifs,
                },
            );
            if self.notif_history.len() > 25 {
                self.notif_history.truncate(25);
            }
        }

        if !banner.silent {
            let dur_ms = self.config.notif_duration_ms.clamp(2000, 15000) as u64;
            self.active_notif = Some(banner);
            self.notif_until = Some(now + std::time::Duration::from_millis(dur_ms));
        }
        self.dirty = true;
    }

    pub fn mark_notifications_read(&mut self) {
        for item in &mut self.notif_history {
            item.unread = false;
        }
    }

    /// Taskbar deduplication is active ONLY when the Island is both inside the taskbar
    /// AND locked (`lock_position == true`). Unlocking or dragging out reverts immediately.
    #[inline]
    pub fn taskbar_dedup_active(&self) -> bool {
        self.taskbar_presence.docked_in_taskbar && self.config.lock_position
    }

    #[inline]
    pub fn eff_show_clock(&self) -> bool {
        self.config.show_clock && !(self.taskbar_dedup_active() && self.taskbar_presence.has_clock)
    }

    #[inline]
    pub fn eff_show_battery(&self) -> bool {
        self.config.show_battery
            && self.stats.has_battery
            && !(self.taskbar_dedup_active() && self.taskbar_presence.has_battery)
    }

    #[inline]
    pub fn eff_show_sys_stats(&self) -> bool {
        self.config.show_sys_stats
            && !(self.taskbar_dedup_active() && self.taskbar_presence.has_sys_stats)
    }

    #[inline]
    pub fn eff_show_camera_dot(&self) -> bool {
        self.config.show_privacy_dots
            && self.stats.camera_active
            && !(self.taskbar_dedup_active() && self.taskbar_presence.has_camera_privacy)
    }

    #[inline]
    pub fn eff_show_mic_dot(&self) -> bool {
        self.config.show_privacy_dots
            && self.stats.mic_active
            && !(self.taskbar_dedup_active() && self.taskbar_presence.has_mic_privacy)
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn set_taskbar_presence(&mut self, presence: TaskbarPresence) {
        if self.taskbar_presence != presence {
            self.taskbar_presence = presence;
            self.dirty = true;
        }
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn on_vpn_update(&mut self, snap: VpnSnapshot) {
        self.vpn = snap;
        if self.vpn_selected_country != "AUTO" && !self.vpn.countries.is_empty() {
            let exists = self
                .vpn
                .countries
                .iter()
                .any(|(c, _, _)| c == &self.vpn_selected_country);
            if !exists {
                self.vpn_selected_country = "AUTO".to_string();
                self.vpn_selected_server_idx = 0;
            }
        }
        let srv_cnt = self.vpn_servers_for_selected_country().len();
        if srv_cnt == 0 || self.vpn_selected_server_idx >= srv_cnt {
            self.vpn_selected_server_idx = 0;
        }
        self.dirty = true;
    }

    pub fn vpn_servers_for_selected_country(&self) -> Vec<&VpnServer> {
        if self.vpn_selected_country == "AUTO" {
            return Vec::new();
        }
        self.vpn
            .servers
            .iter()
            .filter(|s| s.country_code == self.vpn_selected_country)
            .collect()
    }

    pub fn vpn_selected_server(&self) -> Option<VpnServer> {
        let list = self.vpn_servers_for_selected_country();
        if list.is_empty() {
            None
        } else {
            let idx = self.vpn_selected_server_idx.min(list.len() - 1);
            Some(list[idx].clone())
        }
    }

    fn vpn_target_differs_from_active(&self) -> bool {
        if self.vpn.status != VpnStatus::Connected {
            return false;
        }
        if self.vpn_selected_country == "AUTO" {
            !self.vpn.active_mode_auto
        } else if self.vpn.active_mode_auto {
            true
        } else {
            match (self.vpn.active_server.as_ref(), self.vpn_selected_server()) {
                (Some(act), Some(sel)) => act.ip != sel.ip,
                _ => false,
            }
        }
    }

    pub fn show_now_playing(&self) -> bool {
        self.expanded && !self.settings_open
    }

    pub fn show_studio(&self) -> bool {
        self.expanded && self.settings_open
    }

    /// True ONLY when synced lyrics are actually available for the playing track — if no lyrics
    /// are found (e.g. non-music YouTube video, podcast, or 90s preview), automatically hides lyrics
    /// and reverts to the original compact Dynamic Island pill (album art + EQ + clock/widgets)!
    pub fn is_lyric_pill_active(&self) -> bool {
        self.config.show_media_in_idle
            && self.media.is_playing
            && self.has_expanded_lyrics()
    }

    #[inline]
    fn track_key_matches(&self) -> bool {
        let active_vid = self
            .media
            .browser_tab_hint
            .as_ref()
            .and_then(|h| h.video_id.as_deref())
            .filter(|v| v.len() == 11);
        if active_vid.is_some() && self.lyrics.video_id.as_deref() != active_vid {
            return false;
        }
        let t = self.media.title.trim().as_bytes();
        let a = self.media.artist.trim().as_bytes();
        let tk = self.lyrics.track_key.as_bytes();
        tk.len() == t.len() + 1 + a.len()
            && tk[t.len()] == b'|'
            && &tk[..t.len()] == t
            && &tk[t.len() + 1..] == a
    }

    /// True when the expanded Now Playing card should show the centered 3-line Live Lyrics stage.
    pub fn has_expanded_lyrics(&self) -> bool {
        if !self.config.show_lyrics
            || !self.media.has_session
            || self.media.title.trim().is_empty()
        {
            return false;
        }
        self.lyrics.status == LyricStatus::Ready
            && self.track_key_matches()
            && !self.lyrics.lines.is_empty()
    }

    pub fn on_lyrics_update(&mut self, lyrics: TrackLyrics) {
        if self.media.duration_secs <= 0.0 {
            if let Some(dur) = lyrics.duration_secs {
                if dur > 0.0 {
                    self.media.duration_secs = dur.round();
                }
            }
        }
        self.lyrics = lyrics;
        self.sync_active_lyric(Instant::now(), 0.0);
        self.dirty = true;
    }

    fn lyric_fallback_text(&self) -> String {
        let title = self.media.title.trim();
        format!("\u{266A}  {title}")
    }

    fn lyric_text_align(&self) -> TextAlign {
        match self.config.lyrics_align.as_str() {
            "left" => TextAlign::Left,
            "right" => TextAlign::Right,
            _ => TextAlign::Center,
        }
    }

    fn sync_active_lyric(&mut self, now: Instant, dt: f32) {
        let want_lyrics =
            self.is_lyric_pill_active() || (self.show_now_playing() && self.has_expanded_lyrics());
        if !want_lyrics {
            return;
        }
        let offset = self.effective_lyrics_offset();
        let matched = self.lyrics.status == LyricStatus::Ready && self.track_key_matches();
        let (next_idx, next_real_line): (Option<usize>, Option<&str>) = if matched {
            match self.lyrics.line_at(self.display_pos_secs, offset).0 {
                Some((idx, line)) => (Some(idx), Some(line)),
                None => (None, None),
            }
        } else {
            (None, None)
        };
        let is_real = next_real_line.is_some();
        let text_changed = if let Some(line) = next_real_line {
            self.lyric_cur_text != line
        } else {
            let title = self.media.title.trim();
            match self.lyric_cur_text.strip_prefix("\u{266A}  ") {
                Some(rest) => rest != title,
                None => true,
            }
        };

        if next_idx != self.lyric_line_idx || text_changed || is_real != self.lyric_is_real {
            let next_text = match next_real_line {
                Some(line) => line.to_string(),
                None => self.lyric_fallback_text(),
            };
            if !self.lyric_cur_text.is_empty() && next_text != self.lyric_cur_text {
                self.lyric_prev_text = std::mem::take(&mut self.lyric_cur_text);
                self.lyric_prev_w = self.lyric_cur_w;
                self.lyric_prev_scroll_px = self.lyric_scroll_px;
            }
            self.lyric_line_idx = next_idx;
            self.lyric_cur_text = next_text;
            self.lyric_is_real = is_real;
            let instant_1line = !self.expanded
                && self.config.lyrics_idle_lines.clamp(1, 3) == 1
                && self.config.lyrics_transition == "none";
            self.lyric_anim =
                if self.config.reduce_motion || instant_1line || self.lyric_prev_text.is_empty() {
                    1.0
                } else {
                    0.0
                };
            self.lyric_line_started_at = now;
            self.lyric_cur_w = 0.0;
            self.lyric_prev_w = 0.0;
            self.lyric_prev_scroll_px = 0.0;
            self.lyric_overflow_px = 0.0;
            self.lyric_scroll_px = 0.0;
            self.dirty = true;
        } else if dt > 0.0 && now.duration_since(self.lyric_line_started_at).as_micros() > 500 {
            if self.lyric_anim < 1.0 {
                if self.config.reduce_motion {
                    self.lyric_anim = 1.0;
                } else {
                    let speed = 3.1 * self.config.lyrics_transition_speed.clamp(0.3, 2.5);
                    self.lyric_anim = (self.lyric_anim + dt * speed).min(1.0);
                }
                self.dirty = true;
            }
            if self.lyric_overflow_px > 0.5
                && now.duration_since(self.lyric_line_started_at).as_secs_f32() > 0.65
                && self.lyric_scroll_px < self.lyric_overflow_px
            {
                let s = self.config.scale.clamp(0.85, 1.25);
                self.lyric_scroll_px =
                    (self.lyric_scroll_px + dt * 32.0 * s).min(self.lyric_overflow_px);
                self.dirty = true;
            }
        }
    }

    pub fn target_size(&self) -> (f32, f32, f32) {
        let scale = self.config.scale.clamp(0.85, 1.25);
        if self.show_studio() {
            // Keep Studio at crisp 1.0x so controls never shrink or clip
            (536.0, 412.0, 26.0)
        } else if self.show_now_playing() {
            let w = (444.0 * scale).min(CANVAS_W - 16.0);
            let h = match self.expanded_panel {
                ExpandedPanel::Focus => 186.0 * scale,
                ExpandedPanel::Perf => {
                    let gpu_rows = self.stats.gpus.len().min(4) as f32;
                    let total_rows = 3.0 + gpu_rows;
                    (86.0 + total_rows * 34.5) * scale
                }
                ExpandedPanel::Vpn => 214.0 * scale,
                ExpandedPanel::Notifications => {
                    if self.notif_history.is_empty() {
                        164.0 * scale
                    } else {
                        let rows = self.notif_history.len().clamp(1, 4) as f32;
                        (82.0 + rows * 48.0).max(152.0) * scale
                    }
                }
                ExpandedPanel::Shelf => {
                    if self.config.pinned_files.is_empty() {
                        164.0 * scale
                    } else {
                        let rows = self.config.pinned_files.len().clamp(1, 5) as f32;
                        (112.0 + rows * 34.0).max(156.0) * scale
                    }
                }
                ExpandedPanel::Media => {
                    let lyrics_extra = if self.has_expanded_lyrics() {
                        114.0 * scale
                    } else {
                        0.0
                    };
                    let base_h = 164.0 * scale + lyrics_extra;
                    let picker_extra = if self.audio_picker_open {
                        match self.audio_drawer_tab {
                            AudioDrawerTab::Output => {
                                let count = self.audio_devices.len().clamp(1, 5) as f32;
                                38.0 + count * 34.0 + 10.0
                            }
                            AudioDrawerTab::Mixer => {
                                let count = self.app_audio_sessions.len().clamp(1, 5) as f32;
                                38.0 + count * 38.0 + 10.0
                            }
                        }
                    } else if self.media_launcher_open && !self.media.has_session {
                        46.0
                    } else {
                        0.0
                    };
                    base_h + picker_extra
                }
            };
            (w, h.min(CANVAS_H - 16.0), 26.0 * scale)
        } else if self.show_vol_hud() {
            (
                (288.0 * scale).min(CANVAS_W - 16.0),
                (46.0 * scale).min(CANVAS_H - 16.0),
                23.0 * scale,
            )
        } else if self.show_system_hud() {
            (
                (276.0 * scale).min(CANVAS_W - 16.0),
                (44.0 * scale).min(CANVAS_H - 16.0),
                22.0 * scale,
            )
        } else if self.show_notif_banner() {
            (
                (376.0 * scale).min(CANVAS_W - 16.0),
                (72.0 * scale).min(CANVAS_H - 16.0),
                24.0 * scale,
            )
        } else if self.is_edge_tucked() {
            ((68.0 * scale).round(), 4.5, 2.25)
        } else if self.is_lyric_pill_active() {
            // Uniform Spotify-style compact column width: normal/long lyric sentences wrap into
            // 1, 2, or 3 balanced sub-lines with generous breathing room between sentences 1 / 2 / 3!
            let eff_fscale = self.config.font_scale.clamp(0.85, 1.35) * scale;
            let active_lh = (12.8 * eff_fscale * 1.26).max(15.5 * scale);
            let sub_lh = (11.0 * eff_fscale * 1.26).max(14.0 * scale);
            let sentence_gap = 7.5 * scale;

            let lines = if self.has_expanded_lyrics() && self.lyric_is_real {
                self.config.lyrics_idle_lines.clamp(1, 3)
            } else {
                1
            };
            let (h, r) = if self.has_expanded_lyrics() && self.lyric_is_real {
                if !self.config.lyrics_dynamic_width && self.lyric_fixed_h > 20.0 {
                    let rad = if lines >= 2 { 16.0 * scale } else { 18.0 * scale };
                    (self.lyric_fixed_h.round(), rad)
                } else {
                    let a_n = self.lyric_active_sublines.clamp(1, 4) as f32;
                    let n_n = self.lyric_next_sublines.clamp(1, 4) as f32;
                    let p_n = self.lyric_prev_sublines.clamp(1, 4) as f32;
                    let active_h = (active_lh * a_n).max(16.5 * scale);
                    let next_h = (sub_lh * n_n).max(14.0 * scale);
                    let prev_h = (sub_lh * p_n).max(14.0 * scale);
                    match lines {
                        3 => (
                            (prev_h
                                + sentence_gap
                                + active_h
                                + sentence_gap
                                + next_h
                                + 28.0 * scale)
                                .round(),
                            16.0 * scale,
                        ),
                        2 => (
                            (active_h + sentence_gap + next_h + 26.0 * scale).round(),
                            16.0 * scale,
                        ),
                        _ => {
                            let min_h = self.compact_pill_h(scale);
                            let pad_v = if a_n >= 2.0 {
                                22.0 * scale
                            } else if self.is_taskbar_docked() {
                                16.0 * scale
                            } else {
                                18.0 * scale
                            };
                            let h = (active_h + pad_v).max(min_h).round();
                            (h, (h * 0.5).min(20.0 * scale))
                        }
                    }
                }
            } else {
                let h = self.compact_pill_h(scale).round();
                (h, h * 0.5)
            };
            let cap_w = (if self.config.lyrics_show_icon {
                480.0 * scale
            } else {
                460.0 * scale
            })
            .min(CANVAS_W - 24.0);
            (
                self.lyric_pill_measured_w
                    .clamp(150.0 * scale, cap_w),
                h.min(CANVAS_H - 20.0),
                r,
            )
        } else if self.is_idle_brand_pill() {
            let h = self.compact_pill_h(scale).round();
            (h, h, h * 0.5)
        } else {
            // idle_measured_w already includes exact `scale`!
            let h = self.compact_pill_h(scale).round();
            (self.idle_measured_w.clamp(h, 420.0), h, h * 0.5)
        }
    }

    pub fn target_x(&self, w: f32) -> f32 {
        match self.anchor_align {
            0 => 12.0,
            2 => (CANVAS_W - w - 12.0).max(10.0),
            _ => (CANVAS_W - w) * 0.5,
        }
    }

    pub fn is_spring_moving(&self) -> bool {
        let (tw, th, tr) = self.target_size();
        let tx = self.target_x(tw);
        (self.cur_w - tw).abs() > 0.35
            || (self.cur_h - th).abs() > 0.35
            || (self.cur_r - tr).abs() > 0.25
            || (self.cur_x - tx).abs() > 0.35
    }

    /// Returns true ONLY when pixels actually change every frame (springs, live EQ, lyric transitions, FPS overlay, blinking caret).
    /// Static deadline timers (Volume HUD, notification banner, hover/collapse delay, steady lyric lines, idle trim) do NOT spin the GPU!
    pub fn is_animating(&self) -> bool {
        let edge_tucked = self.is_edge_tucked();
        let lyric_mode = !self.expanded && !edge_tucked && self.is_lyric_pill_active();
        let eq_active = self.media.has_session
            && self.media.is_playing
            && !edge_tucked
            && ((self.show_now_playing() && self.expanded_panel == ExpandedPanel::Media)
                || (!self.expanded
                    && !self.show_vol_hud()
                    && !self.show_system_hud()
                    && !self.show_notif_banner()
                    && self.config.show_media_in_idle
                    && !lyric_mode));

        let karaoke_active = lyric_mode
            && self.lyric_is_real
            && self.media.is_playing
            && self.config.lyrics_idle_lines.clamp(1, 3) == 1
            && self.config.lyrics_transition == "karaoke";

        let wavy_active = self.show_now_playing()
            && self.expanded_panel == ExpandedPanel::Media
            && self.media.has_session
            && self.media.is_playing
            && self.config.progress_style == "wavy";

        let lyric_animating = (lyric_mode
            && (self.lyric_anim < 0.999
                || (self.lyric_overflow_px > 0.5
                    && self.lyric_scroll_px + 0.25 < self.lyric_overflow_px
                    && Instant::now()
                        .duration_since(self.lyric_line_started_at)
                        .as_secs_f32()
                        >= 0.65)))
            || (self.show_now_playing()
                && self.expanded_panel == ExpandedPanel::Media
                && self.has_expanded_lyrics()
                && self.lyric_anim < 0.999);

        let title_marquee_active = (self.show_now_playing()
            && self.expanded_panel == ExpandedPanel::Media
            && self.media.is_playing
            && self.title_has_overflow)
            || (lyric_mode && !self.lyric_is_real && self.lyric_overflow_px > 0.5);

        self.is_spring_moving()
            || eq_active
            || karaoke_active
            || wavy_active
            || lyric_animating
            || title_marquee_active
            || self.focused_field.is_some()
    }

    /// Returns the exact microseconds until the earliest one-shot UI deadline expires so the main loop
    /// can sleep completely in kernel (0 GPU frames, 0% CPU) instead of redrawing static frames!
    pub fn next_deadline_us(&self) -> Option<u64> {
        let now = Instant::now();
        let mut soonest: Option<Instant> = None;
        let mut consider = |opt: Option<Instant>| {
            if let Some(t) = opt {
                soonest = Some(match soonest {
                    Some(cur) => cur.min(t),
                    None => t,
                });
            }
        };
        consider(self.hover_open_at);
        consider(self.collapse_at);
        consider(self.edge_reveal_until);
        consider(self.volume_hud_until);
        consider(self.system_hud.as_ref().map(|(_, t)| *t));
        if self.focus_running {
            consider(Some(self.focus_last_tick + std::time::Duration::from_secs(1)));
        }
        if !self.hovered {
            consider(self.notif_until);
        }
        consider(self.idle_trim_at);

        // Schedule exact zero-CPU wakeup for the next synced lyric sentence (or marquee start)!
        if !self.expanded && self.is_lyric_pill_active() {
            if self.lyrics.status == LyricStatus::Ready && self.track_key_matches() {
                let offset = self.effective_lyrics_offset();
                let rate = self.media.effective_rate();
                let elapsed = now.duration_since(self.last_pos_tick).as_secs_f64();
                let est_pos = self.estimate_pos_at(now, elapsed, rate);
                let (cur_at_est, next_t) = self.lyrics.line_at(est_pos, offset);
                let est_idx = cur_at_est.map(|(i, _)| i);
                if est_idx != self.lyric_line_idx {
                    // Line boundary already crossed -> trigger immediate deadline_due wakeup!
                    consider(Some(now));
                } else if let Some(nt) = next_t {
                    let delta = (nt - est_pos) / rate;
                    if delta <= 0.002 {
                        consider(Some(now));
                    } else {
                        consider(Some(
                            now + std::time::Duration::from_micros((delta * 1_000_000.0) as u64),
                        ));
                    }
                }
            }
            if self.lyric_overflow_px > 0.5 && self.lyric_scroll_px < 0.1 {
                consider(Some(
                    self.lyric_line_started_at + std::time::Duration::from_millis(650),
                ));
            }
        }

        // If the FPS counter is visible and still displays a non-zero value from a recently
        // completed animation, schedule a single one-shot wake at +900ms to drop it cleanly to 0Hz
        // and then sleep at 0% CPU.
        if (self.config.show_fps_overlay || self.show_studio()) && self.live_fps > 0 {
            consider(Some(
                self.fps_last_sample + std::time::Duration::from_millis(900),
            ));
        }

        soonest.map(|t| {
            if t <= now {
                500
            } else {
                (t.duration_since(now).as_micros() as u64).max(500)
            }
        })
    }

    /// Returns desired frame interval in microseconds for continuous animations only:
    /// - Caps collapsed lyric transitions and Auto springs to 120Hz unless the user explicitly
    ///   selects higher `target_fps` or `uncap_fps` (never forces spin just for `show_fps_overlay`!)
    /// - 20Hz/30Hz when ONLY tiny EQ bars are moving, 4Hz for blinking caret (near-0% GPU/CPU!)
    pub fn desired_frame_us(&self, effective_hz: u32) -> u64 {
        let explicit_high_hz = self.config.target_fps > 0 || self.config.uncap_fps;
        let full_us = (1_000_000 / effective_hz.clamp(30, 500) as u64).max(1800);
        let auto_spring_us = if explicit_high_hz {
            full_us
        } else {
            full_us.max(8_333) // Cap Auto springs at 120Hz (half GPU frames on 240Hz panels!)
        };
        let lyric_trans_us = if explicit_high_hz {
            full_us
        } else {
            full_us.max(8_333) // 120Hz exact 1/2 VSync lock on 240Hz monitors -> zero beat judder, half GPU!
        };

        if self.active_slider.is_some() {
            full_us
        } else if !self.expanded
            && self.is_lyric_pill_active()
            && (self.lyric_anim < 0.999 || self.is_spring_moving())
        {
            lyric_trans_us
        } else if self.is_spring_moving() {
            auto_spring_us
        } else if self.show_now_playing() && self.has_expanded_lyrics() && self.lyric_anim < 0.999
        {
            lyric_trans_us
        } else if (!self.expanded
            && self.is_lyric_pill_active()
            && self.lyric_overflow_px > 0.5)
            || (self.show_now_playing()
                && self.expanded_panel == ExpandedPanel::Media
                && self.media.is_playing
                && self.title_has_overflow)
        {
            16_666 // 60Hz silky horizontal marquee scroll (long titles/artists or fallback title)
        } else if self.media.has_session && self.media.is_playing {
            if self.expanded {
                if self.wants_live_spectrum() {
                    25_000 // 40Hz crisp live WASAPI FFT visualizer & wavy progress
                } else {
                    33_333 // 30Hz smooth EQ/wavy when expanded
                }
            } else if (self.is_lyric_pill_active()
                && self.config.lyrics_idle_lines.clamp(1, 3) == 1
                && self.config.lyrics_transition == "karaoke")
                || self.wants_live_spectrum()
            {
                33_333 // 30Hz silky low-GPU karaoke sweep or live WASAPI spectrum in collapsed pill
            } else {
                50_000 // 20Hz ultra-low-GPU EQ when collapsed pill
            }
        } else {
            // Caret blink only
            250_000
        }
    }

    /// Advances frame-rate-independent damped springs & timers. Returns any side effects.
    /// Predicts the monotonic smoothed lyric playback position at `now`: advances at
    /// `playback_rate`, smoothly eases toward the SMTC anchor without ever stepping backwards
    /// across a lyric boundary, and snaps cleanly on large seeks (>350ms).
    fn estimate_pos_at(&self, now: Instant, elapsed: f64, rate: f64) -> f64 {
        if !self.media.is_playing {
            return self.display_pos_secs;
        }
        let predicted = self.display_pos_secs + elapsed.max(0.0) * rate;
        let next = if let Some((anchor_pos, anchor_at)) = self.smtc_anchor {
            let target = anchor_pos + now.saturating_duration_since(anchor_at).as_secs_f64() * rate;
            let err = target - predicted;
            if err.abs() > 0.35 {
                target
            } else {
                // Frame-rate-independent exponential convergence toward audio anchor, never backwards!
                let gain = (1.0 - (-6.0 * elapsed.max(0.0)).exp()).clamp(0.0, 1.0);
                (predicted + err * gain).max(self.display_pos_secs)
            }
        } else {
            predicted
        };
        if self.media.duration_secs > 0.0 {
            next.min(self.media.duration_secs).max(0.0)
        } else {
            next.max(0.0)
        }
    }

    pub fn tick(&mut self, dt: f32) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        let now = Instant::now();

        // Count live FPS ONLY during continuous animation bursts (demand-driven idle sleep = 0% GPU, not "1 FPS"!)
        let fps_elapsed = now.duration_since(self.fps_last_sample).as_secs_f32();
        if fps_elapsed > 0.85 {
            if self.live_fps != 0 {
                self.live_fps = 0;
                self.dirty = true;
            }
            self.fps_frames = 1;
            self.fps_last_sample = now;
        } else {
            self.fps_frames += 1;
            if fps_elapsed >= 0.45 {
                let next_fps = if self.fps_frames >= 4 {
                    ((self.fps_frames as f32) / fps_elapsed).round() as u32
                } else {
                    0
                };
                if self.live_fps != next_fps {
                    self.live_fps = next_fps;
                    if self.config.show_fps_overlay || self.show_studio() {
                        self.dirty = true;
                    }
                }
                self.fps_frames = 0;
                self.fps_last_sample = now;
            }
        }

        // Hover-to-open timer
        if let Some(open_at) = self.hover_open_at {
            if now >= open_at {
                self.hover_open_at = None;
                if self.hovered && !self.expanded {
                    self.volume_hud_until = None;
                    self.expanded = true;
                    self.dirty = true;
                }
            }
        }

        // Delayed collapse timer (when instantCollapse is OFF)
        if let Some(col_at) = self.collapse_at {
            if now >= col_at {
                self.collapse_at = None;
                if !self.hovered
                    && !self.settings_open
                    && !self.config.keep_expanded
                    && self.active_slider.is_none()
                    && self.focused_field.is_none()
                {
                    self.expanded = false;
                    self.audio_picker_open = false;
                    self.media_launcher_open = false;
                    self.idle_trim_at = Some(now + std::time::Duration::from_millis(1200));
                    self.dirty = true;
                }
            }
        }

        // Volume HUD auto-dismiss
        if let Some(until) = self.volume_hud_until {
            if now >= until {
                self.volume_hud_until = None;
                self.dirty = true;
            }
        }

        // Edge auto-hide grace timer expiry -> smoothly tuck back to top edge
        if let Some(until) = self.edge_reveal_until {
            if now >= until {
                self.edge_reveal_until = None;
                self.dirty = true;
            }
        }

        // System HUD auto-dismiss (Caps/NumLock, Brightness, Bluetooth/USB, Focus complete)
        if let Some((_, until)) = self.system_hud {
            if now >= until {
                self.system_hud = None;
                self.dirty = true;
            }
        }

        // Pomodoro Focus Timer (event-driven 1Hz tick — zero GPU spin when idle!)
        if self.focus_running {
            let elapsed_secs = now.duration_since(self.focus_last_tick).as_secs() as u32;
            if elapsed_secs >= 1 {
                self.focus_last_tick += std::time::Duration::from_secs(elapsed_secs as u64);
                self.focus_rem_secs = self.focus_rem_secs.saturating_sub(elapsed_secs);
                self.dirty = true;
                if self.focus_rem_secs == 0 {
                    self.focus_running = false;
                    self.focus_rem_secs = self.focus_total_secs;
                    self.on_system_hud(SystemHudKind::FocusComplete);
                }
            }
        }

        // Notification banner auto-dismiss (pauses while hovered so user can read/click!)
        if let Some(until) = self.notif_until {
            if !self.hovered && now >= until {
                self.notif_until = None;
                self.active_notif = None;
                self.dirty = true;
            }
        }

        // Idle RAM & GPU working-set trim (runs in both ultra-low and balanced modes!)
        if let Some(trim_at) = self.idle_trim_at {
            if now >= trim_at {
                self.idle_trim_at = None;
                if !self.expanded && self.config.memory_mode != "performance" {
                    effects.push(UiEffect::TrimRam);
                }
            }
        }

        // Smooth sub-10ms monotonic playback clock (rate-aware + anchor-convergent, zero backward snap!)
        if self.media.is_playing
            && self.active_slider.map(|s| s.0) != Some(SliderId::Seek)
            && self.seek_hold_until.map(|t| now > t).unwrap_or(true)
        {
            let elapsed = now.duration_since(self.last_pos_tick).as_secs_f64();
            if elapsed > 0.0 {
                let rate = self.media.effective_rate();
                self.display_pos_secs = self.estimate_pos_at(now, elapsed, rate);
                self.last_pos_tick = now;
            }
        } else {
            self.last_pos_tick = now;
            // Clear stale anchor while paused or seeking so resuming NEVER adds paused wall time!
            self.smtc_anchor = None;
        }

        self.sync_active_lyric(now, dt);

        // Ping-pong marquee clock for long song titles/artists (Now Playing or fallback lyric pill)
        if self.show_now_playing() || (self.is_lyric_pill_active() && !self.lyric_is_real) {
            self.title_marquee_secs = (self.title_marquee_secs + dt) % 3600.0;
        } else {
            self.title_marquee_secs = 0.0;
        }

        // Equalizer, smoothed visualizer & wavy progress bar phases
        if self.media.has_session && self.media.is_playing {
            self.eq_phase = (self.eq_phase + dt * 6.5) % (std::f32::consts::TAU * 100.0);
            self.wavy_phase = (self.wavy_phase + dt * 5.2) % (std::f32::consts::TAU * 100.0);
        }
        // Frame-rate-independent 4-bar visualizer smoothing (zero 4<->5 bar geometry flicker!)
        let has_signal = self.spectrum_bands.iter().any(|&v| v > 0.01);
        if has_signal && self.media.is_playing && self.config.visualizer_style != "classic" {
            self.viz_live_seen = (self.viz_live_seen + dt * 4.0).min(1.0);
        } else {
            self.viz_live_seen = (self.viz_live_seen - dt * 0.8).max(0.0);
        }
        let freqs = [1.0f32, 1.35, 0.85, 1.18];
        let offsets = [0.0f32, 1.2, 2.4, 0.6];
        let live_targets = [
            self.spectrum_bands[0],
            (self.spectrum_bands[1] * 0.65 + self.spectrum_bands[2] * 0.35),
            (self.spectrum_bands[2] * 0.45 + self.spectrum_bands[3] * 0.55),
            (self.spectrum_bands[3] * 0.35 + self.spectrum_bands[4] * 0.65),
        ];
        let alpha = (1.0 - (-14.0 * dt.clamp(0.001, 0.05)).exp()).clamp(0.05, 1.0);
        for i in 0..4 {
            let target = if !self.media.is_playing {
                0.30
            } else if self.config.visualizer_style == "classic" || self.viz_live_seen <= 0.01 {
                0.30 + 0.70 * ((self.eq_phase * freqs[i] + offsets[i]).sin() * 0.5 + 0.5)
            } else {
                // Blend smoothly between live FFT energy and classic sine during transitions
                let sine_lvl =
                    0.30 + 0.70 * ((self.eq_phase * freqs[i] + offsets[i]).sin() * 0.5 + 0.5);
                let live_lvl = (0.28 + live_targets[i].clamp(0.0, 1.0) * 0.72).clamp(0.28, 1.0);
                sine_lvl + (live_lvl - sine_lvl) * self.viz_live_seen
            };
            self.viz_smooth[i] += (target - self.viz_smooth[i]) * alpha;
        }

        // Critically-damped exponential spring interpolation (identically silky at 60Hz..360Hz!)
        let (tw, th, tr) = self.target_size();
        let tx = self.target_x(tw);
        if self.config.reduce_motion {
            self.cur_w = tw;
            self.cur_h = th;
            self.cur_r = tr;
            self.cur_x = tx;
        } else {
            let speed = 18.0 * self.config.animation_speed.clamp(0.3, 2.0);
            let alpha = 1.0 - (-speed * dt.clamp(0.001, 0.05)).exp();
            self.cur_w += (tw - self.cur_w) * alpha;
            self.cur_h += (th - self.cur_h) * alpha;
            self.cur_r += (tr - self.cur_r) * alpha;
            self.cur_x += (tx - self.cur_x) * alpha;
            if (self.cur_w - tw).abs() < 0.35 {
                self.cur_w = tw;
            }
            if (self.cur_h - th).abs() < 0.35 {
                self.cur_h = th;
            }
            if (self.cur_r - tr).abs() < 0.25 {
                self.cur_r = tr;
            }
            if (self.cur_x - tx).abs() < 0.35 {
                self.cur_x = tx;
            }
        }

        self.capsule_rect = RectF {
            x: self.cur_x,
            y: self.capsule_y(self.cur_h),
            w: self.cur_w,
            h: self.cur_h,
        };
        effects
    }

    pub fn on_hover_enter(&mut self) {
        self.hovered = true;
        self.collapse_at = None;
        self.edge_reveal_until = None;
        self.idle_trim_at = None;
        // When a notification banner is showing, hovering keeps it open for reading/clicking
        // instead of immediately replacing it with the media player!
        if self.show_notif_banner() {
            self.dirty = true;
            return;
        }
        if !self.expanded && self.config.hover_to_open {
            let delay_ms = self.config.hover_open_delay_ms as u64;
            if delay_ms == 0 {
                self.volume_hud_until = None;
                self.expanded = true;
            } else {
                self.hover_open_at =
                    Some(Instant::now() + std::time::Duration::from_millis(delay_ms));
            }
        }
        self.dirty = true;
    }

    pub fn on_hover_leave(&mut self) {
        self.hovered = false;
        self.hover_open_at = None;

        // While Settings Studio is open or typing in an input field, NEVER auto-collapse on cursor leave!
        if self.settings_open || self.active_slider.is_some() || self.focused_field.is_some() {
            return;
        }

        if self.active_notif.is_some() && !self.expanded {
            // Give a short grace period after cursor leaves notification banner
            self.notif_until = Some(Instant::now() + std::time::Duration::from_millis(1200));
            self.dirty = true;
        }

        if self.expanded && !self.config.keep_expanded {
            if self.config.instant_collapse {
                // Instant 0ms collapse the exact moment cursor exits Dynamic Island border!
                self.expanded = false;
                self.audio_picker_open = false;
                self.media_launcher_open = false;
                self.idle_trim_at = Some(Instant::now() + std::time::Duration::from_millis(1200));
            } else if self.config.auto_collapse_ms > 0 {
                self.collapse_at = Some(
                    Instant::now()
                        + std::time::Duration::from_millis(self.config.auto_collapse_ms as u64),
                );
            }
            self.dirty = true;
        }
        if self.config.auto_hide_edge && !self.expand_up {
            // Tuck straight back to the top-edge lip without lingering on any compact pill
            self.edge_reveal_until = None;
            self.dirty = true;
        }
    }

    pub fn on_stats_update(&mut self, stats: SystemStats) {
        if stats.ram_total_gb > 0.1 || stats.cpu_percent > 0 || !self.cpu_history.is_empty() {
            if self.cpu_history.len() >= 24 {
                self.cpu_history.remove(0);
            }
            self.cpu_history.push(stats.cpu_percent.min(100));
            if self.ram_history.len() >= 24 {
                self.ram_history.remove(0);
            }
            self.ram_history.push(stats.ram_percent.min(100));
        }
        self.stats = stats;
        self.dirty = true;
    }

    pub fn on_volume_external(&mut self, vol: VolumeState) {
        self.volume = vol;
        if self.config.show_volume_hud && !self.expanded {
            self.volume_hud_until = Some(Instant::now() + std::time::Duration::from_millis(1600));
        }
        self.dirty = true;
    }

    pub fn on_media_update(&mut self, mut media: MediaInfo) {
        let new_vid = media
            .browser_tab_hint
            .as_ref()
            .and_then(|h| h.video_id.as_deref());
        let old_vid = self
            .media
            .browser_tab_hint
            .as_ref()
            .and_then(|h| h.video_id.as_deref());
        let track_changed = media.title.trim() != self.media.title.trim()
            || media.artist.trim() != self.media.artist.trim()
            || (new_vid.is_some() && old_vid.is_some() && new_vid != old_vid);
        let seek_locked = self
            .seek_hold_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        let now = Instant::now();
        if self.active_slider.map(|s| s.0) != Some(SliderId::Seek)
            && !seek_locked
            && (track_changed || media.has_valid_position)
        {
            if track_changed && !media.has_valid_position {
                self.display_pos_secs = 0.0;
                self.smtc_anchor = None;
                self.last_pos_tick = now;
            } else {
                let rate = media.effective_rate();
                let hop = if media.is_playing {
                    media
                        .position_updated_at
                        .map(|t| now.saturating_duration_since(t).as_secs_f64())
                        .unwrap_or(0.0)
                        .min(1.0)
                        * rate
                } else {
                    0.0
                };
                let pos = if media.duration_secs > 0.0 {
                    (media.position_secs + hop).min(media.duration_secs)
                } else {
                    media.position_secs + hop
                };
                // Only keep a live convergence anchor when actively playing with a valid SMTC timeline!
                self.smtc_anchor = if media.is_playing && media.has_valid_position {
                    Some((pos, now))
                } else {
                    None
                };
                // Snap immediately on track change, pause/resume, or real seek (>350ms drift).
                // For Apple Music during continuous playback, ignore small backward jitter (<1.2s)
                // so integer-second UIA ticks never stutter or re-trigger a previous lyric line.
                let diff = pos - self.display_pos_secs;
                let apple_back_jitter = !track_changed
                    && media.is_apple_music
                    && media.is_playing
                    && self.media.is_playing
                    && diff < 0.0
                    && diff > -1.2;
                let snap = track_changed
                    || !media.is_playing
                    || !self.media.is_playing
                    || (!apple_back_jitter && diff.abs() > 0.35);
                if snap {
                    self.display_pos_secs = pos;
                    self.last_pos_tick = now;
                }
            }
        } else if !media.is_playing {
            self.smtc_anchor = None;
        }
        if track_changed {
            self.spotify_liked_local = None;
            self.was_spotify_track = false;
            self.shuffle_local = None;
            self.repeat_local = None;
            self.art = None;
            self.art_id = 0;
            self.lyric_line_idx = None;
            self.lyric_cur_text.clear();
            self.lyric_prev_text.clear();
            self.title_marquee_secs = 0.0;
            self.title_has_overflow = false;
            self.lyric_is_real = false;
            self.lyric_anim = 1.0;
            self.lyric_cur_w = 0.0;
            self.lyric_prev_w = 0.0;
            self.lyric_prev_scroll_px = 0.0;
            self.lyric_overflow_px = 0.0;
            self.lyric_scroll_px = 0.0;
        }
        if let Some(liked) = media.spotify_liked {
            self.spotify_liked_local = Some(liked);
        }
        if media.shuffle_active != self.media.shuffle_active {
            self.shuffle_local = Some(media.shuffle_active);
        }
        if media.repeat_mode != self.media.repeat_mode {
            self.repeat_local = Some(media.repeat_mode);
        }
        if !track_changed
            && media.thumbnail_id != 0
            && media.thumbnail_id == self.media.thumbnail_id
            && media.thumbnail_bytes.is_none()
            && self.media.thumbnail_bytes.is_some()
        {
            media.thumbnail_bytes = self.media.thumbnail_bytes.take();
        }
        self.media = media;
        if self.is_spotify_active() {
            self.was_spotify_track = true;
        }
        self.sync_active_lyric(now, 0.0);
        self.dirty = true;
    }

    pub fn on_mouse_move(&mut self, x: f32, y: f32) -> Vec<UiEffect> {
        let prev_hov = if self.expanded && self.active_slider.is_none() {
            self.widgets
                .iter()
                .rposition(|w| w.rect.contains(self.mouse_x, self.mouse_y))
        } else {
            None
        };
        let prev_lyr_hov = self
            .lyrics_stage_rect
            .map(|r| r.contains(self.mouse_x, self.mouse_y))
            .unwrap_or(false);
        self.mouse_x = x;
        self.mouse_y = y;
        let mut effects = Vec::new();
        if let Some((sid, rect, min, max)) = self.active_slider {
            self.apply_slider_pos(sid, rect, min, max, x, &mut effects, false);
            self.dirty = true;
        } else if self.expanded {
            let next_hov = self
                .widgets
                .iter()
                .rposition(|w| w.rect.contains(x, y));
            let next_lyr_hov = self
                .lyrics_stage_rect
                .map(|r| r.contains(x, y))
                .unwrap_or(false);
            if next_hov != prev_hov || next_lyr_hov != prev_lyr_hov {
                self.dirty = true;
            }
        }
        effects
    }

    /// Returns `(effects, can_start_drag)`.
    pub fn on_mouse_down(&mut self, x: f32, y: f32) -> (Vec<UiEffect>, bool) {
        self.mouse_x = x;
        self.mouse_y = y;
        let mut effects = Vec::new();

        // Commit any open text field if clicking outside it
        let clicked_widget = self
            .widgets
            .iter()
            .rev()
            .find(|w| w.rect.contains(x, y))
            .map(|w| (w.rect, w.action.clone()));

        if let Some(prev_field) = self.focused_field {
            let same_field = matches!(
                clicked_widget,
                Some((_, WidgetAction::FocusField(f))) if f == prev_field
            );
            if !same_field {
                self.commit_focused_field(&mut effects);
                effects.push(UiEffect::SetFocusable(false));
            }
        }

        if let Some((rect, action)) = clicked_widget {
            match action {
                WidgetAction::MediaPrev => effects.push(UiEffect::MediaCmd(MediaCommand::Previous)),
                WidgetAction::MediaToggle => {
                    effects.push(UiEffect::MediaCmd(MediaCommand::TogglePlay))
                }
                WidgetAction::MediaNext => effects.push(UiEffect::MediaCmd(MediaCommand::Next)),
                WidgetAction::MediaShuffle => {
                    let cur = self.shuffle_local.unwrap_or(self.media.shuffle_active);
                    self.shuffle_local = Some(!cur);
                    effects.push(UiEffect::MediaCmd(MediaCommand::ToggleShuffle));
                }
                WidgetAction::MediaRepeat => {
                    let cur = self.repeat_local.unwrap_or(self.media.repeat_mode);
                    self.repeat_local = Some((cur + 1) % 3);
                    effects.push(UiEffect::MediaCmd(MediaCommand::CycleRepeat));
                }
                WidgetAction::MediaLike => {
                    if self.media.can_like {
                        self.spotify_liked_local = Some(!self.spotify_liked_local.unwrap_or(false));
                        effects.push(UiEffect::MediaCmd(MediaCommand::ToggleLike));
                    } else if !self.spotify_connected || self.config.spotify_client_id.trim().is_empty() {
                        self.settings_open = true;
                        self.studio_tab = StudioTab::Island;
                        self.scroll_y = 0.0;
                    } else {
                        self.spotify_liked_local = Some(!self.spotify_liked_local.unwrap_or(false));
                        effects.push(UiEffect::MediaCmd(MediaCommand::ToggleLike));
                    }
                }
                WidgetAction::MediaSwitch => {
                    effects.push(UiEffect::MediaCmd(MediaCommand::SwitchSession(1)))
                }
                WidgetAction::MediaTabSwitch => {
                    effects.push(UiEffect::MediaCmd(MediaCommand::SwitchBrowserTab(1)))
                }
                WidgetAction::ToggleMediaLauncher => {
                    self.media_launcher_open = !self.media_launcher_open;
                    if self.media_launcher_open {
                        self.audio_picker_open = false;
                    }
                }
                WidgetAction::LaunchMediaUrl(url) => {
                    self.media_launcher_open = false;
                    effects.push(UiEffect::OpenFilePath(url.to_string()));
                }
                WidgetAction::ActivateMediaSource => {
                    effects.push(UiEffect::ActivateMediaSource);
                }
                WidgetAction::CloseMediaTab => {
                    effects.push(UiEffect::CloseMediaTab);
                }
                WidgetAction::ToggleMute => effects.push(UiEffect::ToggleMute),
                WidgetAction::ToggleAudioPicker => {
                    self.audio_picker_open = !self.audio_picker_open;
                    if self.audio_picker_open {
                        self.media_launcher_open = false;
                    }
                    self.picker_scroll_y = 0.0;
                    if self.audio_picker_open {
                        effects.push(UiEffect::RefreshAudioDevices);
                        effects.push(UiEffect::RefreshAppAudioSessions);
                    }
                }
                WidgetAction::SelectAudioDrawerTab(tab) => {
                    self.audio_drawer_tab = tab;
                    self.picker_scroll_y = 0.0;
                    match tab {
                        AudioDrawerTab::Output => effects.push(UiEffect::RefreshAudioDevices),
                        AudioDrawerTab::Mixer => effects.push(UiEffect::RefreshAppAudioSessions),
                    }
                }
                WidgetAction::SelectAudioDevice(id) => {
                    for d in &mut self.audio_devices {
                        d.is_default = d.id == id;
                    }
                    effects.push(UiEffect::SetAudioOutputDevice(id));
                }
                WidgetAction::ToggleAppAudioMute(idx) => {
                    if let Some(sess) = self.app_audio_sessions.get_mut(idx) {
                        sess.muted = !sess.muted;
                        effects.push(UiEffect::SetAppAudioMute(sess.id.clone(), sess.muted));
                    }
                }
                WidgetAction::RefreshAppAudioSessions => {
                    effects.push(UiEffect::RefreshAppAudioSessions);
                }
                WidgetAction::OpenSystemMonitor => {
                    effects.push(UiEffect::OpenSystemMonitor);
                }
                WidgetAction::OpenStudio => {
                    self.expanded = true;
                    self.settings_open = true;
                    self.audio_picker_open = false;
                    self.media_launcher_open = false;
                    self.scroll_y = 0.0;
                }
                WidgetAction::CloseStudio => {
                    self.settings_open = false;
                    self.focused_field = None;
                    effects.push(UiEffect::SetFocusable(false));
                }
                WidgetAction::CollapseAll => {
                    self.settings_open = false;
                    self.expanded = false;
                    self.audio_picker_open = false;
                    self.media_launcher_open = false;
                    self.focused_field = None;
                    self.idle_trim_at = Some(Instant::now() + std::time::Duration::from_millis(1200));
                    effects.push(UiEffect::SetFocusable(false));
                }
                WidgetAction::SelectTab(tab) => {
                    self.studio_tab = tab;
                    self.scroll_y = 0.0;
                }
                WidgetAction::ResetConfig => effects.push(UiEffect::ResetConfig),
                WidgetAction::SetTargetFpsAuto => {
                    self.config.target_fps = 0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetMemoryMode(m) => {
                    self.config.memory_mode = m.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleUncap => {
                    self.config.uncap_fps = !self.config.uncap_fps;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleReduceMotion => {
                    self.config.reduce_motion = !self.config.reduce_motion;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleShowFps => {
                    self.config.show_fps_overlay = !self.config.show_fps_overlay;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetFontSharpness(m) => {
                    self.config.font_sharpness = m.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetFontFamily(f) => {
                    self.config.font_family = f.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetGlassPreset(p) => {
                    self.config.glass_preset = p.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAmbientGlow => {
                    self.config.ambient_glow = !self.config.ambient_glow;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetAccent(hex) => {
                    self.config.accent_color = hex.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetDockPosition(pos) => {
                    self.config.dock_position = pos.to_string();
                    effects.push(UiEffect::SaveConfig);
                    effects.push(UiEffect::RepositionWindow);
                }
                WidgetAction::ToggleHoverOpen => {
                    self.config.hover_to_open = !self.config.hover_to_open;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleInstantCollapse => {
                    self.config.instant_collapse = !self.config.instant_collapse;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLyrics => {
                    self.config.show_lyrics = !self.config.show_lyrics;
                    if self.config.show_lyrics {
                        self.sync_active_lyric(Instant::now(), 0.0);
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLyricsIcon => {
                    self.config.lyrics_show_icon = !self.config.lyrics_show_icon;
                    self.lyric_cur_w = 0.0;
                    self.lyric_scroll_px = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleWebBrowsingMode => {
                    self.config.web_browsing_mode = !self.config.web_browsing_mode;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLyricsIdleLines(n) => {
                    self.config.lyrics_idle_lines = n.clamp(1, 3);
                    self.lyric_cur_w = 0.0;
                    self.lyric_scroll_px = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLyricsDynamicWidth => {
                    self.config.lyrics_dynamic_width = !self.config.lyrics_dynamic_width;
                    self.lyric_cur_w = 0.0;
                    self.lyric_scroll_px = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLyricsAlign(align) => {
                    self.config.lyrics_align = align.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLyricsTransition(mode) => {
                    self.config.lyrics_transition = mode.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAutoBtLyricsOffset => {
                    self.config.auto_bt_lyrics_offset = !self.config.auto_bt_lyrics_offset;
                    self.sync_active_lyric(Instant::now(), 0.0);
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::NudgeSongLyricOffset(delta) => {
                    let cur = self.current_song_offset();
                    if self.set_active_song_offset(cur + delta) {
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::SyncToLyricLine(target_idx) => {
                    if let Some(line) = self.lyrics.lines.get(target_idx) {
                        if !line.text.trim().is_empty() {
                            // Solve for song_offset so `display_pos_secs - (base + song_offset) == line.time_secs + 0.05`
                            let needed = (self.display_pos_secs
                                - line.time_secs
                                - crate::lyrics::BASE_LYRIC_DELAY_SECS
                                - self.base_lyrics_offset()
                                - 0.05) as f32;
                            if self.set_active_song_offset(needed) {
                                effects.push(UiEffect::SaveConfig);
                            }
                        }
                    }
                }
                WidgetAction::ResetSongLyricOffset => {
                    if let Some(key) = self.active_song_offset_key() {
                        if self.config.song_lyrics_offsets.remove(&key).is_some() {
                            self.sync_active_lyric(Instant::now(), 0.0);
                            effects.push(UiEffect::SaveConfig);
                        }
                    }
                }
                WidgetAction::SetVisualizerStyle(style) => {
                    self.config.visualizer_style = style.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetProgressStyle(style) => {
                    self.config.progress_style = style.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetIslandShape(shape) => {
                    self.config.island_shape = shape.to_string();
                    self.capsule_rect.y = self.capsule_y(self.cur_h);
                    effects.push(UiEffect::SaveConfig);
                    effects.push(UiEffect::RepositionWindow);
                }
                WidgetAction::ToggleCtrlClickThrough => {
                    self.config.ctrl_click_through = !self.config.ctrl_click_through;
                    if !self.config.ctrl_click_through {
                        self.ctrl_passthrough = false;
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAutoHideEdge => {
                    self.config.auto_hide_edge = !self.config.auto_hide_edge;
                    self.edge_reveal_until = None;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleKeepExpanded => {
                    self.config.keep_expanded = !self.config.keep_expanded;
                    if self.config.keep_expanded {
                        self.expanded = true;
                        self.collapse_at = None;
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleMagneticSnap => {
                    self.config.magnetic_snap = !self.config.magnetic_snap;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleSystemHuds => {
                    self.config.show_system_huds = !self.config.show_system_huds;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleHideNativeVolumeFlyout => {
                    self.config.hide_native_volume_flyout = !self.config.hide_native_volume_flyout;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleHideNativeBrightnessFlyout => {
                    self.config.hide_native_brightness_flyout =
                        !self.config.hide_native_brightness_flyout;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLockPosition => {
                    self.config.lock_position = !self.config.lock_position;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SelectExpandedPanel(panel) => {
                    self.audio_picker_open = false;
                    self.media_launcher_open = false;
                    self.expanded_panel = panel;
                    if panel == ExpandedPanel::Notifications {
                        self.mark_notifications_read();
                        self.notif_scroll_y = 0.0;
                    } else if panel == ExpandedPanel::Vpn && !self.vpn_initialized {
                        self.vpn_initialized = true;
                        effects.push(UiEffect::VpnRefresh);
                    }
                }
                WidgetAction::ToggleExpandedPanel(panel) => {
                    let is_enabled = self.is_expanded_panel_enabled(panel);
                    if is_enabled {
                        // Never allow disabling the last remaining expanded page
                        if self.enabled_expanded_panels().len() > 1 {
                            self.config
                                .disabled_expanded_panels
                                .retain(|k| ExpandedPanel::from_key(k) != Some(panel));
                            self.config
                                .disabled_expanded_panels
                                .push(panel.key().to_string());
                            self.ensure_valid_expanded_panel();
                            effects.push(UiEffect::SaveConfig);
                        }
                    } else {
                        self.config
                            .disabled_expanded_panels
                            .retain(|k| ExpandedPanel::from_key(k) != Some(panel));
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::MoveExpandedPanelUp(panel) => {
                    let mut order = self.ordered_expanded_panels();
                    if let Some(pos) = order.iter().position(|&p| p == panel) {
                        if pos > 0 {
                            order.swap(pos - 1, pos);
                            self.config.expanded_panels_order =
                                order.into_iter().map(|p| p.key().to_string()).collect();
                            effects.push(UiEffect::SaveConfig);
                        }
                    }
                }
                WidgetAction::MoveExpandedPanelDown(panel) => {
                    let mut order = self.ordered_expanded_panels();
                    if let Some(pos) = order.iter().position(|&p| p == panel) {
                        if pos + 1 < order.len() {
                            order.swap(pos, pos + 1);
                            self.config.expanded_panels_order =
                                order.into_iter().map(|p| p.key().to_string()).collect();
                            effects.push(UiEffect::SaveConfig);
                        }
                    }
                }
                WidgetAction::ResetExpandedPanels => {
                    self.config.expanded_panels_order = ExpandedPanel::ALL
                        .iter()
                        .map(|p| p.key().to_string())
                        .collect();
                    self.config.disabled_expanded_panels.clear();
                    self.ensure_valid_expanded_panel();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::FocusToggleRun => {
                    self.focus_running = !self.focus_running;
                    self.focus_last_tick = Instant::now();
                }
                WidgetAction::FocusReset => {
                    self.focus_running = false;
                    self.focus_rem_secs = self.focus_total_secs;
                    self.focus_last_tick = Instant::now();
                }
                WidgetAction::FocusSetMinutes(mins) => {
                    let secs = mins.clamp(1, 1440) * 60;
                    self.apply_focus_duration(secs, &mut effects);
                }
                WidgetAction::FocusAdjustSecs(delta) => {
                    self.step_focus_duration(delta, &mut effects);
                }
                WidgetAction::ShelfOpenFile(idx) => {
                    if let Some(p) = self.config.pinned_files.get(idx).cloned() {
                        effects.push(UiEffect::OpenFilePath(p));
                    }
                }
                WidgetAction::ShelfDragFile(idx) => {
                    if let Some(p) = self.config.pinned_files.get(idx).cloned() {
                        effects.push(UiEffect::StartFileDragOut(p));
                    }
                }
                WidgetAction::ShelfRemoveFile(idx) => {
                    if idx < self.config.pinned_files.len() {
                        self.config.pinned_files.remove(idx);
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::ShelfClearAll => {
                    if !self.config.pinned_files.is_empty() {
                        self.config.pinned_files.clear();
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::ToggleClock => {
                    self.config.show_clock = !self.config.show_clock;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleClock24h => {
                    self.config.clock_24h = !self.config.clock_24h;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleSysStats => {
                    self.config.show_sys_stats = !self.config.show_sys_stats;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleBattery => {
                    self.config.show_battery = !self.config.show_battery;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::TogglePrivacyDots => {
                    self.config.show_privacy_dots = !self.config.show_privacy_dots;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleNotifications => {
                    self.config.show_notifications = !self.config.show_notifications;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleHideNativeNotifications => {
                    self.config.hide_native_notifications = !self.config.hide_native_notifications;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::OpenNotif => {
                    if let Some(n) = self.active_notif.take() {
                        self.notif_until = None;
                        effects.push(UiEffect::ActivateNotification {
                            target_hwnd: n.target_hwnd,
                            app_match_hint: n.app_match_hint,
                        });
                    }
                }
                WidgetAction::DismissNotif => {
                    self.active_notif = None;
                    self.notif_until = None;
                }
                WidgetAction::NotifOpenItem(idx) => {
                    if let Some(item) = self.notif_history.get_mut(idx) {
                        item.unread = false;
                        effects.push(UiEffect::ActivateNotification {
                            target_hwnd: item.banner.target_hwnd,
                            app_match_hint: item.banner.app_match_hint.clone(),
                        });
                    }
                }
                WidgetAction::NotifRemoveItem(idx) => {
                    if idx < self.notif_history.len() {
                        let removed = self.notif_history.remove(idx);
                        if self
                            .active_notif
                            .as_ref()
                            .is_some_and(|a| a.id == removed.banner.id)
                        {
                            self.active_notif = None;
                            self.notif_until = None;
                        }
                        if self.notif_history.is_empty() {
                            self.notif_scroll_y = 0.0;
                            self.notif_max_scroll = 0.0;
                        } else {
                            self.notif_scroll_y =
                                self.notif_scroll_y.clamp(0.0, self.notif_max_scroll);
                        }
                        if let Some(uid) = removed.banner.winrt_id {
                            effects.push(UiEffect::RemoveSystemNotification(uid));
                        }
                    }
                }
                WidgetAction::NotifClearAll => {
                    self.notif_history.clear();
                    self.notif_scroll_y = 0.0;
                    self.notif_max_scroll = 0.0;
                    self.active_notif = None;
                    self.notif_until = None;
                    effects.push(UiEffect::ClearNotifications);
                }
                WidgetAction::VpnRefresh => {
                    self.vpn_initialized = true;
                    self.vpn.loading_servers = true;
                    effects.push(UiEffect::VpnRefresh);
                }
                WidgetAction::VpnSteamAction => {
                    if self.vpn.status == VpnStatus::Connected
                        && matches!(
                            self.vpn.steam_status,
                            SteamCheckStatus::Blocked | SteamCheckStatus::PartialStore
                        )
                    {
                        effects.push(UiEffect::VpnConnectAuto);
                    } else {
                        effects.push(UiEffect::VpnCheckSteam);
                    }
                }
                WidgetAction::VpnToggleConnect => {
                    if matches!(self.vpn.status, VpnStatus::Connected | VpnStatus::Connecting) {
                        effects.push(UiEffect::VpnDisconnect);
                    } else if self.vpn_selected_country == "AUTO" {
                        effects.push(UiEffect::VpnConnectAuto);
                    } else if let Some(srv) = self.vpn_selected_server() {
                        effects.push(UiEffect::VpnConnectServer(srv));
                    } else {
                        effects.push(UiEffect::VpnRefresh);
                    }
                }
                WidgetAction::VpnSwitchNow => {
                    if self.vpn_selected_country == "AUTO" {
                        effects.push(UiEffect::VpnConnectAuto);
                    } else if let Some(srv) = self.vpn_selected_server() {
                        effects.push(UiEffect::VpnConnectServer(srv));
                    }
                }
                WidgetAction::VpnSelectAuto => {
                    self.vpn_selected_country = "AUTO".to_string();
                    self.vpn_selected_server_idx = 0;
                }
                WidgetAction::VpnSelectCountry(code) => {
                    self.vpn_selected_country = code;
                    self.vpn_selected_server_idx = 0;
                }
                WidgetAction::VpnCountryPagePrev => {
                    self.vpn_country_page = self.vpn_country_page.saturating_sub(1);
                }
                WidgetAction::VpnCountryPageNext => {
                    let per_page = 5usize;
                    let max_page = self.vpn.countries.len().saturating_sub(1) / per_page;
                    if self.vpn_country_page < max_page {
                        self.vpn_country_page += 1;
                    }
                }
                WidgetAction::VpnPrevServer => {
                    let cnt = self.vpn_servers_for_selected_country().len();
                    if cnt > 0 {
                        self.vpn_selected_server_idx = if self.vpn_selected_server_idx == 0 {
                            cnt - 1
                        } else {
                            self.vpn_selected_server_idx - 1
                        };
                    }
                }
                WidgetAction::VpnNextServer => {
                    let cnt = self.vpn_servers_for_selected_country().len();
                    if cnt > 0 {
                        self.vpn_selected_server_idx = (self.vpn_selected_server_idx + 1) % cnt;
                    }
                }
                WidgetAction::ToggleFullscreenHide => {
                    self.config.fullscreen_auto_hide = !self.config.fullscreen_auto_hide;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleGhostMode => {
                    self.config.ghost_mode = !self.config.ghost_mode;
                    effects.push(UiEffect::ApplyGhostMode(self.config.ghost_mode));
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleStartWithWindows => {
                    self.config.start_with_windows = !self.config.start_with_windows;
                    effects.push(UiEffect::ApplyStartWithWindows(self.config.start_with_windows));
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLanguage(code) => {
                    self.config.language = code.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SpotifyConnect => {
                    effects.push(UiEffect::SpotifyConnect);
                }
                WidgetAction::SpotifyDisconnect => {
                    effects.push(UiEffect::SpotifyDisconnect);
                }
                WidgetAction::CopySpotifyUri => {
                    self.spotify_uri_copied_until =
                        Some(Instant::now() + std::time::Duration::from_secs(2));
                    effects.push(UiEffect::CopyText(
                        crate::spotify_auth::REDIRECT_URI.to_string(),
                    ));
                }
                WidgetAction::FocusField(field) => {
                    self.focused_field = Some(field);
                    self.edit_buffer = self.read_field_text(field);
                    self.edit_replace_on_type = field == FieldId::FocusDuration;
                    effects.push(UiEffect::SetFocusable(true));
                }
                WidgetAction::DragSlider { id, min, max } => {
                    self.active_slider = Some((id, rect, min, max));
                    self.apply_slider_pos(id, rect, min, max, x, &mut effects, false);
                }
            }
            self.dirty = true;
            return (effects, false);
        }

        // Clicking empty surface inside capsule arms free drag-anywhere
        // (short click without drag expands collapsed pill via on_pill_click on mouse-up!)
        let in_capsule = self.capsule_rect.contains(x, y);
        let drag_ok = in_capsule
            && (!self.expanded
                || self.show_now_playing()
                || (self.show_studio() && y <= self.capsule_rect.y + 48.0));
        (effects, drag_ok)
    }

    pub fn on_mouse_up(&mut self, x: f32) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        if let Some((sid, rect, min, max)) = self.active_slider.take() {
            self.apply_slider_pos(sid, rect, min, max, x, &mut effects, true);
            if matches!(
                sid,
                SliderId::AnimSpeed
                    | SliderId::LyricsTransSpeed
                    | SliderId::LyricsOffset
                    | SliderId::LyricsBtOffset
                    | SliderId::FontScale
                    | SliderId::FontWeight
                    | SliderId::GlassOpacity
                    | SliderId::Specular
                    | SliderId::Shadow
                    | SliderId::HoverDelay
                    | SliderId::AutoCollapse
                    | SliderId::NotifDuration
                    | SliderId::IslandScale
            ) {
                effects.push(UiEffect::SaveConfig);
            }
            if !self.hovered && !self.settings_open && self.config.instant_collapse {
                self.expanded = false;
                self.audio_picker_open = false;
                self.media_launcher_open = false;
                self.idle_trim_at = Some(Instant::now() + std::time::Duration::from_millis(1200));
            }
            self.dirty = true;
        }
        effects
    }

    pub fn on_wheel(&mut self, delta: i32) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        if self.show_studio() {
            self.scroll_y = (self.scroll_y - (delta as f32) * 0.35).clamp(0.0, self.max_scroll);
            self.dirty = true;
        } else if self.show_now_playing() && self.audio_picker_open {
            let hovered_app_idx = if self.audio_drawer_tab == AudioDrawerTab::Mixer {
                self.widgets.iter().rev().find_map(|w| {
                    if !w.rect.contains(self.mouse_x, self.mouse_y) {
                        return None;
                    }
                    match w.action {
                        WidgetAction::ToggleAppAudioMute(i)
                        | WidgetAction::DragSlider {
                            id: SliderId::AppVolume(i),
                            ..
                        } => Some(i),
                        _ => None,
                    }
                })
            } else {
                None
            };
            if let Some(idx) = hovered_app_idx {
                if let Some(sess) = self.app_audio_sessions.get_mut(idx) {
                    let step = if delta > 0 { 5 } else { -5 };
                    let next = (sess.volume as i32 + step).clamp(0, 100) as u32;
                    let next_muted = next == 0;
                    if sess.volume != next || sess.muted != next_muted {
                        sess.volume = next;
                        sess.muted = next_muted;
                        effects.push(UiEffect::SetAppAudioVolume(sess.id.clone(), next));
                        self.dirty = true;
                    }
                }
            } else if self.picker_max_scroll > 0.0 {
                self.picker_scroll_y = (self.picker_scroll_y - (delta as f32) * 0.35)
                    .clamp(0.0, self.picker_max_scroll);
                self.dirty = true;
            }
        } else if self.show_now_playing() && !self.audio_picker_open {
            let over_volume = self.expanded_panel == ExpandedPanel::Media
                && self.widgets.iter().any(|w| {
                    matches!(
                        w.action,
                        WidgetAction::ToggleMute
                            | WidgetAction::DragSlider {
                                id: SliderId::Volume,
                                ..
                            }
                    ) && w.rect.contains(self.mouse_x, self.mouse_y)
                });
            let over_media_switch = self.expanded_panel == ExpandedPanel::Media
                && self.media.session_count > 1
                && self.widgets.iter().any(|w| {
                    matches!(w.action, WidgetAction::MediaSwitch)
                        && w.rect.contains(self.mouse_x, self.mouse_y)
                });
            let over_media_tab_switch = self.expanded_panel == ExpandedPanel::Media
                && self.media.playing_tab_count > 1
                && self.widgets.iter().any(|w| {
                    matches!(w.action, WidgetAction::MediaTabSwitch)
                        && w.rect.contains(self.mouse_x, self.mouse_y)
                });
            let over_focus_time = self.expanded_panel == ExpandedPanel::Focus
                && self.widgets.iter().any(|w| {
                    matches!(
                        w.action,
                        WidgetAction::FocusField(FieldId::FocusDuration)
                            | WidgetAction::FocusAdjustSecs(_)
                    ) && w.rect.contains(self.mouse_x, self.mouse_y)
                });
            let over_lyrics_stage = self.expanded_panel == ExpandedPanel::Media
                && self.has_expanded_lyrics()
                && self
                    .lyrics_stage_rect
                    .is_some_and(|r| r.contains(self.mouse_x, self.mouse_y));
            if over_volume {
                let step = if delta > 0 { 4 } else { -4 };
                effects.push(UiEffect::AdjustVolume(step));
            } else if over_lyrics_stage && delta != 0 {
                let step = if delta > 0 { 0.5 } else { -0.5 };
                let cur = self.current_song_offset();
                if self.set_active_song_offset(cur + step) {
                    effects.push(UiEffect::SaveConfig);
                }
            } else if over_media_switch && delta != 0 {
                let step = if delta < 0 { 1 } else { -1 };
                effects.push(UiEffect::MediaCmd(MediaCommand::SwitchSession(step)));
            } else if over_media_tab_switch && delta != 0 {
                let step = if delta < 0 { 1 } else { -1 };
                effects.push(UiEffect::MediaCmd(MediaCommand::SwitchBrowserTab(step)));
            } else if over_focus_time && delta != 0 {
                let step = if delta > 0 { 60 } else { -60 };
                self.step_focus_duration(step, &mut effects);
                if self.focused_field == Some(FieldId::FocusDuration) {
                    self.edit_buffer = format_focus_clock(self.focus_total_secs);
                    self.edit_replace_on_type = true;
                }
                self.dirty = true;
            } else if delta != 0 {
                let over_notif_list = self.expanded_panel == ExpandedPanel::Notifications
                    && self.notif_max_scroll > 0.5
                    && self.notif_panel_rect.contains(self.mouse_x, self.mouse_y);
                let can_scroll_notifs = over_notif_list
                    && ((delta < 0 && self.notif_scroll_y < self.notif_max_scroll - 0.5)
                        || (delta > 0 && self.notif_scroll_y > 0.5));
                if can_scroll_notifs {
                    self.notif_scroll_y = (self.notif_scroll_y - (delta as f32) * 0.35)
                        .clamp(0.0, self.notif_max_scroll);
                } else {
                    if self.focused_field.is_some() {
                        self.commit_focused_field(&mut effects);
                        effects.push(UiEffect::SetFocusable(false));
                    }
                    // Scroll wheel cycles enabled expanded Island pages in user-configured order!
                    let enabled = self.enabled_expanded_panels();
                    if enabled.len() > 1 {
                        let cur_idx = enabled
                            .iter()
                            .position(|&p| p == self.expanded_panel)
                            .unwrap_or(0);
                        let next_idx = if delta < 0 {
                            (cur_idx + 1) % enabled.len()
                        } else {
                            (cur_idx + enabled.len() - 1) % enabled.len()
                        };
                        self.expanded_panel = enabled[next_idx];
                    } else if let Some(&only) = enabled.first() {
                        self.expanded_panel = only;
                    }
                    if self.expanded_panel == ExpandedPanel::Notifications {
                        self.mark_notifications_read();
                        self.notif_scroll_y = 0.0;
                    } else if self.expanded_panel == ExpandedPanel::Vpn && !self.vpn_initialized {
                        self.vpn_initialized = true;
                        effects.push(UiEffect::VpnRefresh);
                    }
                }
                self.dirty = true;
            }
        } else {
            let step = if delta > 0 { 4 } else { -4 };
            effects.push(UiEffect::AdjustVolume(step));
        }
        effects
    }

    pub fn on_char(&mut self, ch: char) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        let Some(field) = self.focused_field else {
            return effects;
        };
        if ch == '\r' || ch == '\n' {
            self.commit_focused_field(&mut effects);
            effects.push(UiEffect::SetFocusable(false));
            self.dirty = true;
            return effects;
        }
        if ch == '\x1b' {
            self.focused_field = None;
            self.edit_replace_on_type = false;
            effects.push(UiEffect::SetFocusable(false));
            self.dirty = true;
            return effects;
        }
        if ch == '\x08' {
            self.edit_replace_on_type = false;
            self.edit_buffer.pop();
            self.dirty = true;
            return effects;
        }
        if ch == '\x16' {
            effects.push(UiEffect::PasteFocusedField);
            return effects;
        }
        if ch.is_control() {
            return effects;
        }
        let next_len = if self.edit_replace_on_type {
            0
        } else {
            self.edit_buffer.len()
        };
        let allowed = match field {
            FieldId::SpotifyClientId => ch.is_ascii_alphanumeric() && next_len < 64,
            FieldId::AnimSpeed | FieldId::LyricsTransSpeed => {
                (ch.is_ascii_digit() || ch == '.') && next_len < 6
            }
            FieldId::LyricsOffset | FieldId::LyricsBtOffset => {
                (ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '+') && next_len < 6
            }
            FieldId::FocusDuration => {
                (ch.is_ascii_digit()
                    || matches!(ch, ':' | '.' | 'h' | 'H' | 'm' | 'M' | 's' | 'S' | ' '))
                    && next_len < 12
            }
            _ => ch.is_ascii_digit() && next_len < 5,
        };
        if allowed {
            if self.edit_replace_on_type {
                self.edit_buffer.clear();
                self.edit_replace_on_type = false;
            }
            self.edit_buffer.push(ch);
            self.dirty = true;
        }
        effects
    }

    #[allow(dead_code)]
    pub fn paste_into_focused_field(&mut self, text: &str) {
        let Some(field) = self.focused_field else {
            return;
        };
        if self.edit_replace_on_type {
            self.edit_buffer.clear();
            self.edit_replace_on_type = false;
        }
        for ch in text.trim().chars() {
            let ok = match field {
                FieldId::SpotifyClientId => {
                    ch.is_ascii_alphanumeric() && self.edit_buffer.len() < 64
                }
                FieldId::AnimSpeed | FieldId::LyricsTransSpeed => {
                    (ch.is_ascii_digit() || ch == '.') && self.edit_buffer.len() < 6
                }
                FieldId::LyricsOffset | FieldId::LyricsBtOffset => {
                    (ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '+')
                        && self.edit_buffer.len() < 6
                }
                FieldId::FocusDuration => {
                    (ch.is_ascii_digit()
                        || matches!(ch, ':' | '.' | 'h' | 'H' | 'm' | 'M' | 's' | 'S' | ' '))
                        && self.edit_buffer.len() < 12
                }
                _ => ch.is_ascii_digit() && self.edit_buffer.len() < 5,
            };
            if ok {
                self.edit_buffer.push(ch);
            }
        }
        self.dirty = true;
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_slider_pos(
        &mut self,
        id: SliderId,
        rect: RectF,
        min: f32,
        max: f32,
        mouse_x: f32,
        effects: &mut Vec<UiEffect>,
        is_release: bool,
    ) {
        let ratio = ((mouse_x - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
        let val = min + ratio * (max - min);
        match id {
            SliderId::Seek => {
                let eff_dur = if self.media.duration_secs > 0.0 {
                    self.media.duration_secs
                } else if self.has_expanded_lyrics() {
                    self.lyrics.duration_secs.unwrap_or(0.0)
                } else {
                    0.0
                };
                if eff_dur > 0.0 {
                    let target = (ratio as f64 * eff_dur).round();
                    self.display_pos_secs = target;
                    self.smtc_anchor = None;
                    self.last_pos_tick = Instant::now();
                    if is_release {
                        self.seek_hold_until =
                            Some(Instant::now() + std::time::Duration::from_millis(1200));
                        effects.push(UiEffect::MediaCmd(MediaCommand::Seek(target)));
                    }
                }
            }
            SliderId::Volume => {
                let lvl = val.round().clamp(0.0, 100.0) as u32;
                let next_muted = lvl == 0;
                if self.volume.level != lvl || self.volume.muted != next_muted {
                    self.volume = VolumeState {
                        level: lvl,
                        muted: next_muted,
                    };
                    effects.push(UiEffect::SetVolume(lvl));
                }
                if !self.expanded {
                    self.volume_hud_until =
                        Some(Instant::now() + std::time::Duration::from_millis(1600));
                }
            }
            SliderId::AppVolume(idx) => {
                let lvl = val.round().clamp(0.0, 100.0) as u32;
                let next_muted = lvl == 0;
                if let Some(sess) = self.app_audio_sessions.get_mut(idx) {
                    if sess.volume != lvl || sess.muted != next_muted {
                        sess.volume = lvl;
                        sess.muted = next_muted;
                        effects.push(UiEffect::SetAppAudioVolume(sess.id.clone(), lvl));
                    }
                }
            }
            SliderId::AnimSpeed => {
                self.config.animation_speed = ((val * 20.0).round() / 20.0).clamp(0.3, 2.0);
            }
            SliderId::LyricsTransSpeed => {
                self.config.lyrics_transition_speed = ((val * 20.0).round() / 20.0).clamp(0.3, 2.5);
            }
            SliderId::LyricsOffset => {
                self.config.lyrics_offset_secs = ((val * 10.0).round() / 10.0).clamp(-5.0, 5.0);
                self.sync_active_lyric(Instant::now(), 0.0);
            }
            SliderId::LyricsBtOffset => {
                self.config.lyrics_bt_offset_secs =
                    ((val * 10.0).round() / 10.0).clamp(-5.0, 5.0);
                self.sync_active_lyric(Instant::now(), 0.0);
            }
            SliderId::FontScale => {
                self.config.font_scale = (val.round() / 100.0).clamp(0.85, 1.35);
            }
            SliderId::FontWeight => {
                self.config.font_weight = (((val / 50.0).round() * 50.0).clamp(400.0, 700.0)) as u16;
            }
            SliderId::GlassOpacity => {
                self.config.glass_opacity = (val.round() / 100.0).clamp(0.20, 0.88);
            }
            SliderId::Specular => {
                self.config.specular_intensity = (val.round() / 100.0).clamp(0.0, 1.0);
            }
            SliderId::Shadow => {
                self.config.shadow_intensity = (val.round() / 100.0).clamp(0.0, 1.0);
            }
            SliderId::HoverDelay => {
                self.config.hover_open_delay_ms =
                    (((val / 10.0).round() * 10.0).clamp(0.0, 800.0)) as u32;
            }
            SliderId::AutoCollapse => {
                self.config.auto_collapse_ms =
                    (((val / 50.0).round() * 50.0).clamp(0.0, 6000.0)) as u32;
            }
            SliderId::NotifDuration => {
                let secs = val.round().clamp(2.0, 15.0) as u32;
                self.config.notif_duration_ms = secs * 1000;
            }
            SliderId::IslandScale => {
                self.config.scale = (val.round() / 100.0).clamp(0.85, 1.25);
            }
        }
    }

    fn read_field_text(&self, field: FieldId) -> String {
        match field {
            FieldId::TargetFps => {
                if self.config.target_fps == 0 {
                    self.hardware.detected_refresh_hz.to_string()
                } else {
                    self.config.target_fps.to_string()
                }
            }
            FieldId::AnimSpeed => format!("{:.2}", self.config.animation_speed),
            FieldId::LyricsTransSpeed => format!("{:.2}", self.config.lyrics_transition_speed),
            FieldId::LyricsOffset => format!("{:.1}", self.config.lyrics_offset_secs),
            FieldId::LyricsBtOffset => format!("{:.1}", self.config.lyrics_bt_offset_secs),
            FieldId::FontScale => format!("{}", (self.config.font_scale * 100.0).round() as u32),
            FieldId::FontWeight => self.config.font_weight.to_string(),
            FieldId::GlassOpacity => {
                format!("{}", (self.config.glass_opacity * 100.0).round() as u32)
            }
            FieldId::Specular => {
                format!("{}", (self.config.specular_intensity * 100.0).round() as u32)
            }
            FieldId::Shadow => {
                format!("{}", (self.config.shadow_intensity * 100.0).round() as u32)
            }
            FieldId::HoverDelay => self.config.hover_open_delay_ms.to_string(),
            FieldId::AutoCollapse => self.config.auto_collapse_ms.to_string(),
            FieldId::NotifDuration => ((self.config.notif_duration_ms + 500) / 1000)
                .clamp(2, 15)
                .to_string(),
            FieldId::IslandScale => format!("{}", (self.config.scale * 100.0).round() as u32),
            FieldId::SpotifyClientId => self.config.spotify_client_id.clone(),
            FieldId::FocusDuration => format_focus_clock(self.focus_total_secs),
        }
    }

    fn apply_focus_duration(&mut self, secs: u32, effects: &mut Vec<UiEffect>) {
        let clamped = secs.clamp(1, 86_400);
        self.focus_total_secs = clamped;
        self.focus_rem_secs = clamped;
        self.focus_running = false;
        self.focus_last_tick = Instant::now();
        self.config.focus_duration_secs = clamped;
        effects.push(UiEffect::SaveConfig);
    }

    fn step_focus_duration(&mut self, delta_secs: i32, effects: &mut Vec<UiEffect>) {
        let cur = self.focus_total_secs;
        let next = if delta_secs < 0 {
            let step = if cur <= 60 {
                10
            } else {
                delta_secs.unsigned_abs()
            };
            cur.saturating_sub(step).max(10)
        } else {
            let step = if cur < 60 { 10 } else { delta_secs as u32 };
            cur.saturating_add(step).min(86_400)
        };
        self.apply_focus_duration(next, effects);
    }

    fn commit_focused_field(&mut self, effects: &mut Vec<UiEffect>) {
        let Some(field) = self.focused_field.take() else {
            return;
        };
        self.edit_replace_on_type = false;
        let raw = self.edit_buffer.trim().to_string();
        let mut changed = true;

        match field {
            FieldId::TargetFps => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.target_fps = if v == 0 { 0 } else { v.clamp(30, 500) };
                } else {
                    changed = false;
                }
            }
            FieldId::AnimSpeed => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.animation_speed = v.clamp(0.3, 2.0);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsTransSpeed => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_transition_speed = v.clamp(0.3, 2.5);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsOffset => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_offset_secs =
                        ((v * 10.0).round() / 10.0).clamp(-60.0, 60.0);
                    self.sync_active_lyric(Instant::now(), 0.0);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsBtOffset => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_bt_offset_secs =
                        ((v * 10.0).round() / 10.0).clamp(-60.0, 60.0);
                    self.sync_active_lyric(Instant::now(), 0.0);
                } else {
                    changed = false;
                }
            }
            FieldId::FontScale => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.font_scale = (v / 100.0).clamp(0.85, 1.35);
                } else {
                    changed = false;
                }
            }
            FieldId::FontWeight => {
                if let Ok(v) = raw.parse::<u16>() {
                    self.config.font_weight = v.clamp(400, 700);
                } else {
                    changed = false;
                }
            }
            FieldId::GlassOpacity => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.glass_opacity = (v / 100.0).clamp(0.20, 0.88);
                } else {
                    changed = false;
                }
            }
            FieldId::Specular => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.specular_intensity = (v / 100.0).clamp(0.0, 1.0);
                } else {
                    changed = false;
                }
            }
            FieldId::Shadow => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.shadow_intensity = (v / 100.0).clamp(0.0, 1.0);
                } else {
                    changed = false;
                }
            }
            FieldId::HoverDelay => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.hover_open_delay_ms = v.clamp(0, 1000);
                } else {
                    changed = false;
                }
            }
            FieldId::AutoCollapse => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.auto_collapse_ms = v.clamp(0, 12000);
                } else {
                    changed = false;
                }
            }
            FieldId::NotifDuration => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.notif_duration_ms = v.clamp(2, 15) * 1000;
                } else {
                    changed = false;
                }
            }
            FieldId::IslandScale => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.scale = (v / 100.0).clamp(0.85, 1.25);
                } else {
                    changed = false;
                }
            }
            FieldId::SpotifyClientId => {
                self.config.spotify_client_id = raw;
            }
            FieldId::FocusDuration => {
                if let Some(secs) = parse_focus_duration_secs(&raw) {
                    self.focus_total_secs = secs;
                    self.focus_rem_secs = secs;
                    self.focus_running = false;
                    self.focus_last_tick = Instant::now();
                    self.config.focus_duration_secs = secs;
                } else {
                    changed = false;
                }
            }
        }
        if changed {
            effects.push(UiEffect::SaveConfig);
        }
    }

    /// Renders a complete GPU Direct2D frame!
    pub fn render(&mut self, r: &mut NativeRenderer) {
        self.widgets.clear();
        self.lyrics_stage_rect = None;

        // Decode updated album art lazily on GPU only when thumbnail_id changes,
        // filtering out temporary transparent-corner browser icons (Chrome/Edge logo flash!)
        // and holding the previous artwork cleanly until real artwork arrives!
        if self.media.thumbnail_id != self.art_id {
            if let Some(bytes) = self.media.thumbnail_bytes.take() {
                self.art_id = self.media.thumbnail_id;
                if let Some(decoded) = r.decode_art(&bytes) {
                    let is_browser = matches!(
                        self.media.app_name.as_str(),
                        "Chrome"
                            | "Edge"
                            | "Cốc Cốc"
                            | "Brave"
                            | "Opera"
                            | "Vivaldi"
                            | "Firefox"
                            | "Zen"
                    );
                    if !(is_browser && decoded.is_placeholder_icon) {
                        self.art = Some(decoded);
                    }
                }
            } else if self.media.thumbnail_id == 0 {
                self.art_id = 0;
                self.art = None;
            }
        } else if self.media.thumbnail_bytes.is_some() {
            self.media.thumbnail_bytes = None;
        }

        // Measure dynamic idle pill width only when collapsed/idle inputs change (zero per-frame DirectWrite allocs!)
        if !self.show_studio() {
            let minute = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                / 60;
            let sig = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.media.has_session.hash(&mut h);
                self.config.show_media_in_idle.hash(&mut h);
                self.config.show_clock.hash(&mut h);
                self.config.clock_24h.hash(&mut h);
                self.config.show_sys_stats.hash(&mut h);
                self.config.show_fps_overlay.hash(&mut h);
                self.config.show_battery.hash(&mut h);
                self.stats.has_battery.hash(&mut h);
                self.stats.is_charging.hash(&mut h);
                self.config.show_privacy_dots.hash(&mut h);
                self.config.lock_position.hash(&mut h);
                self.taskbar_presence.hash(&mut h);
                self.stats.camera_active.hash(&mut h);
                self.stats.mic_active.hash(&mut h);
                self.stats.battery_percent.hash(&mut h);
                self.stats.cpu_percent.hash(&mut h);
                self.stats.ram_percent.hash(&mut h);
                self.live_fps.hash(&mut h);
                self.focus_running.hash(&mut h);
                (if self.focus_running { self.focus_rem_secs } else { 0 }).hash(&mut h);
                (self.config.scale * 100.0).round().to_bits().hash(&mut h);
                (self.config.font_scale * 100.0).round().to_bits().hash(&mut h);
                self.config.font_family.hash(&mut h);
                minute.hash(&mut h);
                h.finish()
            };
            if sig != self.idle_width_sig {
                self.idle_width_sig = sig;
                self.update_idle_width(r);
            }

            // Compute Lyric Pill width: dynamic per-sentence spring OR fixed per-song longest line!
            if self.is_lyric_pill_active() {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.config.lyrics_show_icon.hash(&mut h);
                self.config.lyrics_idle_lines.hash(&mut h);
                self.config.lyrics_dynamic_width.hash(&mut h);
                self.config.lyrics_align.hash(&mut h);
                (self.lyrics.status as u8).hash(&mut h);
                self.lyrics.lines.len().hash(&mut h);
                self.lyrics.track_key.hash(&mut h);
                self.media.title.hash(&mut h);
                self.media.artist.hash(&mut h);
                // Always re-evaluate width & wrap state when active sentence changes!
                self.lyric_line_idx.hash(&mut h);
                self.lyric_is_real.hash(&mut h);
                self.lyric_cur_text.hash(&mut h);
                (self.config.scale * 100.0).round().to_bits().hash(&mut h);
                (self.config.font_scale * 100.0)
                    .round()
                    .to_bits()
                    .hash(&mut h);
                self.config.font_family.hash(&mut h);
                self.config.dock_position.hash(&mut h);
                let lyr_sig = h.finish();
                if lyr_sig != self.lyric_pill_w_sig {
                    self.lyric_pill_w_sig = lyr_sig;
                    self.update_lyric_pill_width(r);
                }
            }
        }

        let accent = Rgba::from_hex(&self.config.accent_color, 1.0);
        let crisp = self.config.font_sharpness == "crisp";
        let family = self.config.font_family.clone();
        let fscale = self.config.font_scale.clamp(0.85, 1.35);
        let base_w = self.config.font_weight.clamp(400, 700);

        r.begin_frame(&self.config.font_sharpness);

        let cx = self.capsule_rect.x;
        let cy = self.capsule_rect.y;
        let cw = self.capsule_rect.w;
        let ch = self.capsule_rect.h;
        let cr = self.cur_r;

        let (ambient_art, ambient_opacity) =
            if self.config.ambient_glow && self.media.has_session && !self.show_studio() {
                let op = if self.show_now_playing() { 0.58 } else { 0.34 };
                (self.art.as_ref(), op)
            } else {
                (None, 0.0)
            };

        let notch = self.is_notch_mode();
        let tucked_lip = self.config.auto_hide_edge && !self.expand_up && ch < 16.0;
        let pass_mul = if self.ctrl_passthrough {
            0.42
        } else if tucked_lip {
            0.55
        } else {
            1.0
        };
        let (cap_y, cap_h) = if notch && !tucked_lip {
            (cy - cr, ch + cr)
        } else {
            (cy, ch)
        };

        // Sync real-time DWM GPU Gaussian-blurred backdrop strictly to our morphing capsule!
        r.sync_backdrop(
            cx,
            cap_y,
            cw,
            cap_h,
            cr,
            &self.config.glass_preset,
            if tucked_lip { 0.0 } else { pass_mul },
        );

        if notch && !tucked_lip {
            r.push_rect_clip(0.0, 0.0, CANVAS_W, CANVAS_H);
        }
        if tucked_lip {
            // Ultra-minimal translucent top-edge lip (unobtrusive over browser tabs, reveals on hover)
            r.fill_rounded_rect(
                cx,
                cy,
                cw,
                ch,
                cr,
                Rgba::new(0.88, 0.92, 0.98, 0.34),
            );
            r.draw_rounded_rect(
                cx,
                cy,
                cw,
                ch,
                cr,
                0.75,
                Rgba::new(1.0, 1.0, 1.0, 0.42),
            );
        } else {
            r.draw_liquid_capsule(
                cx,
                cap_y,
                cw,
                cap_h,
                cr,
                &self.config.glass_preset,
                self.config.glass_opacity * pass_mul,
                self.config.specular_intensity * pass_mul,
                self.config.shadow_intensity * pass_mul,
                self.show_studio(),
                ambient_art,
                ambient_opacity * pass_mul,
            );
        }
        if notch && !tucked_lip {
            r.pop_rect_clip();
        }

        // Clip interior cleanly inside capsule bounds
        r.push_rect_clip(cx + 2.0, cy + 2.0, (cw - 4.0).max(1.0), (ch - 4.0).max(1.0));

        let scale_now = self.config.scale.clamp(0.85, 1.25);
        if tucked_lip || ch < 20.0 {
            // Slim edge lip: skip interior text/icons cleanly
        } else if self.show_studio() && ch > 230.0 {
            self.render_studio(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        } else if self.show_now_playing() && ch > (90.0 * scale_now) {
            self.render_now_playing(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        } else if self.show_vol_hud() && cw > 210.0 {
            self.render_volume_hud(r, cx, cy, cw, ch, accent, &family, fscale, crisp);
        } else if self.show_system_hud() && cw > 180.0 {
            self.render_system_hud(r, cx, cy, cw, ch, accent, &family, fscale, crisp);
        } else if self.show_notif_banner() && ch > 54.0 {
            self.render_notif_banner(r, cx, cy, cw, ch, &family, fscale, base_w, crisp);
        } else {
            self.render_idle_pill(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        }

        r.pop_rect_clip();
        r.end_frame_dirty(!self.config.uncap_fps, cx, cy, cw, ch);
        self.dirty = false;
    }

    /// Resolves `(prev2, prev, cur, next)` non-empty lyric texts around active playback time (0 allocs!).
    fn resolve_lyric_window(&self) -> (&str, &str, &str, &str) {
        let lines = &self.lyrics.lines;
        let find_prev_ne = |from: usize, skip: usize| -> &str {
            let mut rem = skip;
            for i in (0..from).rev() {
                let txt = lines[i].text.trim();
                if !txt.is_empty() {
                    if rem == 0 {
                        return txt;
                    }
                    rem -= 1;
                }
            }
            ""
        };
        let find_next_ne = |from_inclusive: usize, skip: usize| -> &str {
            let mut rem = skip;
            for l in lines.iter().skip(from_inclusive) {
                let txt = l.text.trim();
                if !txt.is_empty() {
                    if rem == 0 {
                        return txt;
                    }
                    rem -= 1;
                }
            }
            ""
        };

        if let Some(idx) = self.lyric_line_idx {
            let cur = lines.get(idx).map(|l| l.text.trim()).unwrap_or("");
            (
                find_prev_ne(idx, 1),
                find_prev_ne(idx, 0),
                cur,
                find_next_ne(idx + 1, 0),
            )
        } else {
            let total_delay =
                crate::lyrics::BASE_LYRIC_DELAY_SECS + self.effective_lyrics_offset();
            let next_start = lines
                .partition_point(|l| l.time_secs <= (self.display_pos_secs - total_delay).max(0.0));
            let intro_label = if !self.lyric_cur_text.is_empty() {
                self.lyric_cur_text.as_str()
            } else {
                self.media.title.trim()
            };
            (
                find_prev_ne(next_start, 1),
                find_prev_ne(next_start, 0),
                intro_label,
                find_next_ne(next_start, 0),
            )
        }
    }

    /// Resolves `(prev_idx, next_idx)` non-empty lyric indices around active playback time
    /// so clicking the previous or next line in the expanded lyrics stage snaps sync in 1 click!
    fn resolve_lyric_neighbor_indices(&self) -> (Option<usize>, Option<usize>) {
        let lines = &self.lyrics.lines;
        let find_prev = |from: usize| -> Option<usize> {
            (0..from).rev().find(|&i| !lines[i].text.trim().is_empty())
        };
        let find_next = |from_inclusive: usize| -> Option<usize> {
            for (i, l) in lines.iter().enumerate().skip(from_inclusive) {
                if !l.text.trim().is_empty() {
                    return Some(i);
                }
            }
            None
        };
        if let Some(idx) = self.lyric_line_idx {
            (find_prev(idx), find_next(idx + 1))
        } else {
            let total_delay =
                crate::lyrics::BASE_LYRIC_DELAY_SECS + self.effective_lyrics_offset();
            let next_start = lines
                .partition_point(|l| l.time_secs <= (self.display_pos_secs - total_delay).max(0.0));
            (find_prev(next_start), find_next(next_start))
        }
    }

    fn update_lyric_pill_width(&mut self, r: &mut NativeRenderer) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let family = self.config.font_family.clone();
        let eff_fscale = self.config.font_scale.clamp(0.85, 1.35) * s;
        let active_sz = 12.8 * eff_fscale;
        let sub_sz = 11.0 * eff_fscale;

        let extra = if self.config.lyrics_show_icon {
            66.0 * s
        } else {
            40.0 * s
        };
        let min_w = if self.config.lyrics_show_icon {
            170.0 * s
        } else {
            145.0 * s
        };
        let max_w = (if self.config.lyrics_show_icon {
            480.0 * s
        } else {
            460.0 * s
        })
        .min(CANVAS_W - 24.0);
        let max_text_w = (max_w - extra).max(150.0);
        let has_ready = self.has_expanded_lyrics();
        let cfg_lines = self.config.lyrics_idle_lines.clamp(1, 3);
        let vis_lines = if has_ready && self.lyric_is_real {
            cfg_lines
        } else {
            1
        };
        // Sleek horizontal column (`280 * eff_fscale` in 1-line mode, `258 * eff_fscale` in 2/3-line mode)
        // so medium 45-85 char lyrics ALWAYS stay on 2 balanced lines instead of splitting into 3!
        let base_col_w = (if cfg_lines == 1 {
            280.0 * eff_fscale
        } else {
            258.0 * eff_fscale
        })
        .min(max_text_w);

        // In Fixed Width mode, compute BOTH column width (preserving 2-line wraps & full font size!)
        // AND fixed box height ONCE per song so the card stays rock-solid!
        let col_w = if !self.config.lyrics_dynamic_width && has_ready {
            let song_sig = format!(
                "{}|{}|{}|{:.2}|{:.2}|{}",
                self.lyrics.track_key,
                family,
                cfg_lines,
                eff_fscale,
                base_col_w,
                self.is_taskbar_docked() as u8
            );
            if self.lyric_fixed_song_key != song_sig || self.lyric_fixed_col_w < 10.0 {
                let non_empty: Vec<&str> = self
                    .lyrics
                    .lines
                    .iter()
                    .map(|l| l.text.trim())
                    .filter(|t| !t.is_empty())
                    .collect();
                let active_wt = if cfg_lines == 1 { 600 } else { 700 };
                let active_sp = measure_space_width(r, &family, active_sz, active_wt);
                let mut widths: Vec<f32> = Vec::with_capacity(non_empty.len());
                let mut pass1_counts: Vec<u8> = Vec::with_capacity(non_empty.len());
                let mut min_preserve_wrap_w = 0.0f32;
                for &txt in &non_empty {
                    let blk = score_wrap_lyric_dp_with_space(
                        r, txt, base_col_w, max_text_w, &family, active_sz, active_wt, active_sp,
                    );
                    let lc = blk.lines.len().clamp(1, 4) as u8;
                    pass1_counts.push(lc);
                    let w = blk.widths.iter().copied().fold(0.0f32, f32::max);
                    if w > 1.0 {
                        widths.push(w);
                        // Preserve enough column width so sentences that fit on 2 balanced lines
                        // NEVER get squeezed into 3 short lines inside Fixed mode!
                        if blk.lines.len() >= 2 && w > min_preserve_wrap_w {
                            min_preserve_wrap_w = w;
                        }
                    }
                }
                let compact_w = if widths.is_empty() {
                    base_col_w
                } else {
                    widths.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let p90_idx = ((widths.len() - 1) * 9) / 10;
                    widths[p90_idx]
                        .max(min_preserve_wrap_w + 2.0)
                        .clamp(185.0 * eff_fscale, base_col_w)
                };

                // Precompute exact fixed height across every real 1/2/3-sentence window of the song
                let active_lh = (12.8 * eff_fscale * 1.26).max(15.5 * s);
                let sub_lh = (11.0 * eff_fscale * 1.26).max(14.0 * s);
                let sentence_gap = 7.5 * s;
                let fit_lim = compact_w.max(150.0 * s);
                let reuse_pass1 = (compact_w - base_col_w).abs() < 1.0;
                let act_counts: Vec<u8> = if reuse_pass1 {
                    pass1_counts
                } else {
                    let mut v = Vec::with_capacity(non_empty.len());
                    for &txt in &non_empty {
                        let ba = score_wrap_lyric_dp_with_space(
                            r, txt, compact_w, fit_lim, &family, active_sz, active_wt, active_sp,
                        );
                        v.push(ba.lines.len().clamp(1, 4) as u8);
                    }
                    v
                };
                let mut sub_counts: Vec<u8> = if cfg_lines >= 2 {
                    Vec::with_capacity(non_empty.len())
                } else {
                    Vec::new()
                };
                if cfg_lines >= 2 {
                    let sub_sp = measure_space_width(r, &family, sub_sz, 500);
                    for (i, &txt) in non_empty.iter().enumerate() {
                        if act_counts[i] == 1 {
                            sub_counts.push(1);
                        } else {
                            let bs = score_wrap_lyric_dp_with_space(
                                r, txt, compact_w, fit_lim, &family, sub_sz, 500, sub_sp,
                            );
                            sub_counts.push(bs.lines.len().clamp(1, 4) as u8);
                        }
                    }
                }
                let mut win_heights: Vec<f32> = Vec::with_capacity(non_empty.len());
                for i in 0..non_empty.len() {
                    let ah = (active_lh * act_counts[i] as f32).max(16.5 * s);
                    let wh = match cfg_lines {
                        3 => {
                            let ph = if i > 0 {
                                (sub_lh * sub_counts[i - 1] as f32).max(14.0 * s)
                            } else {
                                14.0 * s
                            };
                            let nh = if i + 1 < non_empty.len() {
                                (sub_lh * sub_counts[i + 1] as f32).max(14.0 * s)
                            } else {
                                14.0 * s
                            };
                            ph + sentence_gap + ah + sentence_gap + nh + 24.0 * s
                        }
                        2 => {
                            let nh = if i + 1 < non_empty.len() {
                                (sub_lh * sub_counts[i + 1] as f32).max(14.0 * s)
                            } else {
                                14.0 * s
                            };
                            ah + sentence_gap + nh + 24.0 * s
                        }
                        _ => {
                            let min_h = self.compact_pill_h(s);
                            let pad_v = if act_counts[i] >= 2 {
                                22.0 * s
                            } else if self.is_taskbar_docked() {
                                16.0 * s
                            } else {
                                18.0 * s
                            };
                            (ah + pad_v).max(min_h)
                        }
                    };
                    win_heights.push(wh);
                }
                let min_fixed_h = if cfg_lines == 1 {
                    self.compact_pill_h(s)
                } else {
                    40.0 * s
                };
                let fixed_h = if win_heights.is_empty() {
                    min_fixed_h
                } else {
                    win_heights
                        .sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    // For 1-line mode use P95 + generous 86 DIP cap so 3-4 line rap bars NEVER crowd the border!
                    // For 2/3-line mode keep P80 so normal windows stay snug without tall voids.
                    let idx = if cfg_lines == 1 {
                        ((win_heights.len() - 1) * 19) / 20
                    } else {
                        ((win_heights.len() - 1) * 4) / 5
                    };
                    let max_cap = match cfg_lines {
                        3 => 132.0 * eff_fscale,
                        2 => 96.0 * eff_fscale,
                        _ => 86.0 * eff_fscale,
                    };
                    win_heights[idx].clamp(min_fixed_h, max_cap)
                };
                self.lyric_fixed_col_w = compact_w;
                self.lyric_fixed_h = fixed_h.min(CANVAS_H - 20.0).ceil();
                self.lyric_fixed_song_key = song_sig;
            }
            self.lyric_fixed_col_w
        } else {
            base_col_w
        };

        let mut max_line_w = 0.0f32;
        let mut prev_sub: u8 = 1;
        let mut active_sub: u8 = 1;
        let mut next_sub: u8 = 1;
        let active_wt = if vis_lines == 1 { 600 } else { 700 };

        if has_ready && self.lyric_is_real {
            let (prev2_txt, prev_txt, cur_txt, next_txt) = self.resolve_lyric_window();
            let prev2_s = prev2_txt.to_string();
            let prev_s = prev_txt.to_string();
            let cur_s = cur_txt.to_string();
            let next_s = next_txt.to_string();
            let prev_anim_s = self.lyric_prev_text.clone();

            let fit_lim = if self.config.lyrics_dynamic_width {
                max_text_w
            } else {
                col_w.max(140.0 * s)
            };

            let blk_cur =
                score_wrap_lyric_dp(r, &cur_s, col_w, fit_lim, &family, active_sz, active_wt);
            let cur_w = blk_cur.widths.iter().copied().fold(0.0f32, f32::max);
            active_sub = blk_cur.lines.len().clamp(1, 4) as u8;

            let blk_next = if vis_lines >= 2 && !next_s.is_empty() {
                let raw =
                    score_wrap_lyric_dp(r, &next_s, col_w, fit_lim, &family, active_sz, active_wt);
                restyle_wrapped_block(r, raw, fit_lim, &family, sub_sz, 500)
            } else {
                WrappedBlock::default()
            };
            let next_w = blk_next.widths.iter().copied().fold(0.0f32, f32::max);
            next_sub = blk_next.lines.len().clamp(1, 4) as u8;

            let blk_prev = if vis_lines >= 2 && !prev_s.is_empty() {
                let raw =
                    score_wrap_lyric_dp(r, &prev_s, col_w, fit_lim, &family, active_sz, active_wt);
                let (psz, pwt) = if vis_lines == 2 {
                    (12.4 * eff_fscale, 700)
                } else {
                    (sub_sz, 500)
                };
                restyle_wrapped_block(r, raw, fit_lim, &family, psz, pwt)
            } else {
                WrappedBlock::default()
            };
            let prev_w = if vis_lines >= 3 {
                blk_prev.widths.iter().copied().fold(0.0f32, f32::max)
            } else {
                0.0
            };
            prev_sub = blk_prev.lines.len().clamp(1, 4) as u8;

            let blk_prev2 = if vis_lines >= 3 && !prev2_s.is_empty() {
                let raw = score_wrap_lyric_dp(
                    r, &prev2_s, col_w, fit_lim, &family, active_sz, active_wt,
                );
                restyle_wrapped_block(r, raw, fit_lim, &family, sub_sz, 500)
            } else {
                WrappedBlock::default()
            };

            let blk_prev_anim = if vis_lines == 1 && !prev_anim_s.is_empty() {
                score_wrap_lyric_dp(r, &prev_anim_s, col_w, fit_lim, &family, active_sz, 600)
            } else {
                WrappedBlock::default()
            };

            self.lyric_cache_prev2 = blk_prev2;
            self.lyric_cache_prev = blk_prev;
            self.lyric_cache_cur = blk_cur;
            self.lyric_cache_next = blk_next;
            self.lyric_cache_prev_anim = blk_prev_anim;

            // Chromium Step C: shrink-wrap container tightly to `max(line_widths)` (zero empty right/left space!)
            if self.config.lyrics_dynamic_width {
                max_line_w = (cur_w.max(next_w).max(prev_w) + 2.0 * s).min(max_text_w);
            } else {
                max_line_w = (col_w.max(cur_w).max(next_w).max(prev_w) + 2.0 * s).min(max_text_w);
            }
        } else {
            self.lyric_cache_prev2 = WrappedBlock::default();
            self.lyric_cache_prev = WrappedBlock::default();
            self.lyric_cache_cur = WrappedBlock::default();
            self.lyric_cache_next = WrappedBlock::default();
            self.lyric_cache_prev_anim = WrappedBlock::default();
        }
        if max_line_w < 10.0 {
            // Fallback song title: NEVER 2-line wrap, NEVER truncate — expands cleanly or ping-pong scrolls!
            let fb = self.lyric_fallback_text();
            let w = r.measure_text_width(&fb, &family, active_sz, 600).ceil();
            max_line_w = (w + 10.0 * s).min(max_text_w);
            prev_sub = 1;
            active_sub = 1;
            next_sub = 1;
        }

        self.lyric_prev_sublines = prev_sub;
        self.lyric_active_sublines = active_sub;
        self.lyric_next_sublines = next_sub;
        self.lyric_pill_measured_w = (max_line_w + extra).clamp(min_w, max_w).ceil();
        self.lyric_cur_w = 0.0;
        self.lyric_scroll_px = 0.0;
    }

    fn update_idle_width(&mut self, r: &mut NativeRenderer) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let family = self.config.font_family.clone();
        let fscale = self.config.font_scale.clamp(0.85, 1.35) * s;

        let has_media = self.config.show_media_in_idle && self.media.has_session;
        let show_clock = self.eff_show_clock();
        let has_bat = self.eff_show_battery();
        let show_sys = self.eff_show_sys_stats();
        let show_cam = self.eff_show_camera_dot();
        let show_mic = self.eff_show_mic_dot();
        let has_priv = show_cam || show_mic;
        let has_focus = self.focus_running;
        let has_right = has_focus
            || show_clock
            || has_bat
            || show_sys
            || self.config.show_fps_overlay
            || has_priv;

        // Compact minimal media group: album art + equalizer bars (song title hidden!)
        let thumb_sz = 22.0 * s;
        let eq_w = 16.5 * s;
        let media_gap = 8.0 * s;
        let left_w = if has_media {
            thumb_sz + media_gap + eq_w
        } else {
            0.0
        };

        let focus_str = if has_focus {
            Some(format_focus_clock(self.focus_rem_secs))
        } else {
            None
        };
        let focus_w = focus_str
            .as_ref()
            .map(|t| {
                let w = r
                    .measure_text_width(t, &family, 12.2 * fscale, 700)
                    .max(r.measure_text_width("88:88", &family, 12.2 * fscale, 700));
                (w + 12.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let clk_str = if show_clock {
            Some(format_clock_now(self.config.clock_24h))
        } else {
            None
        };
        let clk_w = clk_str
            .as_ref()
            .map(|t| {
                let tmpl = if self.config.clock_24h {
                    "88:88"
                } else {
                    "12:88 PM"
                };
                let w = r
                    .measure_text_width(t, &family, 13.0 * fscale, 600)
                    .max(r.measure_text_width(tmpl, &family, 13.0 * fscale, 600));
                (w + 2.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let bat_str = if has_bat {
            Some(format!("{}%", self.stats.battery_percent))
        } else {
            None
        };
        let bat_txt_w = bat_str
            .as_ref()
            .map(|t| {
                r.measure_text_width(t, &family, 12.0 * fscale, 600)
                    .max(r.measure_text_width("100%", &family, 12.0 * fscale, 600))
                    .ceil()
            })
            .unwrap_or(0.0);
        let bat_icon_adv = (25.0 * s).round();
        let bat_w = if has_bat { bat_icon_adv + bat_txt_w } else { 0.0 };

        let sys_str = if show_sys {
            Some(format!("{}% \u{00B7} {}%", self.stats.cpu_percent, self.stats.ram_percent))
        } else {
            None
        };
        let sys_w = sys_str
            .as_ref()
            .map(|t| {
                let w = r
                    .measure_text_width(t, &family, 11.5 * fscale, 600)
                    .max(r.measure_text_width("99% \u{00B7} 99%", &family, 11.5 * fscale, 600));
                (w + 2.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let fps_str = if self.config.show_fps_overlay {
            Some(format!("{}Hz", self.live_fps))
        } else {
            None
        };
        let fps_w = fps_str
            .as_ref()
            .map(|t| {
                let w = r
                    .measure_text_width(t, &family, 11.5 * fscale, 700)
                    .max(r.measure_text_width("240Hz", &family, 11.5 * fscale, 700));
                (w + 2.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let priv_w = if has_priv {
            let dots = (show_cam as usize) + (show_mic as usize);
            (dots as f32 * 8.0 * s + (dots.saturating_sub(1) as f32) * 4.0 * s).ceil()
        } else {
            0.0
        };

        let gap_sm = (8.0 * s).round();
        let gap_md = (9.0 * s).round();
        let mut right_w = 0.0f32;
        let mut r_items = 0;
        if focus_w > 0.0 {
            right_w += focus_w;
            r_items += 1;
        }
        if clk_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += clk_w;
            r_items += 1;
        }
        if bat_w > 0.0 {
            if r_items > 0 {
                right_w += gap_md;
            }
            right_w += bat_w;
            r_items += 1;
        }
        if sys_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += sys_w;
            r_items += 1;
        }
        if fps_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += fps_w;
            r_items += 1;
        }
        if priv_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += priv_w;
        }

        self.idle_metrics = IdleTextMetrics {
            focus_str,
            focus_w,
            clk_str,
            clk_w,
            bat_str,
            bat_txt_w,
            bat_w,
            sys_str,
            sys_w,
            fps_str,
            fps_w,
            priv_w,
            right_total: right_w,
        };

        let left_pad = if has_media { 9.0 * s } else { 14.0 * s };
        let right_pad = if has_priv { 11.0 * s } else { 14.0 * s };
        let group_gap = 12.0 * s;

        let total = if has_media && has_right {
            (left_pad + left_w + group_gap + right_w + right_pad).ceil()
        } else if has_media {
            (left_w + 18.0 * s).ceil()
        } else if has_right {
            (right_w + 28.0 * s).ceil()
        } else {
            self.compact_pill_h(s).round()
        };

        self.idle_measured_w = total.clamp(self.compact_pill_h(s).round(), 410.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn render_idle_pill(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        _base_w: u16,
        crisp: bool,
    ) {
        if self.config.auto_hide_edge && !self.expand_up {
            return;
        }
        let s = self.config.scale.clamp(0.85, 1.25);
        let eff_fscale = fscale * s;
        let mid_y = cy + ch * 0.5;
        let mid_x = cx + cw * 0.5;

        let has_media = self.config.show_media_in_idle && self.media.has_session;
        let show_clock = self.eff_show_clock();
        let has_bat = self.eff_show_battery();
        let show_sys = self.eff_show_sys_stats();
        let show_cam = self.eff_show_camera_dot();
        let show_mic = self.eff_show_mic_dot();
        let has_priv = show_cam || show_mic;
        let has_right = self.focus_running
            || show_clock
            || has_bat
            || show_sys
            || self.config.show_fps_overlay
            || has_priv;

        let thumb_sz = 22.0 * s;
        let thumb_r = 10.0 * s;
        let media_gap = 8.0 * s;
        let eq_w = 16.5 * s;
        let left_w = thumb_sz + media_gap + eq_w;
        let left_pad = 9.0 * s;
        let group_gap = 12.0 * s;

        // Dedicated Fixed-Width Compact Live Synced Lyrics Pill:
        // Auto-split sentences centered cleanly inside the pill; optional album art icon on left
        // (hides EQ bars & all right-side status widgets as requested!).
        if self.is_lyric_pill_active() {
            let (tx, tw) = if self.config.lyrics_show_icon {
                let art_x = cx + left_pad;
                let ty = mid_y - thumb_sz * 0.5;
                if let Some(ref art) = self.art {
                    r.draw_art_cover(art, art_x, ty, thumb_sz, thumb_sz, thumb_r);
                } else {
                    r.fill_rounded_rect(
                        art_x,
                        ty,
                        thumb_sz,
                        thumb_sz,
                        thumb_r,
                        Rgba::new(1.0, 1.0, 1.0, 0.14),
                    );
                    draw_music_icon(r, art_x + thumb_sz * 0.5, mid_y, 5.5 * s, accent);
                }
                let start = art_x + thumb_sz + 11.0 * s;
                (start, (cx + cw - 18.0 * s - start).max(24.0))
            } else {
                // Generous 20 DIP horizontal inset so 1-line & multi-line text never feels cramped near borders!
                let pad_x = 20.0 * s;
                (cx + pad_x, (cw - pad_x * 2.0).max(24.0))
            };
            let font_sz = 12.8 * eff_fscale;
            let lyr_align = self.lyric_text_align();
            let vis_lines = if self.has_expanded_lyrics() && self.lyric_is_real {
                self.config.lyrics_idle_lines.clamp(1, 3)
            } else {
                1
            };

            // Multi-line compact mode (2 or 3 rolling lines inside the collapsed pill — ZERO per-frame DirectWrite measuring!)
            if vis_lines >= 2 {
                let t = self.lyric_anim.clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t).powi(3);
                // Clip strictly inside the flat vertical region with comfortable descender headroom
                r.push_rect_clip(tx, cy + 6.0 * s, tw, (ch - 12.0 * s).max(1.0));

                let active_lh = (12.8 * eff_fscale * 1.26).max(15.5 * s);
                let sub_lh = (11.0 * eff_fscale * 1.26).max(14.0 * s);
                let sentence_gap = 7.5 * s;

                if vis_lines == 2 {
                    let active_h = (active_lh * self.lyric_active_sublines.clamp(1, 4) as f32)
                        .max(16.5 * s);
                    let next_h =
                        (sub_lh * self.lyric_next_sublines.clamp(1, 4) as f32).max(14.0 * s);
                    let avail_h = (ch - 12.0 * s).max(24.0);
                    let gap = if active_h + sentence_gap + next_h > avail_h {
                        (avail_h - active_h - next_h).clamp(2.5 * s, sentence_gap)
                    } else {
                        sentence_gap
                    };
                    let total_h = active_h + gap + next_h;
                    let top_y = cy + (ch - total_h) * 0.5;
                    let shift = (18.0 * s) * (1.0 - ease);
                    if t < 0.999 && !self.lyric_cache_prev.lines.is_empty() {
                        let a = 0.96 * (1.0 - ease);
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev,
                                tx,
                                top_y - active_lh - gap + shift,
                                tw,
                                active_lh,
                                family,
                                700,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        let a = 0.46 + (0.98 - 0.46) * ease;
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            top_y + shift,
                            tw,
                            active_h,
                            family,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                    if !self.lyric_cache_next.lines.is_empty() {
                        let a = 0.46 * ease;
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_next,
                                tx,
                                top_y + active_h + gap + shift,
                                tw,
                                next_h,
                                family,
                                500,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                } else {
                    let prev_h =
                        (sub_lh * self.lyric_prev_sublines.clamp(1, 4) as f32).max(14.0 * s);
                    let active_h = (active_lh * self.lyric_active_sublines.clamp(1, 4) as f32)
                        .max(16.5 * s);
                    let next_h =
                        (sub_lh * self.lyric_next_sublines.clamp(1, 4) as f32).max(14.0 * s);
                    let avail_h = (ch - 12.0 * s).max(36.0);
                    let content_h = prev_h + active_h + next_h;
                    let gap = if content_h + sentence_gap * 2.0 > avail_h {
                        ((avail_h - content_h) * 0.5).clamp(2.5 * s, sentence_gap)
                    } else {
                        sentence_gap
                    };
                    let total_h = content_h + gap * 2.0;
                    let top_y = cy + (ch - total_h) * 0.5;
                    let prev_y = top_y;
                    let active_y = prev_y + prev_h + gap;
                    let next_y = active_y + active_h + gap;
                    let shift = (18.0 * s) * (1.0 - ease);
                    if t < 0.999 && !self.lyric_cache_prev2.lines.is_empty() {
                        let a = 0.34 * (1.0 - ease).powi(3);
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev2,
                                tx,
                                prev_y - sub_lh - gap + shift,
                                tw,
                                sub_lh,
                                family,
                                500,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_prev.lines.is_empty() {
                        let a = 0.38 + (0.96 - 0.38) * (1.0 - ease);
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_prev,
                            tx,
                            prev_y + shift,
                            tw,
                            prev_h,
                            family,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        let a = 0.44 + (0.98 - 0.44) * ease;
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            active_y + shift,
                            tw,
                            active_h,
                            family,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                    if !self.lyric_cache_next.lines.is_empty() {
                        let a = 0.44 * ease;
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_next,
                                tx,
                                next_y + shift,
                                tw,
                                next_h,
                                family,
                                500,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                }
                r.pop_rect_clip();
                return;
            }

            // Fallback song title (intro / instrumental break in 1-line mode):
            // NEVER 2-line wrap, NEVER truncate with "..."! Full width or smooth ping-pong scroll!
            if !self.lyric_is_real {
                let fb_owned;
                let fb: &str = if self.lyric_cur_text.is_empty() {
                    fb_owned = self.lyric_fallback_text();
                    &fb_owned
                } else {
                    self.lyric_cur_text.as_str()
                };
                let fb_sig = hash_measure_sig(fb, family, font_sz, 600);
                let fb_w = if self.fb_lyr_w_sig == fb_sig {
                    self.fb_lyr_w
                } else {
                    let w = r.measure_text_width(fb, family, font_sz, 600).ceil();
                    self.fb_lyr_w_sig = fb_sig;
                    self.fb_lyr_w = w;
                    w
                };
                let ov = (fb_w - tw + 8.0).max(0.0);
                self.lyric_overflow_px = ov;
                r.push_rect_clip(tx, cy + 2.0, tw, (ch - 4.0).max(1.0));
                if ov > 0.5 {
                    let off = ping_pong_offset(self.title_marquee_secs, ov, 26.0 * s);
                    r.draw_text(
                        fb,
                        tx - off,
                        cy,
                        fb_w + 24.0,
                        ch,
                        family,
                        font_sz,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.78),
                        TextAlign::Left,
                        crisp,
                    );
                } else {
                    let box_w = tw.max(fb_w + 16.0);
                    let draw_x = match lyr_align {
                        TextAlign::Left => tx,
                        TextAlign::Right => tx + tw - box_w,
                        TextAlign::Center => tx - (box_w - tw) * 0.5,
                    };
                    r.draw_text(
                        fb,
                        draw_x,
                        cy,
                        box_w,
                        ch,
                        family,
                        font_sz,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.78),
                        lyr_align,
                        crisp,
                    );
                }
                r.pop_rect_clip();
                return;
            }

            // Compact 1-line mode (uses cached DP-wrapped lines — ZERO per-frame DirectWrite measuring!)
            self.lyric_overflow_px = 0.0;
            self.lyric_scroll_px = 0.0;
            let t = self.lyric_anim.clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(4);
            let trans = self.config.lyrics_transition.as_str();
            let base_alpha = if self.lyric_is_real { 0.96 } else { 0.72 };

            r.push_rect_clip(tx, cy + 3.0 * s, tw, (ch - 6.0 * s).max(1.0));
            match trans {
                "none" => {
                    if !self.lyric_cache_cur.lines.is_empty() {
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha),
                            lyr_align,
                            crisp,
                        );
                    }
                }
                "slide" => {
                    let slide_dist = 6.5 * s;
                    if t < 0.999 && !self.lyric_cache_prev_anim.lines.is_empty() {
                        let out_alpha = 0.92 * (1.0 - ease).powf(1.3);
                        if out_alpha > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev_anim,
                                tx,
                                cy - slide_dist * ease,
                                tw,
                                ch,
                                family,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, out_alpha),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy + slide_dist * (1.0 - ease),
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha * ease),
                            lyr_align,
                            crisp,
                        );
                    }
                }
                "wipe" => {
                    if t < 0.999 && !self.lyric_cache_prev_anim.lines.is_empty() {
                        let out_alpha = 0.70 * (1.0 - ease).powf(1.5);
                        if out_alpha > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev_anim,
                                tx,
                                cy,
                                tw,
                                ch,
                                family,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, out_alpha),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        let reveal_w = (tw * ease).max(1.0);
                        r.push_rect_clip(tx, cy + 2.0, reveal_w, (ch - 4.0).max(1.0));
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha * (0.25 + 0.75 * ease)),
                            lyr_align,
                            crisp,
                        );
                        r.pop_rect_clip();
                    }
                }
                "karaoke" => {
                    if !self.lyric_cache_cur.lines.is_empty() {
                        // Dim base layer for unsung portion
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, 0.36),
                            lyr_align,
                            crisp,
                        );
                        // Bright accent-tinted highlight swept SEQUENTIALLY line-by-line (line 1 -> line 2 -> ...)
                        let kp = self.karaoke_progress();
                        if kp > 0.002 {
                            let glow_col = Rgba::new(
                                (0.78 + accent.r * 0.22).min(1.0),
                                (0.78 + accent.g * 0.22).min(1.0),
                                (0.78 + accent.b * 0.22).min(1.0),
                                base_alpha,
                            );
                            draw_wrapped_block_karaoke(
                                r,
                                &self.lyric_cache_cur,
                                tx,
                                cy,
                                tw,
                                ch,
                                family,
                                600,
                                glow_col,
                                lyr_align,
                                crisp,
                                kp,
                            );
                        }
                    }
                }
                _ => {
                    // Default "fade": silky zero-jitter pure crossfade!
                    if t < 0.999 && !self.lyric_cache_prev_anim.lines.is_empty() {
                        let out_alpha = 0.92 * (1.0 - ease).powf(1.4);
                        if out_alpha > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev_anim,
                                tx,
                                cy,
                                tw,
                                ch,
                                family,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, out_alpha),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha * ease),
                            lyr_align,
                            crisp,
                        );
                    }
                }
            }
            r.pop_rect_clip();
            return;
        }

        let viz_style = self.config.visualizer_style.clone();
        let viz_bars = self.viz_smooth;
        let spec_beat = self.spectrum_beat;
        let draw_media_group = |r: &mut NativeRenderer,
                                start_x: f32,
                                art: Option<&DecodedArt>,
                                is_playing: bool,
                                eq_phase: f32| {
            let ty = mid_y - thumb_sz * 0.5;
            if let Some(art) = art {
                r.draw_art_cover(art, start_x, ty, thumb_sz, thumb_sz, thumb_r);
            } else {
                r.fill_rounded_rect(
                    start_x,
                    ty,
                    thumb_sz,
                    thumb_sz,
                    thumb_r,
                    Rgba::new(1.0, 1.0, 1.0, 0.14),
                );
                draw_music_icon(r, start_x + thumb_sz * 0.5, mid_y, 5.5 * s, accent);
            }
            draw_visualizer_scaled(
                r,
                start_x + thumb_sz + media_gap,
                mid_y,
                s,
                is_playing,
                eq_phase,
                &viz_style,
                &viz_bars,
                spec_beat,
                accent,
            );
        };

        // Reuse pre-measured strings & widths from `update_idle_width` (ZERO DirectWrite layout allocs/frame!)
        // Anchor all compact status items to one unified integer origin & fixed compact pill height band
        // so numbers NEVER jitter relative to each other or vertically during expand/collapse morphs!
        let pill_h = self.compact_pill_h(s).round();
        let idle_alpha = if ch > pill_h + 2.0 {
            (1.0 - ((ch - pill_h) / 36.0).clamp(0.0, 1.0)).powf(1.4)
        } else if ch < pill_h - 2.0 {
            ((ch - 20.0) / (pill_h - 22.0).max(1.0)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if idle_alpha <= 0.02 {
            return;
        }
        let text_y = (mid_y - pill_h * 0.5).round();
        let locked_mid_y = text_y + pill_h * 0.5;
        let gap_sm = (8.0 * s).round();
        let gap_md = (9.0 * s).round();
        let bat_icon_adv = (25.0 * s).round();
        let right_total = self.idle_metrics.right_total;
        let m = &self.idle_metrics;

        let draw_right_group = |r: &mut NativeRenderer, raw_rx: f32| {
            let mut rx = raw_rx.round();
            if let Some(ref f_txt) = m.focus_str {
                let bh = (18.0 * s).min(pill_h - 8.0).max(14.0).round();
                let by = (locked_mid_y - bh * 0.5).round();
                r.fill_rounded_rect(
                    rx,
                    by,
                    m.focus_w,
                    bh,
                    bh * 0.5,
                    Rgba::new(1.0, 1.0, 1.0, 0.14 * idle_alpha),
                );
                r.draw_rounded_rect(
                    rx,
                    by,
                    m.focus_w,
                    bh,
                    bh * 0.5,
                    1.0,
                    Rgba::new(1.0, 1.0, 1.0, 0.34 * idle_alpha),
                );
                r.draw_text(
                    f_txt,
                    rx,
                    by,
                    m.focus_w,
                    bh,
                    family,
                    11.5 * eff_fscale,
                    700,
                    accent.with_alpha(accent.a * idle_alpha),
                    TextAlign::Center,
                    crisp,
                );
                rx += m.focus_w + gap_sm;
            }
            if let Some(ref clk) = m.clk_str {
                r.draw_text(
                    clk,
                    rx,
                    text_y,
                    m.clk_w + 4.0,
                    pill_h,
                    family,
                    13.0 * eff_fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96 * idle_alpha),
                    TextAlign::Left,
                    crisp,
                );
                rx += m.clk_w + gap_md;
            }
            if let Some(ref bat) = m.bat_str {
                if idle_alpha > 0.25 {
                    draw_battery_icon(
                        r,
                        rx,
                        locked_mid_y + 0.5 * s,
                        s,
                        self.stats.battery_percent,
                        self.stats.is_charging,
                    );
                }
                let bat_col = if self.stats.is_charging {
                    Rgba::u8(52, 211, 153, 0.96 * idle_alpha)
                } else if self.stats.battery_percent <= 20 {
                    Rgba::u8(248, 113, 113, 0.96 * idle_alpha)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.90 * idle_alpha)
                };
                r.draw_text(
                    bat,
                    rx + bat_icon_adv,
                    text_y,
                    m.bat_txt_w + 4.0,
                    pill_h,
                    family,
                    12.0 * eff_fscale,
                    600,
                    bat_col,
                    TextAlign::Left,
                    crisp,
                );
                rx += m.bat_w + gap_sm;
            }
            if let Some(ref sys) = m.sys_str {
                r.draw_text(
                    sys,
                    rx,
                    text_y,
                    m.sys_w + 4.0,
                    pill_h,
                    family,
                    11.5 * eff_fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.85 * idle_alpha),
                    TextAlign::Left,
                    crisp,
                );
                rx += m.sys_w + gap_sm;
            }
            if let Some(ref fps) = m.fps_str {
                r.draw_text(
                    fps,
                    rx,
                    text_y,
                    m.fps_w + 4.0,
                    pill_h,
                    family,
                    11.5 * eff_fscale,
                    700,
                    accent.with_alpha(accent.a * idle_alpha),
                    TextAlign::Left,
                    crisp,
                );
                rx += m.fps_w + gap_sm;
            }
            if has_priv && m.priv_w > 0.0 {
                let mut dx = rx + (4.0 * s).round();
                if show_cam {
                    r.fill_circle(dx, locked_mid_y, 5.2 * s, Rgba::u8(34, 197, 94, 0.28 * idle_alpha));
                    r.fill_circle(dx, locked_mid_y, 3.1 * s, Rgba::u8(34, 197, 94, idle_alpha));
                    dx += (12.0 * s).round();
                }
                if show_mic {
                    r.fill_circle(dx, locked_mid_y, 5.2 * s, Rgba::u8(251, 146, 60, 0.28 * idle_alpha));
                    r.fill_circle(dx, locked_mid_y, 3.1 * s, Rgba::u8(251, 146, 60, idle_alpha));
                }
            }
        };

        if has_media && has_right {
            // Clean tight Dynamic Island layout: concentric album art on left, status on right, no divider!
            let content_w = left_w + group_gap + right_total;
            let start_x = if cw >= content_w + left_pad + 10.0 * s {
                cx + left_pad
            } else {
                (mid_x - content_w * 0.5).max(cx + 6.0 * s)
            };
            draw_media_group(
                r,
                start_x,
                self.art.as_ref(),
                self.media.is_playing,
                self.eq_phase,
            );
            draw_right_group(r, start_x + left_w + group_gap);
        } else if has_media {
            draw_media_group(
                r,
                mid_x - left_w * 0.5,
                self.art.as_ref(),
                self.media.is_playing,
                self.eq_phase,
            );
        } else if has_right {
            draw_right_group(r, mid_x - right_total * 0.5);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_volume_hud(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        crisp: bool,
    ) {
        let mid_y = cy + ch * 0.5;
        let btn = RectF {
            x: cx + 12.0,
            y: mid_y - 14.0,
            w: 28.0,
            h: 28.0,
        };
        let hovered = btn.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(btn.x + 14.0, mid_y, 14.0, hovered, false, false, accent);
        draw_volume_icon(
            r,
            btn.x + 14.0,
            mid_y,
            self.volume.muted || self.volume.level == 0,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
        );
        self.widgets.push(HitItem {
            rect: btn,
            action: WidgetAction::ToggleMute,
        });

        let track_x = cx + 52.0;
        let track_w = (cw - 110.0).max(40.0);
        let track_rect = RectF {
            x: track_x,
            y: mid_y - 10.0,
            w: track_w,
            h: 20.0,
        };
        let pct = if self.volume.muted {
            0.0
        } else {
            self.volume.level as f32 / 100.0
        };
        draw_slider(r, track_rect, pct, accent);
        self.widgets.push(HitItem {
            rect: track_rect,
            action: WidgetAction::DragSlider {
                id: SliderId::Volume,
                min: 0.0,
                max: 100.0,
            },
        });

        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let lbl = if self.volume.muted {
            tr.mute.to_string()
        } else {
            format!("{}%", self.volume.level)
        };
        r.draw_text(
            &lbl,
            cx + cw - 62.0,
            cy,
            50.0,
            ch,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Right,
            crisp,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn render_system_hud(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        crisp: bool,
    ) {
        let Some((ref kind, _)) = self.system_hud else {
            return;
        };
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let mid_y = cy + ch * 0.5;
        let icon_x = cx + 22.0;

        match kind {
            SystemHudKind::Brightness(pct) => {
                // Crisp sun icon + sleek brightness bar + %
                let sun_col = Rgba::u8(250, 204, 21, 0.98);
                r.fill_circle(icon_x, mid_y, 4.2, sun_col);
                for i in 0..8 {
                    let ang = i as f32 * std::f32::consts::FRAC_PI_4;
                    r.draw_line(
                        icon_x + ang.cos() * 6.0,
                        mid_y + ang.sin() * 6.0,
                        icon_x + ang.cos() * 8.2,
                        mid_y + ang.sin() * 8.2,
                        1.4,
                        sun_col,
                    );
                }
                let track = RectF {
                    x: cx + 44.0,
                    y: mid_y - 10.0,
                    w: (cw - 102.0).max(40.0),
                    h: 20.0,
                };
                draw_slider(r, track, (*pct as f32 / 100.0).clamp(0.0, 1.0), sun_col);
                r.draw_text(
                    &format!("{pct}%"),
                    cx + cw - 54.0,
                    cy,
                    42.0,
                    ch,
                    family,
                    12.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Right,
                    crisp,
                );
            }
            SystemHudKind::CapsLock(on) | SystemHudKind::NumLock(on) => {
                let is_caps = matches!(kind, SystemHudKind::CapsLock(_));
                let col = if *on {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.55)
                };
                r.fill_rounded_rect(
                    icon_x - 10.0,
                    mid_y - 9.0,
                    20.0,
                    18.0,
                    5.0,
                    col.with_alpha(if *on { 0.25 } else { 0.12 }),
                );
                r.draw_rounded_rect(
                    icon_x - 10.0,
                    mid_y - 9.0,
                    20.0,
                    18.0,
                    5.0,
                    1.2,
                    col.with_alpha(0.85),
                );
                r.draw_text(
                    if is_caps { "A" } else { "1" },
                    icon_x - 10.0,
                    mid_y - 9.0,
                    20.0,
                    18.0,
                    family,
                    10.5 * fscale,
                    700,
                    col,
                    TextAlign::Center,
                    crisp,
                );
                let title = if is_caps { "Caps Lock" } else { "Num Lock" };
                r.draw_text(
                    title,
                    cx + 42.0,
                    cy,
                    (cw - 106.0).max(60.0),
                    ch,
                    family,
                    12.5 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
                let state_txt = if *on { "ON" } else { "OFF" };
                let badge_w = 40.0;
                let badge_x = cx + cw - badge_w - 14.0;
                r.fill_rounded_rect(
                    badge_x,
                    mid_y - 10.0,
                    badge_w,
                    20.0,
                    10.0,
                    col.with_alpha(if *on { 0.28 } else { 0.12 }),
                );
                r.draw_text(
                    state_txt,
                    badge_x,
                    mid_y - 10.0,
                    badge_w,
                    20.0,
                    family,
                    10.5 * fscale,
                    700,
                    col,
                    TextAlign::Center,
                    crisp,
                );
            }
            SystemHudKind::DeviceConnected(name) | SystemHudKind::DeviceDisconnected(name) => {
                let connected = matches!(kind, SystemHudKind::DeviceConnected(_));
                let col = if connected {
                    Rgba::u8(52, 211, 153, 0.98)
                } else {
                    Rgba::u8(248, 113, 113, 0.95)
                };
                r.fill_circle(icon_x, mid_y, 7.5, col.with_alpha(0.22));
                r.fill_circle(icon_x, mid_y, 3.6, col);
                r.draw_text(
                    name,
                    cx + 38.0,
                    cy,
                    (cw - 54.0).max(80.0),
                    ch,
                    family,
                    12.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::FocusComplete => {
                let col = Rgba::u8(52, 211, 153, 0.98);
                r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
                draw_check_icon(r, icon_x, mid_y, col);
                r.draw_text(
                    tr.focus_done,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    12.2 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.98),
                    TextAlign::Left,
                    crisp,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_notif_banner(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let Some(notif) = self.active_notif.clone() else {
            return;
        };
        let lang = Lang::from_code(&self.config.language);
        let brand_col = Rgba::from_hex(notif.accent_hex, 1.0);

        // Whole banner body is clickable to focus the notification's app/browser tab
        let open_rect = RectF {
            x: cx + 4.0,
            y: cy + 4.0,
            w: (cw - 40.0).max(40.0),
            h: (ch - 8.0).max(20.0),
        };
        self.widgets.push(HitItem {
            rect: open_rect,
            action: WidgetAction::OpenNotif,
        });

        // Brand badge squircle on left
        let icon_sz = 42.0;
        let ix = cx + 14.0;
        let iy = cy + (ch - icon_sz) * 0.5;
        r.fill_rounded_rect(ix, iy, icon_sz, icon_sz, 13.0, brand_col.with_alpha(0.92));
        r.draw_rounded_rect(
            ix,
            iy,
            icon_sz,
            icon_sz,
            13.0,
            1.0,
            Rgba::new(1.0, 1.0, 1.0, 0.30),
        );
        let badge_txt_col = if notif.accent_hex == "#E2E8F0" {
            Rgba::u8(15, 23, 42, 0.96)
        } else {
            Rgba::new(1.0, 1.0, 1.0, 0.98)
        };
        r.draw_text(
            notif.badge_text,
            ix,
            iy,
            icon_sz,
            icon_sz,
            family,
            if notif.badge_text.len() > 1 {
                13.5 * fscale
            } else {
                17.0 * fscale
            },
            700,
            badge_txt_col,
            TextAlign::Center,
            crisp,
        );

        let tx = ix + icon_sz + 12.0;
        let tw = (cw - (tx - cx) - 38.0).max(80.0);

        let now_lbl = match lang {
            Lang::Vi => "vừa xong",
            Lang::Zh => "刚刚",
            Lang::En => "now",
        };
        let header_txt = format!("{}  \u{00B7}  {}", notif.app_name.to_uppercase(), now_lbl);
        r.draw_text(
            &header_txt,
            tx,
            cy + 9.0,
            tw,
            14.0,
            family,
            10.0 * fscale,
            700,
            brand_col.with_alpha(0.95),
            TextAlign::Left,
            crisp,
        );

        let (line1, line2) = if notif.unread_count > 0 {
            let msg = match lang {
                Lang::Vi => format!("{} thông báo mới", notif.unread_count),
                Lang::Zh => format!("{} 条新通知", notif.unread_count),
                Lang::En => {
                    if notif.unread_count == 1 {
                        "1 new notification".to_string()
                    } else {
                        format!("{} new notifications", notif.unread_count)
                    }
                }
            };
            (msg, notif.title.clone())
        } else if notif.body.is_empty() {
            (notif.title.clone(), notif.app_name.clone())
        } else {
            (notif.title.clone(), notif.body.clone())
        };

        r.draw_text(
            &line1,
            tx,
            cy + 25.0,
            tw,
            19.0,
            family,
            13.0 * fscale,
            700,
            Rgba::new(1.0, 1.0, 1.0, 0.98),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            &line2,
            tx,
            cy + 45.0,
            tw,
            17.0,
            family,
            11.5 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.74),
            TextAlign::Left,
            crisp,
        );

        // Dismiss button on right (Liquid Glass)
        let close_rect = RectF {
            x: cx + cw - 32.0,
            y: cy + (ch - 22.0) * 0.5,
            w: 22.0,
            h: 22.0,
        };
        let hov = close_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            close_rect.x + 11.0,
            close_rect.y + 11.0,
            11.0,
            hov,
            false,
            false,
            brand_col,
        );
        draw_close_icon(
            r,
            close_rect.x + 11.0,
            close_rect.y + 11.0,
            Rgba::new(1.0, 1.0, 1.0, 0.90),
        );
        self.widgets.push(HitItem {
            rect: close_rect,
            action: WidgetAction::DismissNotif,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_now_playing(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let pad_x = 16.0 * s;
        let pad_r = pad_x + 10.0 * s; // Extra right gutter for the vertical page-indicator dots
        let pad_y = 14.0 * s;
        let art_sz = (60.0 * s).round();
        let art_x = cx + pad_x;
        let art_y = cy + pad_y;
        let art_r = 14.0 * s;
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let panel_tint_src = self.art.as_ref().map(|a| a.tint).unwrap_or(accent);
        let neutral_glass = Rgba::new(
            0.76 + panel_tint_src.r * 0.24,
            0.78 + panel_tint_src.g * 0.22,
            0.82 + panel_tint_src.b * 0.18,
            1.0,
        );

        // Top-right Liquid Glass utility buttons:
        // Media page: Keep Expanded | Lock Position | Audio Output | Studio Gear
        // Other pages: Keep Expanded | Lock Position | Studio Gear (Audio Output button hidden)
        let show_audio_btn = self.expanded_panel == ExpandedPanel::Media;
        let gear_rect = RectF {
            x: cx + cw - pad_r - 27.0,
            y: art_y - 2.0,
            w: 27.0,
            h: 27.0,
        };
        let out_rect = RectF {
            x: gear_rect.x - 32.0,
            y: art_y - 2.0,
            w: 27.0,
            h: 27.0,
        };
        let lock_rect = RectF {
            x: if show_audio_btn {
                out_rect.x - 32.0
            } else {
                gear_rect.x - 32.0
            },
            y: art_y - 2.0,
            w: 27.0,
            h: 27.0,
        };
        let pin_rect = RectF {
            x: lock_rect.x - 32.0,
            y: art_y - 2.0,
            w: 27.0,
            h: 27.0,
        };

        let pin_active = self.config.keep_expanded;
        let pin_hov = pin_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            pin_rect.x + 13.5,
            pin_rect.y + 13.5,
            13.5,
            pin_hov,
            pin_active,
            false,
            accent,
        );
        draw_pin_icon(
            r,
            pin_rect.x + 13.5,
            pin_rect.y + 13.5,
            pin_active,
            if pin_active {
                accent
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.94)
            },
        );
        self.widgets.push(HitItem {
            rect: pin_rect,
            action: WidgetAction::ToggleKeepExpanded,
        });

        let lock_active = self.config.lock_position;
        let lock_hov = lock_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            lock_rect.x + 13.5,
            lock_rect.y + 13.5,
            13.5,
            lock_hov,
            lock_active,
            false,
            accent,
        );
        draw_lock_icon(
            r,
            lock_rect.x + 13.5,
            lock_rect.y + 13.5,
            lock_active,
            if lock_active {
                accent
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.94)
            },
        );
        self.widgets.push(HitItem {
            rect: lock_rect,
            action: WidgetAction::ToggleLockPosition,
        });

        if show_audio_btn {
            let out_hov = out_rect.contains(self.mouse_x, self.mouse_y);
            let active_is_hp = self
                .audio_devices
                .iter()
                .find(|d| d.is_default)
                .map(|d| d.is_headphone)
                .unwrap_or(false);
            r.draw_glass_circle_btn(
                out_rect.x + 13.5,
                out_rect.y + 13.5,
                13.5,
                out_hov,
                self.audio_picker_open,
                false,
                accent,
            );
            let out_icon_col = if self.audio_picker_open {
                accent
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.94)
            };
            if active_is_hp {
                draw_headphone_icon(r, out_rect.x + 13.5, out_rect.y + 13.5, out_icon_col);
            } else {
                draw_speaker_output_icon(r, out_rect.x + 13.5, out_rect.y + 13.5, out_icon_col);
            }
            self.widgets.push(HitItem {
                rect: out_rect,
                action: WidgetAction::ToggleAudioPicker,
            });
        }

        let gear_hov = gear_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            gear_rect.x + 13.5,
            gear_rect.y + 13.5,
            13.5,
            gear_hov,
            false,
            false,
            accent,
        );
        draw_gear_icon(
            r,
            gear_rect.x + 13.5,
            gear_rect.y + 13.5,
            Rgba::new(1.0, 1.0, 1.0, 0.94),
        );
        self.widgets.push(HitItem {
            rect: gear_rect,
            action: WidgetAction::OpenStudio,
        });

        // Vertical dot page rail on the right edge (reflects enabled pages & custom order!)
        let has_unread_notifs = self.notif_history.iter().any(|n| n.unread);
        let vpn_connected_dot = self.vpn.status == VpnStatus::Connected;
        let enabled_panels = self.enabled_expanded_panels();
        let draw_page_dots = |r: &mut NativeRenderer,
                              widgets: &mut Vec<HitItem>,
                              active_panel: ExpandedPanel| {
            if enabled_panels.len() <= 1 {
                return;
            }
            let dot_x = cx + cw - 9.5 * s;
            let spacing = 10.5;
            let total_h = (enabled_panels.len() as f32 - 1.0) * spacing;
            let start_y = cy + (ch - total_h) * 0.5;
            for (i, panel) in enabled_panels.iter().enumerate() {
                let dy = start_y + i as f32 * spacing;
                let is_cur = *panel == active_panel;
                if is_cur {
                    let cur_col = if *panel == ExpandedPanel::Vpn && vpn_connected_dot {
                        Rgba::u8(52, 211, 153, 1.0)
                    } else {
                        accent
                    };
                    r.fill_rounded_rect(dot_x - 1.9, dy - 4.8, 3.8, 9.6, 1.9, cur_col);
                } else if *panel == ExpandedPanel::Vpn && vpn_connected_dot {
                    r.fill_circle(dot_x, dy, 2.8, Rgba::u8(52, 211, 153, 0.96));
                } else if *panel == ExpandedPanel::Notifications && has_unread_notifs {
                    r.fill_circle(dot_x, dy, 2.8, accent.with_alpha(0.95));
                } else {
                    r.fill_circle(dot_x, dy, 2.1, Rgba::new(1.0, 1.0, 1.0, 0.34));
                }
                widgets.push(HitItem {
                    rect: RectF {
                        x: dot_x - 6.5,
                        y: dy - 5.0,
                        w: 13.0,
                        h: 10.0,
                    },
                    action: WidgetAction::SelectExpandedPanel(*panel),
                });
            }
        };

        // Alternate expanded pages (scrolled vertically via mouse wheel): Focus, Shelf, System Monitor!
        // Drawn cleanly WITHOUT album art underneath and with neutral Liquid Glass surfaces!
        if self.expanded_panel == ExpandedPanel::Focus {
            let hdr_txt = tr.focus_title.to_uppercase();
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(68.0, (pin_rect.x - art_x - 8.0).clamp(68.0, 180.0));
            r.draw_glass_pill_btn(art_x, art_y + 2.0, hdr_w, 20.0, 10.0, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                art_y + 2.0,
                hdr_w,
                20.0,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );

            let panel_x = cx + pad_x;
            let panel_y = cy + 48.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 62.0 * s).max(96.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            // Top row: quick presets on left + customizable [-][ MM:SS ][+] stepper/input on right
            let presets: [(u32, &str); 3] = [(5, "5m"), (15, "15m"), (25, "25m")];
            let pw = 44.0 * s;
            let ph = 24.0 * s;
            let mut px = panel_x + 14.0 * s;
            let py = panel_y + 12.0 * s;
            let editing_focus = self.focused_field == Some(FieldId::FocusDuration);
            let is_preset = presets.iter().any(|(m, _)| self.focus_total_secs == *m * 60);

            for (mins, lbl) in presets {
                let pr = RectF {
                    x: px,
                    y: py,
                    w: pw,
                    h: ph,
                };
                let active = !editing_focus && self.focus_total_secs == mins * 60;
                let hov = pr.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(pr.x, pr.y, pr.w, pr.h, ph * 0.5, hov, active, accent);
                r.draw_text(
                    lbl,
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    family,
                    11.0 * fscale,
                    700,
                    if active {
                        accent
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.90)
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: pr,
                    action: WidgetAction::FocusSetMinutes(mins),
                });
                px += pw + 6.0 * s;
            }

            // Custom duration controls on top-right: [-] [editable MM:SS / H:MM:SS] [+]
            let step_w = 24.0 * s;
            let edit_w = (78.0 * s).min((panel_x + panel_w - 14.0 * s - px - step_w * 2.0 - 16.0 * s).max(56.0 * s));
            let plus_rect = RectF {
                x: panel_x + panel_w - 14.0 * s - step_w,
                y: py,
                w: step_w,
                h: ph,
            };
            let edit_rect = RectF {
                x: plus_rect.x - 5.0 * s - edit_w,
                y: py,
                w: edit_w,
                h: ph,
            };
            let minus_rect = RectF {
                x: edit_rect.x - 5.0 * s - step_w,
                y: py,
                w: step_w,
                h: ph,
            };

            let minus_hov = minus_rect.contains(self.mouse_x, self.mouse_y);
            let mcx = minus_rect.x + minus_rect.w * 0.5;
            let mcy = minus_rect.y + minus_rect.h * 0.5;
            let step_arm = 4.2 * s;
            let step_stroke = (1.65 * s).clamp(1.4, 2.0);
            r.draw_glass_circle_btn(
                mcx,
                mcy,
                ph * 0.5,
                minus_hov,
                false,
                false,
                accent,
            );
            r.draw_line(
                mcx - step_arm,
                mcy,
                mcx + step_arm,
                mcy,
                step_stroke,
                Rgba::new(1.0, 1.0, 1.0, if minus_hov { 0.98 } else { 0.88 }),
            );
            self.widgets.push(HitItem {
                rect: minus_rect,
                action: WidgetAction::FocusAdjustSecs(-60),
            });

            let edit_hov = edit_rect.contains(self.mouse_x, self.mouse_y);
            let custom_active = editing_focus || !is_preset;
            r.fill_rounded_rect(
                edit_rect.x,
                edit_rect.y,
                edit_rect.w,
                edit_rect.h,
                9.0 * s,
                if editing_focus {
                    accent.with_alpha(0.22)
                } else if edit_hov {
                    Rgba::new(1.0, 1.0, 1.0, 0.16)
                } else if custom_active {
                    accent.with_alpha(0.11)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.08)
                },
            );
            r.draw_rounded_rect(
                edit_rect.x,
                edit_rect.y,
                edit_rect.w,
                edit_rect.h,
                9.0 * s,
                1.0,
                if editing_focus {
                    accent.with_alpha(0.92)
                } else if edit_hov || custom_active {
                    accent.with_alpha(0.55)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.20)
                },
            );
            let edit_display = if editing_focus {
                let blink = (SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
                    / 500)
                    .is_multiple_of(2);
                if blink {
                    format!("{}|", self.edit_buffer)
                } else {
                    self.edit_buffer.clone()
                }
            } else {
                format_focus_clock(self.focus_total_secs)
            };
            r.draw_text(
                &edit_display,
                edit_rect.x + 4.0,
                edit_rect.y,
                (edit_rect.w - 8.0).max(20.0),
                edit_rect.h,
                family,
                11.0 * fscale,
                700,
                if editing_focus || custom_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.92)
                },
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: edit_rect,
                action: WidgetAction::FocusField(FieldId::FocusDuration),
            });

            let plus_hov = plus_rect.contains(self.mouse_x, self.mouse_y);
            let pcx = plus_rect.x + plus_rect.w * 0.5;
            let pcy = plus_rect.y + plus_rect.h * 0.5;
            let plus_col = Rgba::new(1.0, 1.0, 1.0, if plus_hov { 0.98 } else { 0.88 });
            r.draw_glass_circle_btn(
                pcx,
                pcy,
                ph * 0.5,
                plus_hov,
                false,
                false,
                accent,
            );
            r.draw_line(pcx - step_arm, pcy, pcx + step_arm, pcy, step_stroke, plus_col);
            r.draw_line(pcx, pcy - step_arm, pcx, pcy + step_arm, step_stroke, plus_col);
            self.widgets.push(HitItem {
                rect: plus_rect,
                action: WidgetAction::FocusAdjustSecs(60),
            });

            // Start/Pause + Reset Liquid Glass action buttons on bottom-right
            let btn_w = 84.0 * s;
            let btn_h = 30.0 * s;
            let run_rect = RectF {
                x: panel_x + panel_w - btn_w * 2.0 - 22.0 * s,
                y: panel_y + panel_h - btn_h - 14.0 * s,
                w: btn_w,
                h: btn_h,
            };

            // Large crisp countdown clock (click directly to type any custom duration!)
            let clock_txt = if editing_focus {
                if self.edit_buffer.trim().is_empty() {
                    format_focus_clock(self.focus_rem_secs)
                } else if let Some(preview_secs) = parse_focus_duration_secs(&self.edit_buffer) {
                    format_focus_clock(preview_secs)
                } else {
                    format_focus_clock(self.focus_rem_secs)
                }
            } else {
                format_focus_clock(self.focus_rem_secs)
            };
            let clock_rect = RectF {
                x: panel_x + 12.0 * s,
                y: panel_y + 44.0 * s,
                w: (run_rect.x - (panel_x + 12.0 * s) - 8.0 * s).max(110.0 * s),
                h: (panel_h - 54.0 * s).max(40.0 * s),
            };
            let clock_hov = clock_rect.contains(self.mouse_x, self.mouse_y);
            if clock_hov || editing_focus {
                r.fill_rounded_rect(
                    clock_rect.x,
                    clock_rect.y,
                    clock_rect.w,
                    clock_rect.h,
                    10.0 * s,
                    if editing_focus {
                        accent.with_alpha(0.10)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.05)
                    },
                );
            }
            let clock_font = if clock_txt.len() > 5 {
                27.0 * fscale * s.min(1.08)
            } else {
                33.0 * fscale * s.min(1.08)
            };
            r.draw_text(
                &clock_txt,
                clock_rect.x + 4.0 * s,
                clock_rect.y,
                (clock_rect.w - 8.0 * s).max(40.0),
                clock_rect.h,
                family,
                clock_font,
                700,
                if self.focus_running || editing_focus {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.98)
                },
                TextAlign::Left,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: clock_rect,
                action: WidgetAction::FocusField(FieldId::FocusDuration),
            });

            let run_hov = run_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                run_rect.x,
                run_rect.y,
                run_rect.w,
                run_rect.h,
                btn_h * 0.5,
                run_hov,
                self.focus_running,
                accent,
            );
            r.draw_text(
                if self.focus_running {
                    tr.focus_pause
                } else {
                    tr.focus_start
                },
                run_rect.x,
                run_rect.y,
                run_rect.w,
                run_rect.h,
                family,
                12.0 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: run_rect,
                action: WidgetAction::FocusToggleRun,
            });

            let reset_rect = RectF {
                x: panel_x + panel_w - btn_w - 14.0 * s,
                y: panel_y + panel_h - btn_h - 14.0 * s,
                w: btn_w,
                h: btn_h,
            };
            let reset_hov = reset_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                reset_rect.x,
                reset_rect.y,
                reset_rect.w,
                reset_rect.h,
                btn_h * 0.5,
                reset_hov,
                false,
                accent,
            );
            r.draw_text(
                tr.focus_reset,
                reset_rect.x,
                reset_rect.y,
                reset_rect.w,
                reset_rect.h,
                family,
                12.0 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.88),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: reset_rect,
                action: WidgetAction::FocusReset,
            });
            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Focus);
            return;
        }

        if self.expanded_panel == ExpandedPanel::Shelf {
            let hdr_txt = tr.shelf_title.to_uppercase();
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(68.0, 180.0);
            r.draw_glass_pill_btn(art_x, art_y + 2.0, hdr_w, 20.0, 10.0, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                art_y + 2.0,
                hdr_w,
                20.0,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );
            if !self.config.pinned_files.is_empty() {
                let clr_rect = RectF {
                    x: art_x + hdr_w + 8.0,
                    y: art_y + 2.0,
                    w: 52.0,
                    h: 20.0,
                };
                let clr_hov = clr_rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    clr_rect.x,
                    clr_rect.y,
                    clr_rect.w,
                    clr_rect.h,
                    10.0,
                    clr_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    tr.shelf_clear,
                    clr_rect.x,
                    clr_rect.y,
                    clr_rect.w,
                    clr_rect.h,
                    family,
                    10.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.88),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: clr_rect,
                    action: WidgetAction::ShelfClearAll,
                });
            }

            let panel_x = cx + pad_x;
            let panel_y = cy + 48.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 62.0 * s).max(96.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            if self.config.pinned_files.is_empty() {
                r.draw_text(
                    tr.shelf_empty,
                    panel_x + 16.0,
                    panel_y + 8.0,
                    panel_w - 32.0,
                    panel_h - 16.0,
                    family,
                    12.0 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.66),
                    TextAlign::Center,
                    crisp,
                );
            } else {
                let mut ry = panel_y + 10.0;
                let row_h = 28.0;
                for (idx, path) in self.config.pinned_files.iter().take(5).enumerate() {
                    let row_rect = RectF {
                        x: panel_x + 10.0,
                        y: ry,
                        w: panel_w - 20.0,
                        h: row_h,
                    };
                    let name = std::path::Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path.as_str());
                    let open_rect = RectF {
                        x: row_rect.x,
                        y: row_rect.y,
                        w: (row_rect.w - 58.0).max(40.0),
                        h: row_h,
                    };
                    let drag_rect = RectF {
                        x: row_rect.x + row_rect.w - 54.0,
                        y: row_rect.y + 2.0,
                        w: 24.0,
                        h: 24.0,
                    };
                    let rm_rect = RectF {
                        x: row_rect.x + row_rect.w - 26.0,
                        y: row_rect.y + 2.0,
                        w: 24.0,
                        h: 24.0,
                    };
                    let open_hov = open_rect.contains(self.mouse_x, self.mouse_y);
                    r.fill_rounded_rect(
                        row_rect.x,
                        row_rect.y,
                        row_rect.w,
                        row_rect.h,
                        9.0,
                        Rgba::new(1.0, 1.0, 1.0, if open_hov { 0.12 } else { 0.045 }),
                    );
                    r.draw_rounded_rect(
                        row_rect.x,
                        row_rect.y,
                        row_rect.w,
                        row_rect.h,
                        9.0,
                        1.0,
                        Rgba::new(1.0, 1.0, 1.0, if open_hov { 0.20 } else { 0.08 }),
                    );
                    draw_folder_icon(r, row_rect.x + 14.0, row_rect.y + row_h * 0.5, accent);
                    r.draw_text(
                        name,
                        row_rect.x + 28.0,
                        row_rect.y,
                        (open_rect.w - 32.0).max(20.0),
                        row_h,
                        family,
                        11.5 * fscale,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.94),
                        TextAlign::Left,
                        crisp,
                    );
                    self.widgets.push(HitItem {
                        rect: open_rect,
                        action: WidgetAction::ShelfOpenFile(idx),
                    });

                    let drag_hov = drag_rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_circle_btn(
                        drag_rect.x + 12.0,
                        drag_rect.y + 12.0,
                        11.5,
                        drag_hov,
                        false,
                        false,
                        accent,
                    );
                    draw_drag_handle_icon(
                        r,
                        drag_rect.x + 12.0,
                        drag_rect.y + 12.0,
                        Rgba::new(1.0, 1.0, 1.0, 0.85),
                    );
                    self.widgets.push(HitItem {
                        rect: drag_rect,
                        action: WidgetAction::ShelfDragFile(idx),
                    });

                    let rm_hov = rm_rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_circle_btn(
                        rm_rect.x + 12.0,
                        rm_rect.y + 12.0,
                        11.5,
                        rm_hov,
                        false,
                        false,
                        Rgba::u8(248, 113, 113, 1.0),
                    );
                    draw_close_icon(
                        r,
                        rm_rect.x + 12.0,
                        rm_rect.y + 12.0,
                        Rgba::new(1.0, 1.0, 1.0, 0.78),
                    );
                    self.widgets.push(HitItem {
                        rect: rm_rect,
                        action: WidgetAction::ShelfRemoveFile(idx),
                    });
                    ry += row_h + 6.0;
                }
            }
            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Shelf);
            return;
        }

        if self.expanded_panel == ExpandedPanel::Perf {
            let hdr_txt = tr.perf_title.to_uppercase();
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(80.0, 176.0);
            r.draw_glass_pill_btn(art_x, art_y + 2.0, hdr_w, 20.0, 10.0, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                art_y + 2.0,
                hdr_w,
                20.0,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );

            // 1-click System Monitor / Task Manager launcher pill beside the header
            let mon_lbl = format!("{} \u{2197}", tr.perf_open_monitor);
            let mon_w = (r.measure_text_width(&mon_lbl, family, 10.0 * fscale, 600).ceil() + 16.0)
                .clamp(68.0, (pin_rect.x - (art_x + hdr_w + 14.0)).max(68.0));
            let mon_x = art_x + hdr_w + 6.0;
            if mon_x + mon_w <= pin_rect.x - 4.0 {
                let mon_rect = RectF {
                    x: mon_x,
                    y: art_y + 2.0,
                    w: mon_w,
                    h: 20.0,
                };
                let mon_hov = mon_rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    mon_rect.x,
                    mon_rect.y,
                    mon_rect.w,
                    mon_rect.h,
                    10.0,
                    mon_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    &mon_lbl,
                    mon_rect.x,
                    mon_rect.y,
                    mon_rect.w,
                    mon_rect.h,
                    family,
                    10.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, if mon_hov { 0.98 } else { 0.80 }),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: mon_rect,
                    action: WidgetAction::OpenSystemMonitor,
                });
            }

            let panel_x = cx + pad_x;
            let panel_y = cy + 48.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 62.0 * s).max(60.0 * s);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            let inner_pad = 14.0 * s;
            let bar_x = panel_x + inner_pad;
            let bar_w = (panel_w - inner_pad * 2.0).max(80.0);
            let lbl_w = 40.0 * s;
            let row_text_h = 15.0 * s;
            let bar_off = 17.5 * s;
            let bar_h = 5.0 * s;
            let bar_r = bar_h * 0.5;
            let row_gap = 12.0 * s;
            let row_stride = bar_off + bar_h + row_gap;
            let gpu_count = self.stats.gpus.len().min(4);
            let total_rows = 3 + gpu_count;
            let content_h = (total_rows.saturating_sub(1) as f32) * row_stride + bar_off + bar_h;
            let coral = Rgba::u8(248, 113, 113, 0.96);
            let emerald = Rgba::u8(52, 211, 153, 0.95);
            let violet = Rgba::u8(167, 139, 250, 0.95);

            // Row 1: CPU Load + live 24-sample sparkline
            let cpu = self.stats.cpu_percent.min(100);
            let cpu_y = panel_y + ((panel_h - content_h) * 0.5).max(8.0 * s);
            let cpu_col = if cpu >= 85 { coral } else { accent };
            r.draw_text(
                "CPU",
                bar_x,
                cpu_y,
                lbl_w,
                row_text_h,
                family,
                10.8 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.72),
                TextAlign::Left,
                crisp,
            );
            let cpu_detail = format!("{cpu}%  \u{00B7}  {} {}", self.hardware.cpu_cores, tr.perf_cores);
            let cpu_dw = (r
                .measure_text_width(&cpu_detail, family, 11.2 * fscale, 700)
                .ceil()
                + 8.0 * s)
                .min(bar_w * 0.56);
            let spark_x = bar_x + lbl_w + 2.0 * s;
            let spark_w = (bar_w - lbl_w - cpu_dw - 10.0 * s).clamp(0.0, 76.0 * s);
            if spark_w >= 28.0 * s {
                draw_mini_sparkline(
                    r,
                    spark_x,
                    cpu_y + 2.0 * s,
                    spark_w,
                    row_text_h - 4.0 * s,
                    &self.cpu_history,
                    cpu_col,
                );
            }
            r.draw_text(
                &cpu_detail,
                bar_x + bar_w - cpu_dw,
                cpu_y,
                cpu_dw,
                row_text_h,
                family,
                11.2 * fscale,
                700,
                if cpu >= 85 {
                    coral
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.96)
                },
                TextAlign::Right,
                crisp,
            );
            r.fill_rounded_rect(bar_x, cpu_y + bar_off, bar_w, bar_h, bar_r, Rgba::new(1.0, 1.0, 1.0, 0.16));
            let cpu_fill = (bar_w * (cpu as f32 / 100.0)).max(if cpu > 0 { 4.0 * s } else { 0.0 });
            if cpu_fill > 0.5 {
                r.fill_rounded_rect(bar_x, cpu_y + bar_off, cpu_fill, bar_h, bar_r, cpu_col);
            }

            // Row 2: System RAM + live 24-sample sparkline
            let ram = self.stats.ram_percent.min(100);
            let ram_y = cpu_y + row_stride;
            let ram_col = if ram >= 88 { coral } else { accent };
            r.draw_text(
                "RAM",
                bar_x,
                ram_y,
                lbl_w,
                row_text_h,
                family,
                10.8 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.72),
                TextAlign::Left,
                crisp,
            );
            let total_gb = if self.stats.ram_total_gb > 0.1 {
                self.stats.ram_total_gb
            } else {
                self.hardware.total_ram_gb
            };
            let ram_detail = format!("{ram}%  \u{00B7}  {:.1} / {:.1} GB", self.stats.ram_used_gb, total_gb);
            let ram_dw = (r
                .measure_text_width(&ram_detail, family, 11.2 * fscale, 700)
                .ceil()
                + 8.0 * s)
                .min(bar_w * 0.62);
            let ram_spark_w = (bar_w - lbl_w - ram_dw - 10.0 * s).clamp(0.0, 76.0 * s);
            if ram_spark_w >= 28.0 * s {
                draw_mini_sparkline(
                    r,
                    spark_x,
                    ram_y + 2.0 * s,
                    ram_spark_w,
                    row_text_h - 4.0 * s,
                    &self.ram_history,
                    ram_col,
                );
            }
            r.draw_text(
                &ram_detail,
                bar_x + bar_w - ram_dw,
                ram_y,
                ram_dw,
                row_text_h,
                family,
                11.2 * fscale,
                700,
                if ram >= 88 {
                    coral
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.96)
                },
                TextAlign::Right,
                crisp,
            );
            r.fill_rounded_rect(bar_x, ram_y + bar_off, bar_w, bar_h, bar_r, Rgba::new(1.0, 1.0, 1.0, 0.16));
            let ram_fill = (bar_w * (ram as f32 / 100.0)).max(if ram > 0 { 4.0 * s } else { 0.0 });
            if ram_fill > 0.5 {
                r.fill_rounded_rect(bar_x, ram_y + bar_off, ram_fill, bar_h, bar_r, ram_col);
            }

            // Rows 3+: All detected hardware GPUs (iGPU + dGPU) with optional live °C temp
            let mut cur_y = ram_y + row_stride;
            for (g_idx, gpu) in self.stats.gpus.iter().take(4).enumerate() {
                let util = gpu.util_percent.min(100);
                let gy = cur_y;
                cur_y += row_stride;
                let temp_part = gpu
                    .temp_c
                    .map(|t| format!("  \u{00B7}  {t}\u{00B0}C"))
                    .unwrap_or_default();
                let gpu_detail = if gpu.mem_total_gb > 0.05 {
                    format!(
                        "{util}%{temp_part}  \u{00B7}  {:.1}/{:.1} GB",
                        gpu.mem_used_gb, gpu.mem_total_gb
                    )
                } else {
                    format!("{util}%{temp_part}")
                };
                let detail_w = (r
                    .measure_text_width(&gpu_detail, family, 11.0 * fscale, 700)
                    .ceil()
                    + 10.0 * s)
                    .min(bar_w * 0.58);
                let name_w = (bar_w - detail_w - 6.0 * s).max(60.0);
                let gpu_lbl = if gpu_count > 1 {
                    format!("GPU {g_idx} \u{00B7} {}", gpu.name)
                } else {
                    format!("GPU \u{00B7} {}", gpu.name)
                };

                r.push_rect_clip(bar_x, gy, name_w, row_text_h + 2.0);
                r.draw_text(
                    &gpu_lbl,
                    bar_x,
                    gy,
                    name_w + 80.0,
                    row_text_h,
                    family,
                    10.8 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.72),
                    TextAlign::Left,
                    crisp,
                );
                r.pop_rect_clip();

                let hot = util >= 85 || gpu.temp_c.is_some_and(|t| t >= 82);
                r.draw_text(
                    &gpu_detail,
                    bar_x + bar_w - detail_w,
                    gy,
                    detail_w,
                    row_text_h,
                    family,
                    11.0 * fscale,
                    700,
                    if hot {
                        coral
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.96)
                    },
                    TextAlign::Right,
                    crisp,
                );
                r.fill_rounded_rect(
                    bar_x,
                    gy + bar_off,
                    bar_w,
                    bar_h,
                    bar_r,
                    Rgba::new(1.0, 1.0, 1.0, 0.16),
                );
                let gpu_fill =
                    (bar_w * (util as f32 / 100.0)).max(if util > 0 { 4.0 * s } else { 0.0 });
                if gpu_fill > 0.5 {
                    r.fill_rounded_rect(
                        bar_x,
                        gy + bar_off,
                        gpu_fill,
                        bar_h,
                        bar_r,
                        if hot { coral } else { accent },
                    );
                }
            }

            // Network Live Throughput row (Download ↓ & Upload ↑)
            let net_y = cur_y;
            r.draw_text(
                "NET",
                bar_x,
                net_y,
                lbl_w,
                row_text_h,
                family,
                10.8 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.72),
                TextAlign::Left,
                crisp,
            );
            let up_txt = format!("\u{2191} {}", format_net_speed(self.stats.net_tx_bps));
            let dn_txt = format!("\u{2193} {}", format_net_speed(self.stats.net_rx_bps));
            let up_w = (r.measure_text_width(&up_txt, family, 11.0 * fscale, 700).ceil() + 6.0 * s)
                .min(bar_w * 0.42);
            let dn_w = (r.measure_text_width(&dn_txt, family, 11.0 * fscale, 700).ceil() + 6.0 * s)
                .min(bar_w * 0.42);
            r.draw_text(
                &up_txt,
                bar_x + bar_w - up_w,
                net_y,
                up_w,
                row_text_h,
                family,
                11.0 * fscale,
                700,
                if self.stats.net_tx_bps > 0 {
                    violet
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.62)
                },
                TextAlign::Right,
                crisp,
            );
            r.draw_text(
                &dn_txt,
                bar_x + bar_w - up_w - dn_w - 8.0 * s,
                net_y,
                dn_w,
                row_text_h,
                family,
                11.0 * fscale,
                700,
                if self.stats.net_rx_bps > 0 {
                    emerald
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.78)
                },
                TextAlign::Right,
                crisp,
            );
            // Dual-direction log-scaled network bar (left half = Download ↓, right half = Upload ↑)
            let half_gap = 6.0 * s;
            let half_w = ((bar_w - half_gap) * 0.5).max(20.0);
            r.fill_rounded_rect(
                bar_x,
                net_y + bar_off,
                half_w,
                bar_h,
                bar_r,
                Rgba::new(1.0, 1.0, 1.0, 0.16),
            );
            r.fill_rounded_rect(
                bar_x + half_w + half_gap,
                net_y + bar_off,
                half_w,
                bar_h,
                bar_r,
                Rgba::new(1.0, 1.0, 1.0, 0.16),
            );
            let rx_ratio = (((self.stats.net_rx_bps as f64) / 1024.0).ln_1p() / 11.5).clamp(0.0, 1.0) as f32;
            let tx_ratio = (((self.stats.net_tx_bps as f64) / 1024.0).ln_1p() / 11.5).clamp(0.0, 1.0) as f32;
            let rx_fill = (half_w * rx_ratio).max(if self.stats.net_rx_bps > 0 { 4.0 * s } else { 0.0 });
            let tx_fill = (half_w * tx_ratio).max(if self.stats.net_tx_bps > 0 { 4.0 * s } else { 0.0 });
            if rx_fill > 0.5 {
                r.fill_rounded_rect(bar_x, net_y + bar_off, rx_fill, bar_h, bar_r, emerald);
            }
            if tx_fill > 0.5 {
                r.fill_rounded_rect(
                    bar_x + half_w + half_gap,
                    net_y + bar_off,
                    tx_fill,
                    bar_h,
                    bar_r,
                    violet,
                );
            }

            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Perf);
            return;
        }

        if self.expanded_panel == ExpandedPanel::Notifications {
            let has_notifs = !self.notif_history.is_empty();
            let hdr_txt = if !has_notifs {
                tr.notif_panel_title.to_uppercase()
            } else {
                format!(
                    "{}  \u{00B7}  {}",
                    tr.notif_panel_title.to_uppercase(),
                    self.notif_history.len()
                )
            };
            let clr_w = if has_notifs {
                (r.measure_text_width(tr.notif_panel_clear, family, 10.0 * fscale, 600).ceil()
                    + 18.0)
                    .clamp(54.0, 92.0)
            } else {
                0.0
            };
            let max_hdr_w = (pin_rect.x
                - art_x
                - 8.0
                - if has_notifs { clr_w + 8.0 } else { 0.0 })
            .clamp(78.0, 200.0);
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(78.0, max_hdr_w);
            r.draw_glass_pill_btn(art_x, art_y + 1.0, hdr_w, 22.0, 11.0, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                art_y + 1.0,
                hdr_w,
                22.0,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );
            let clr_rect = if has_notifs {
                let rect = RectF {
                    x: art_x + hdr_w + 8.0,
                    y: art_y + 1.0,
                    w: clr_w,
                    h: 22.0,
                };
                let clr_hov = rect.contains(self.mouse_x, self.mouse_y);
                let clr_accent = if clr_hov {
                    Rgba::u8(248, 113, 113, 1.0)
                } else {
                    accent
                };
                r.draw_glass_pill_btn(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    11.0,
                    clr_hov,
                    false,
                    clr_accent,
                );
                r.draw_text(
                    tr.notif_panel_clear,
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    family,
                    10.0 * fscale,
                    600,
                    if clr_hov {
                        Rgba::new(1.0, 1.0, 1.0, 0.98)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.88)
                    },
                    TextAlign::Center,
                    crisp,
                );
                Some(rect)
            } else {
                None
            };

            let panel_x = cx + pad_x;
            let panel_y = cy + 48.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 62.0 * s).max(60.0 * s);
            self.notif_panel_rect = RectF {
                x: panel_x,
                y: panel_y,
                w: panel_w,
                h: panel_h,
            };
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            if !has_notifs {
                self.notif_max_scroll = 0.0;
                self.notif_scroll_y = 0.0;
                r.draw_text(
                    tr.notif_panel_empty,
                    panel_x + 16.0 * s,
                    panel_y + 8.0 * s,
                    panel_w - 32.0 * s,
                    panel_h - 16.0 * s,
                    family,
                    12.0 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.66),
                    TextAlign::Center,
                    crisp,
                );
            } else {
                let inner_pad_x = 10.0 * s;
                let inner_pad_y = 10.0 * s;
                let row_h = 42.0 * s;
                let row_gap = 6.0 * s;
                let total_list_h = self.notif_history.len() as f32 * row_h
                    + self.notif_history.len().saturating_sub(1) as f32 * row_gap;
                let view_h = (panel_h - inner_pad_y * 2.0).max(row_h);
                self.notif_max_scroll = (total_list_h - view_h).max(0.0);
                self.notif_scroll_y = self.notif_scroll_y.clamp(0.0, self.notif_max_scroll);

                let start_y = if total_list_h < view_h {
                    panel_y + (panel_h - total_list_h) * 0.5
                } else {
                    panel_y + inner_pad_y - self.notif_scroll_y
                };

                let clip_top = panel_y + 4.0 * s;
                let clip_h = (panel_h - 8.0 * s).max(1.0);
                let clip_rect = RectF {
                    x: panel_x + 2.0,
                    y: clip_top,
                    w: (panel_w - 4.0).max(1.0),
                    h: clip_h,
                };
                r.push_rect_clip(clip_rect.x, clip_rect.y, clip_rect.w, clip_rect.h);

                let lang = Lang::from_code(&self.config.language);
                let mut ry = start_y;
                for (idx, item) in self.notif_history.iter().enumerate() {
                    if ry + row_h < clip_top - 2.0 {
                        ry += row_h + row_gap;
                        continue;
                    }
                    if ry > clip_top + clip_h + 2.0 {
                        break;
                    }
                    let row_rect = RectF {
                        x: panel_x + inner_pad_x,
                        y: ry,
                        w: (panel_w - inner_pad_x * 2.0).max(60.0),
                        h: row_h,
                    };
                    let rm_sz = 22.0 * s;
                    let rm_rect = RectF {
                        x: row_rect.x + row_rect.w - rm_sz - 6.0 * s,
                        y: row_rect.y + (row_h - rm_sz) * 0.5,
                        w: rm_sz,
                        h: rm_sz,
                    };
                    let open_rect = RectF {
                        x: row_rect.x,
                        y: row_rect.y,
                        w: (row_rect.w - rm_sz - 12.0 * s).max(40.0),
                        h: row_h,
                    };
                    // Clip interactive hitboxes strictly to the visible scroll viewport so
                    // scrolled rows NEVER bleed out over header buttons ("Clear all")!
                    let open_hit = open_rect.intersect(clip_rect);
                    let rm_hit = rm_rect.intersect(clip_rect);
                    let open_hov = open_hit.is_some_and(|hr| hr.contains(self.mouse_x, self.mouse_y));
                    let brand_col = Rgba::from_hex(item.banner.accent_hex, 1.0);

                    r.fill_rounded_rect(
                        row_rect.x,
                        row_rect.y,
                        row_rect.w,
                        row_rect.h,
                        10.0 * s,
                        Rgba::new(1.0, 1.0, 1.0, if open_hov { 0.12 } else { 0.05 }),
                    );
                    r.draw_rounded_rect(
                        row_rect.x,
                        row_rect.y,
                        row_rect.w,
                        row_rect.h,
                        10.0 * s,
                        1.0,
                        if open_hov {
                            brand_col.with_alpha(0.45)
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.09)
                        },
                    );

                    // Brand badge square on left
                    let icon_sz = 26.0 * s;
                    let ix = row_rect.x + 8.0 * s;
                    let iy = row_rect.y + (row_h - icon_sz) * 0.5;
                    r.fill_rounded_rect(ix, iy, icon_sz, icon_sz, 8.0 * s, brand_col.with_alpha(0.92));
                    r.draw_rounded_rect(
                        ix,
                        iy,
                        icon_sz,
                        icon_sz,
                        8.0 * s,
                        0.8,
                        Rgba::new(1.0, 1.0, 1.0, 0.28),
                    );
                    let badge_txt_col = if item.banner.accent_hex == "#E2E8F0" {
                        Rgba::u8(15, 23, 42, 0.96)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.98)
                    };
                    r.draw_text(
                        item.banner.badge_text,
                        ix,
                        iy,
                        icon_sz,
                        icon_sz,
                        family,
                        if item.banner.badge_text.len() > 1 {
                            10.0 * fscale
                        } else {
                            12.5 * fscale
                        },
                        700,
                        badge_txt_col,
                        TextAlign::Center,
                        crisp,
                    );

                    // Meta & message lines
                    let tx = ix + icon_sz + 9.0 * s;
                    let tw = (rm_rect.x - tx - 6.0 * s).max(40.0);
                    let meta_txt = format!(
                        "{}  \u{00B7}  {}",
                        item.banner.app_name.to_uppercase(),
                        item.time_label
                    );
                    let (line1, line2) = if item.banner.unread_count > 0 {
                        let msg = match lang {
                            Lang::Vi => format!("{} thông báo mới", item.banner.unread_count),
                            Lang::Zh => format!("{} 条新通知", item.banner.unread_count),
                            Lang::En => {
                                if item.banner.unread_count == 1 {
                                    "1 new notification".to_string()
                                } else {
                                    format!("{} new notifications", item.banner.unread_count)
                                }
                            }
                        };
                        (format!("{} — {}", item.banner.title, msg), meta_txt)
                    } else if item.banner.body.is_empty() {
                        (item.banner.title.clone(), meta_txt)
                    } else {
                        (item.banner.title.clone(), item.banner.body.clone())
                    };

                    // Top row: Title on left, App · Time on right (when body is present)
                    if !item.banner.body.is_empty() && item.banner.unread_count == 0 {
                        let time_w = (r
                            .measure_text_width(&item.time_label, family, 9.5 * fscale, 600)
                            .ceil()
                            + 6.0)
                            .min(tw * 0.35);
                        r.draw_text(
                            &line1,
                            tx,
                            row_rect.y + 4.5 * s,
                            (tw - time_w - 4.0 * s).max(20.0),
                            16.0 * s,
                            family,
                            11.2 * fscale,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, 0.96),
                            TextAlign::Left,
                            crisp,
                        );
                        r.draw_text(
                            &item.time_label,
                            tx + tw - time_w,
                            row_rect.y + 5.0 * s,
                            time_w,
                            15.0 * s,
                            family,
                            9.5 * fscale,
                            600,
                            brand_col.with_alpha(0.88),
                            TextAlign::Right,
                            crisp,
                        );
                    } else {
                        r.draw_text(
                            &line1,
                            tx,
                            row_rect.y + 4.5 * s,
                            tw,
                            16.0 * s,
                            family,
                            11.2 * fscale,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, 0.96),
                            TextAlign::Left,
                            crisp,
                        );
                    }
                    r.draw_text(
                        &line2,
                        tx,
                        row_rect.y + 21.5 * s,
                        tw,
                        15.0 * s,
                        family,
                        10.2 * fscale,
                        base_w,
                        Rgba::new(1.0, 1.0, 1.0, 0.72),
                        TextAlign::Left,
                        crisp,
                    );

                    if let Some(hr) = open_hit {
                        self.widgets.push(HitItem {
                            rect: hr,
                            action: WidgetAction::NotifOpenItem(idx),
                        });
                    }

                    // Per-item dismiss button
                    let rm_hov = rm_hit.is_some_and(|hr| hr.contains(self.mouse_x, self.mouse_y));
                    r.draw_glass_circle_btn(
                        rm_rect.x + rm_sz * 0.5,
                        rm_rect.y + rm_sz * 0.5,
                        rm_sz * 0.5,
                        rm_hov,
                        false,
                        false,
                        Rgba::u8(248, 113, 113, 1.0),
                    );
                    draw_close_icon(
                        r,
                        rm_rect.x + rm_sz * 0.5,
                        rm_rect.y + rm_sz * 0.5,
                        Rgba::new(1.0, 1.0, 1.0, 0.78),
                    );
                    if let Some(hr) = rm_hit {
                        self.widgets.push(HitItem {
                            rect: hr,
                            action: WidgetAction::NotifRemoveItem(idx),
                        });
                    }

                    ry += row_h + row_gap;
                }

                r.pop_rect_clip();

                // Subtle scroll indicator thumb when list overflows
                if self.notif_max_scroll > 0.5 {
                    let track_y = panel_y + 10.0 * s;
                    let track_h = (panel_h - 20.0 * s).max(16.0);
                    let thumb_h = (track_h * (view_h / total_list_h)).clamp(18.0, track_h);
                    let scroll_frac = (self.notif_scroll_y / self.notif_max_scroll).clamp(0.0, 1.0);
                    let thumb_y = track_y + (track_h - thumb_h) * scroll_frac;
                    r.fill_rounded_rect(
                        panel_x + panel_w - 5.0 * s,
                        thumb_y,
                        2.5 * s,
                        thumb_h,
                        1.25 * s,
                        Rgba::new(1.0, 1.0, 1.0, 0.28),
                    );
                }
            }

            // Register Clear All hitbox AFTER scrolled rows so nothing in the list can ever shadow it
            if let Some(rect) = clr_rect {
                self.widgets.push(HitItem {
                    rect,
                    action: WidgetAction::NotifClearAll,
                });
            }

            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Notifications);
            return;
        }

        if self.expanded_panel == ExpandedPanel::Vpn {
            let warp_orange = Rgba::u8(244, 129, 32, 1.0);
            let emerald = Rgba::u8(52, 211, 153, 1.0);
            let amber = Rgba::u8(251, 191, 36, 1.0);
            let soft_red = Rgba::u8(248, 113, 113, 1.0);
            let is_auto_sel = self.vpn_selected_country == "AUTO";

            let hdr_txt = match self.vpn.status {
                VpnStatus::Connected => format!("{}  \u{00B7}  ON", tr.vpn_title),
                VpnStatus::Connecting => format!("{}  \u{00B7}  ...", tr.vpn_title),
                _ => tr.vpn_title.to_string(),
            };
            let hdr_col = match self.vpn.status {
                VpnStatus::Connected => {
                    if self.vpn.active_mode_auto {
                        warp_orange
                    } else {
                        emerald
                    }
                }
                VpnStatus::Connecting | VpnStatus::Disconnecting => amber,
                VpnStatus::Error => soft_red,
                VpnStatus::Disconnected => accent,
            };
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(58.0, 130.0);
            r.draw_glass_pill_btn(
                art_x,
                art_y + 2.0,
                hdr_w,
                20.0,
                10.0,
                false,
                self.vpn.status == VpnStatus::Connected,
                hdr_col,
            );
            r.draw_text(
                &hdr_txt,
                art_x,
                art_y + 2.0,
                hdr_w,
                20.0,
                family,
                10.0 * fscale,
                700,
                hdr_col,
                TextAlign::Center,
                crisp,
            );

            // Refresh servers / IP button
            let ref_lbl = if self.vpn.loading_servers {
                "..."
            } else {
                tr.vpn_refresh
            };
            let ref_w = (r.measure_text_width(ref_lbl, family, 10.0 * fscale, 600).ceil() + 18.0)
                .clamp(52.0, 92.0);
            let ref_rect = RectF {
                x: art_x + hdr_w + 8.0,
                y: art_y + 2.0,
                w: ref_w,
                h: 20.0,
            };
            let ref_hov = ref_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                ref_rect.x,
                ref_rect.y,
                ref_rect.w,
                ref_rect.h,
                10.0,
                ref_hov,
                false,
                accent,
            );
            r.draw_text(
                ref_lbl,
                ref_rect.x,
                ref_rect.y,
                ref_rect.w,
                ref_rect.h,
                family,
                10.0 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.88),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: ref_rect,
                action: WidgetAction::VpnRefresh,
            });

            // Live Steam Store + Workshop reachability pill (1-click re-verify or auto-switch IP!)
            if self.vpn.status == VpnStatus::Connected
                || self.vpn.steam_status != SteamCheckStatus::Unknown
            {
                let (st_lbl, st_col, st_active) = match self.vpn.steam_status {
                    SteamCheckStatus::Ready => ("Steam OK", emerald, true),
                    SteamCheckStatus::Checking => ("Steam...", amber, false),
                    SteamCheckStatus::PartialStore => ("Workshop \u{2715}", amber, false),
                    SteamCheckStatus::Blocked => ("Steam \u{2715}", soft_red, false),
                    SteamCheckStatus::Unknown => ("Steam ?", accent, false),
                };
                let st_w = (r.measure_text_width(st_lbl, family, 10.0 * fscale, 700).ceil() + 18.0)
                    .clamp(58.0, 96.0);
                let st_rect = RectF {
                    x: ref_rect.x + ref_rect.w + 6.0,
                    y: art_y + 2.0,
                    w: st_w,
                    h: 20.0,
                };
                if st_rect.x + st_rect.w <= cx + cw - pad_r - 86.0 {
                    let st_hov = st_rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_pill_btn(
                        st_rect.x,
                        st_rect.y,
                        st_rect.w,
                        st_rect.h,
                        10.0,
                        st_hov,
                        st_active,
                        st_col,
                    );
                    r.draw_text(
                        st_lbl,
                        st_rect.x,
                        st_rect.y,
                        st_rect.w,
                        st_rect.h,
                        family,
                        10.0 * fscale,
                        700,
                        st_col,
                        TextAlign::Center,
                        crisp,
                    );
                    self.widgets.push(HitItem {
                        rect: st_rect,
                        action: WidgetAction::VpnSteamAction,
                    });
                }
            }

            let panel_x = cx + pad_x;
            let panel_y = cy + 48.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 62.0 * s).max(120.0 * s);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            let ix = panel_x + 12.0 * s;
            let iw = (panel_w - 24.0 * s).max(80.0);

            // Row 1: Cloudflare WARP-inspired hero status + large toggle switch
            let hero_y = panel_y + 10.0 * s;
            let status_txt = match self.vpn.status {
                VpnStatus::Connected => tr.vpn_connected,
                VpnStatus::Connecting => tr.vpn_connecting,
                VpnStatus::Disconnecting => tr.vpn_disconnecting,
                VpnStatus::Error => tr.vpn_error,
                VpnStatus::Disconnected => tr.vpn_disconnected,
            };
            let status_col = match self.vpn.status {
                VpnStatus::Connected => {
                    if self.vpn.active_mode_auto {
                        warp_orange
                    } else {
                        emerald
                    }
                }
                VpnStatus::Connecting | VpnStatus::Disconnecting => amber,
                VpnStatus::Error => soft_red,
                VpnStatus::Disconnected => Rgba::new(1.0, 1.0, 1.0, 0.96),
            };
            let sw_w = 56.0 * s;
            let sw_h = 28.0 * s;
            let sw_rect = RectF {
                x: ix + iw - sw_w,
                y: hero_y + 6.0 * s,
                w: sw_w,
                h: sw_h,
            };
            let text_w = (sw_rect.x - ix - 10.0 * s).max(80.0);
            r.draw_text(
                status_txt,
                ix,
                hero_y,
                text_w,
                19.0 * s,
                family,
                14.0 * fscale,
                700,
                status_col,
                TextAlign::Left,
                crisp,
            );

            let sub_txt = if !self.vpn.status_detail.is_empty() {
                self.vpn.status_detail.clone()
            } else if !self.vpn.public_ip.is_empty() {
                let mut parts = format!("IP: {}", self.vpn.public_ip);
                if !self.vpn.public_country.is_empty() {
                    parts.push_str(&format!("  \u{00B7}  {}", self.vpn.public_country));
                }
                if self.vpn.status == VpnStatus::Connected && !self.vpn.active_protocol.is_empty() {
                    parts.push_str(&format!("  \u{00B7}  {}", self.vpn.active_protocol));
                }
                parts
            } else if self.vpn.loading_servers {
                tr.vpn_loading_servers.to_string()
            } else {
                tr.vpn_no_servers.to_string()
            };
            r.draw_text(
                &sub_txt,
                ix,
                hero_y + 21.0 * s,
                text_w,
                16.0 * s,
                family,
                10.4 * fscale,
                base_w,
                if self.vpn.status == VpnStatus::Error {
                    soft_red.with_alpha(0.92)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.72)
                },
                TextAlign::Left,
                crisp,
            );

            // WARP-style big pill power toggle
            let sw_hov = sw_rect.contains(self.mouse_x, self.mouse_y);
            let sw_on = self.vpn.status == VpnStatus::Connected;
            let sw_busy = matches!(
                self.vpn.status,
                VpnStatus::Connecting | VpnStatus::Disconnecting
            );
            let sw_track_col = if sw_on {
                if self.vpn.active_mode_auto {
                    warp_orange.with_alpha(if sw_hov { 0.96 } else { 0.88 })
                } else {
                    emerald.with_alpha(if sw_hov { 0.96 } else { 0.86 })
                }
            } else if sw_busy {
                amber.with_alpha(0.76)
            } else {
                Rgba::new(1.0, 1.0, 1.0, if sw_hov { 0.22 } else { 0.14 })
            };
            r.fill_rounded_rect(sw_rect.x, sw_rect.y, sw_w, sw_h, sw_h * 0.5, sw_track_col);
            r.draw_rounded_rect(
                sw_rect.x,
                sw_rect.y,
                sw_w,
                sw_h,
                sw_h * 0.5,
                1.0,
                Rgba::new(1.0, 1.0, 1.0, if sw_on { 0.42 } else { 0.22 }),
            );
            let thumb_r = 10.5 * s;
            let thumb_cx = if sw_on {
                sw_rect.x + sw_w - thumb_r - 3.5 * s
            } else if sw_busy {
                sw_rect.x + sw_w * 0.5
            } else {
                sw_rect.x + thumb_r + 3.5 * s
            };
            r.fill_circle(
                thumb_cx,
                sw_rect.y + sw_h * 0.5,
                thumb_r,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
            );
            self.widgets.push(HitItem {
                rect: sw_rect,
                action: WidgetAction::VpnToggleConnect,
            });

            // Hairline divider
            let div_y = panel_y + 56.0 * s;
            r.fill_rounded_rect(ix, div_y, iw, 1.0, 0.5, Rgba::new(1.0, 1.0, 1.0, 0.09));

            // Row 2: Standalone Auto + Country Selector Pills (AUTO + 5 live countries per page + < > paging)
            let row2_y = panel_y + 64.0 * s;
            let pill_h = 26.0 * s;
            let auto_w = 48.0 * s;
            let auto_rect = RectF {
                x: ix,
                y: row2_y,
                w: auto_w,
                h: pill_h,
            };
            let auto_hov = auto_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                auto_rect.x,
                auto_rect.y,
                auto_rect.w,
                auto_rect.h,
                pill_h * 0.5,
                auto_hov,
                is_auto_sel,
                warp_orange,
            );
            r.draw_text(
                "AUTO",
                auto_rect.x,
                auto_rect.y,
                auto_rect.w,
                auto_rect.h,
                family,
                10.0 * fscale,
                700,
                if is_auto_sel {
                    warp_orange
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.90)
                },
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: auto_rect,
                action: WidgetAction::VpnSelectAuto,
            });

            let per_page = 5usize;
            let total_countries = self.vpn.countries.len();
            let max_page = total_countries.saturating_sub(1) / per_page;
            if self.vpn_country_page > max_page {
                self.vpn_country_page = max_page;
            }
            let nav_w = if total_countries > per_page {
                48.0 * s
            } else {
                0.0
            };
            let c_start_x = auto_rect.x + auto_w + 6.0 * s;
            let c_avail_w = (iw - auto_w - 6.0 * s - nav_w).max(60.0);
            let chip_gap = 5.0 * s;
            let chip_w = ((c_avail_w - chip_gap * (per_page as f32 - 1.0)) / per_page as f32)
                .clamp(32.0 * s, 54.0 * s);

            let page_start = self.vpn_country_page * per_page;
            let mut cx_chip = c_start_x;
            for (code, _name, _cnt) in self.vpn.countries.iter().skip(page_start).take(per_page) {
                let cr = RectF {
                    x: cx_chip,
                    y: row2_y,
                    w: chip_w,
                    h: pill_h,
                };
                let selected = self.vpn_selected_country == *code;
                let hov = cr.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    cr.x,
                    cr.y,
                    cr.w,
                    cr.h,
                    pill_h * 0.5,
                    hov,
                    selected,
                    accent,
                );
                r.draw_text(
                    code,
                    cr.x,
                    cr.y,
                    cr.w,
                    cr.h,
                    family,
                    10.5 * fscale,
                    700,
                    if selected {
                        accent
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.88)
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: cr,
                    action: WidgetAction::VpnSelectCountry(code.clone()),
                });
                cx_chip += chip_w + chip_gap;
            }

            if total_countries > per_page {
                let btn_sz = 21.0 * s;
                let prev_c = RectF {
                    x: ix + iw - btn_sz * 2.0 - 4.0 * s,
                    y: row2_y + (pill_h - btn_sz) * 0.5,
                    w: btn_sz,
                    h: btn_sz,
                };
                let next_c = RectF {
                    x: ix + iw - btn_sz,
                    y: row2_y + (pill_h - btn_sz) * 0.5,
                    w: btn_sz,
                    h: btn_sz,
                };
                for (rect, lbl, enabled, act) in [
                    (
                        prev_c,
                        "\u{2039}",
                        self.vpn_country_page > 0,
                        WidgetAction::VpnCountryPagePrev,
                    ),
                    (
                        next_c,
                        "\u{203A}",
                        self.vpn_country_page < max_page,
                        WidgetAction::VpnCountryPageNext,
                    ),
                ] {
                    let hov = enabled && rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_circle_btn(
                        rect.x + btn_sz * 0.5,
                        rect.y + btn_sz * 0.5,
                        btn_sz * 0.5,
                        hov,
                        false,
                        false,
                        accent,
                    );
                    r.draw_text(
                        lbl,
                        rect.x,
                        rect.y - 1.0,
                        btn_sz,
                        btn_sz,
                        family,
                        13.0 * fscale,
                        700,
                        Rgba::new(1.0, 1.0, 1.0, if enabled { 0.90 } else { 0.30 }),
                        TextAlign::Center,
                        crisp,
                    );
                    if enabled {
                        self.widgets.push(HitItem { rect, action: act });
                    }
                }
            }

            // Row 3: Selected Country Server IP Picker Card
            let row3_y = panel_y + 98.0 * s;
            let row3_h = (panel_y + panel_h - row3_y - 10.0 * s).max(36.0 * s);
            r.fill_rounded_rect(
                ix,
                row3_y,
                iw,
                row3_h,
                10.0 * s,
                Rgba::new(1.0, 1.0, 1.0, 0.055),
            );
            r.draw_rounded_rect(
                ix,
                row3_y,
                iw,
                row3_h,
                10.0 * s,
                1.0,
                Rgba::new(1.0, 1.0, 1.0, 0.10),
            );

            let want_switch = self.vpn_target_differs_from_active();
            let switch_w = if want_switch { 58.0 * s } else { 0.0 };

            if is_auto_sel {
                if let Some(ref act) = self.vpn.active_server {
                    if self.vpn.status == VpnStatus::Connected && self.vpn.active_mode_auto {
                        let line1 = format!("AUTO  \u{00B7}  {}  \u{00B7}  {}", act.country_code, act.ip);
                        let line2 = format!(
                            "{}  \u{00B7}  {}ms  \u{00B7}  {} Mbps",
                            act.country_name, act.ping_ms, act.speed_mbps
                        );
                        let info_w = (iw - 20.0 * s - switch_w).max(60.0);
                        r.draw_text(
                            &line1,
                            ix + 10.0 * s,
                            row3_y + 4.0 * s,
                            info_w,
                            16.0 * s,
                            family,
                            11.5 * fscale,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, 0.96),
                            TextAlign::Left,
                            crisp,
                        );
                        r.draw_text(
                            &line2,
                            ix + 10.0 * s,
                            row3_y + 20.5 * s,
                            info_w,
                            15.0 * s,
                            family,
                            10.0 * fscale,
                            base_w,
                            Rgba::new(1.0, 1.0, 1.0, 0.72),
                            TextAlign::Left,
                            crisp,
                        );
                    } else {
                        r.draw_text(
                            tr.vpn_auto_desc,
                            ix + 10.0 * s,
                            row3_y,
                            (iw - 20.0 * s - switch_w).max(60.0),
                            row3_h,
                            family,
                            11.0 * fscale,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, 0.84),
                            TextAlign::Left,
                            crisp,
                        );
                    }
                } else {
                    let info_txt = if self.vpn.loading_servers {
                        tr.vpn_loading_servers
                    } else {
                        tr.vpn_auto_desc
                    };
                    r.draw_text(
                        info_txt,
                        ix + 10.0 * s,
                        row3_y,
                        (iw - 20.0 * s - switch_w).max(60.0),
                        row3_h,
                        family,
                        11.0 * fscale,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.84),
                        TextAlign::Left,
                        crisp,
                    );
                }
            } else {
                let country_srvs = self.vpn_servers_for_selected_country();
                if country_srvs.is_empty() {
                    let msg = if self.vpn.loading_servers {
                        tr.vpn_loading_servers
                    } else {
                        tr.vpn_no_servers
                    };
                    r.draw_text(
                        msg,
                        ix + 10.0 * s,
                        row3_y,
                        iw - 20.0 * s,
                        row3_h,
                        family,
                        11.0 * fscale,
                        base_w,
                        Rgba::new(1.0, 1.0, 1.0, 0.66),
                        TextAlign::Center,
                        crisp,
                    );
                } else {
                    let idx = self.vpn_selected_server_idx.min(country_srvs.len() - 1);
                    let srv = country_srvs[idx];
                    let btn_sz = 22.0 * s;
                    let arrows_w = if country_srvs.len() > 1 {
                        btn_sz * 2.0 + 12.0 * s
                    } else {
                        0.0
                    };
                    let info_w = (iw - 18.0 * s - arrows_w - switch_w).max(60.0);
                    let line1 = format!("{}  \u{00B7}  {}", srv.country_code, srv.ip);
                    let line2 = format!(
                        "{}  \u{00B7}  {}ms  \u{00B7}  {} Mbps  ({}/{})",
                        srv.country_name,
                        srv.ping_ms,
                        srv.speed_mbps,
                        idx + 1,
                        country_srvs.len()
                    );
                    r.draw_text(
                        &line1,
                        ix + 10.0 * s,
                        row3_y + 4.0 * s,
                        info_w,
                        16.0 * s,
                        family,
                        11.5 * fscale,
                        700,
                        Rgba::new(1.0, 1.0, 1.0, 0.96),
                        TextAlign::Left,
                        crisp,
                    );
                    r.draw_text(
                        &line2,
                        ix + 10.0 * s,
                        row3_y + 20.5 * s,
                        info_w,
                        15.0 * s,
                        family,
                        10.0 * fscale,
                        base_w,
                        Rgba::new(1.0, 1.0, 1.0, 0.70),
                        TextAlign::Left,
                        crisp,
                    );

                    if country_srvs.len() > 1 {
                        let right_edge = ix + iw - 8.0 * s - switch_w;
                        let next_r = RectF {
                            x: right_edge - btn_sz,
                            y: row3_y + (row3_h - btn_sz) * 0.5,
                            w: btn_sz,
                            h: btn_sz,
                        };
                        let prev_r = RectF {
                            x: next_r.x - btn_sz - 4.0 * s,
                            y: row3_y + (row3_h - btn_sz) * 0.5,
                            w: btn_sz,
                            h: btn_sz,
                        };
                        for (rect, lbl, act) in [
                            (prev_r, "\u{2039}", WidgetAction::VpnPrevServer),
                            (next_r, "\u{203A}", WidgetAction::VpnNextServer),
                        ] {
                            let hov = rect.contains(self.mouse_x, self.mouse_y);
                            r.draw_glass_circle_btn(
                                rect.x + btn_sz * 0.5,
                                rect.y + btn_sz * 0.5,
                                btn_sz * 0.5,
                                hov,
                                false,
                                false,
                                accent,
                            );
                            r.draw_text(
                                lbl,
                                rect.x,
                                rect.y - 1.0,
                                btn_sz,
                                btn_sz,
                                family,
                                13.5 * fscale,
                                700,
                                Rgba::new(1.0, 1.0, 1.0, 0.92),
                                TextAlign::Center,
                                crisp,
                            );
                            self.widgets.push(HitItem { rect, action: act });
                        }
                    }
                }
            }

            if want_switch {
                let sw_btn = RectF {
                    x: ix + iw - switch_w - 4.0 * s,
                    y: row3_y + (row3_h - 22.0 * s) * 0.5,
                    w: switch_w,
                    h: 22.0 * s,
                };
                let sw_btn_hov = sw_btn.contains(self.mouse_x, self.mouse_y);
                let sw_lbl = match Lang::from_code(&self.config.language) {
                    Lang::Vi => "Đổi IP",
                    Lang::Zh => "切换",
                    Lang::En => "Switch",
                };
                r.draw_glass_pill_btn(
                    sw_btn.x,
                    sw_btn.y,
                    sw_btn.w,
                    sw_btn.h,
                    11.0 * s,
                    sw_btn_hov,
                    true,
                    accent,
                );
                r.draw_text(
                    sw_lbl,
                    sw_btn.x,
                    sw_btn.y,
                    sw_btn.w,
                    sw_btn.h,
                    family,
                    10.0 * fscale,
                    700,
                    accent,
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: sw_btn,
                    action: WidgetAction::VpnSwitchNow,
                });
            }

            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Vpn);
            return;
        }

        // Media page: Album artwork + source badge + metadata + controls
        let art_rect = RectF {
            x: art_x,
            y: art_y,
            w: art_sz,
            h: art_sz,
        };
        let art_hov = self.media.has_session && art_rect.contains(self.mouse_x, self.mouse_y);
        if let Some(ref art) = self.art {
            r.draw_art_cover(art, art_x, art_y, art_sz, art_sz, art_r);
            r.draw_rounded_rect(
                art_x,
                art_y,
                art_sz,
                art_sz,
                art_r,
                if art_hov { 1.5 } else { 1.0 },
                if art_hov {
                    accent.with_alpha(0.75)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.28)
                },
            );
        } else {
            r.draw_glass_pill_btn(art_x, art_y, art_sz, art_sz, art_r, art_hov, false, accent);
            draw_music_icon(r, art_x + art_sz * 0.5, art_y + art_sz * 0.5, 13.0 * s, accent);
        }
        if self.media.has_session {
            self.widgets.push(HitItem {
                rect: art_rect,
                action: WidgetAction::ActivateMediaSource,
            });
        }

        // Metadata column
        let meta_x = art_x + art_sz + 13.0;
        let meta_w = (cw - pad_x - pad_r - art_sz - 13.0).max(120.0);

        let source_txt = if self.media.has_session {
            if self.media.app_name.is_empty() {
                tr.source_media.to_string()
            } else {
                self.media.app_name.to_uppercase()
            }
        } else {
            tr.source_fallback.to_string()
        };
        let badge_sig = hash_measure_sig(&source_txt, family, 10.0 * fscale, 700);
        let badge_txt_w = if self.np_badge_w_sig == badge_sig {
            self.np_badge_w
        } else {
            let w = r
                .measure_text_width(&source_txt, family, 10.0 * fscale, 700)
                .ceil();
            self.np_badge_w_sig = badge_sig;
            self.np_badge_w = w;
            w
        };
        let badge_w = (badge_txt_w + 18.0).clamp(48.0, 156.0);
        let badge_h = 19.0;
        let badge_rect = RectF {
            x: meta_x,
            y: art_y,
            w: badge_w,
            h: badge_h,
        };
        let badge_hov = badge_rect.contains(self.mouse_x, self.mouse_y);
        let badge_active = !self.media.has_session && self.media_launcher_open;
        r.draw_glass_pill_btn(
            meta_x,
            art_y,
            badge_w,
            badge_h,
            badge_h * 0.5,
            badge_hov,
            badge_active,
            accent,
        );
        r.draw_text(
            &source_txt,
            meta_x,
            art_y,
            badge_w,
            badge_h,
            family,
            10.0 * fscale,
            700,
            accent,
            TextAlign::Center,
            crisp,
        );
        if self.media.has_session {
            self.media_launcher_open = false;
            self.widgets.push(HitItem {
                rect: badge_rect,
                action: WidgetAction::ActivateMediaSource,
            });
            if self.media.raw_app_id.starts_with("bridge:") {
                let close_rect = RectF {
                    x: meta_x + badge_w + 6.0,
                    y: art_y,
                    w: badge_h,
                    h: badge_h,
                };
                let close_hov = close_rect.contains(self.mouse_x, self.mouse_y);
                let close_cx = close_rect.x + badge_h * 0.5;
                let close_cy = close_rect.y + badge_h * 0.5;
                r.draw_glass_circle_btn(
                    close_cx,
                    close_cy,
                    badge_h * 0.5,
                    close_hov,
                    false,
                    false,
                    Rgba::u8(248, 113, 113, 1.0),
                );
                let x_col = if close_hov {
                    Rgba::u8(252, 165, 165, 1.0)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.78)
                };
                r.draw_line(close_cx - 3.3, close_cy - 3.3, close_cx + 3.3, close_cy + 3.3, 1.5, x_col);
                r.draw_line(close_cx + 3.3, close_cy - 3.3, close_cx - 3.3, close_cy + 3.3, 1.5, x_col);
                self.widgets.push(HitItem {
                    rect: close_rect,
                    action: WidgetAction::CloseMediaTab,
                });
            }
        } else {
            self.widgets.push(HitItem {
                rect: badge_rect,
                action: WidgetAction::ToggleMediaLauncher,
            });
        }

        let title = if self.media.has_session {
            if self.media.title.is_empty() {
                tr.now_playing
            } else {
                &self.media.title
            }
        } else {
            tr.ready_title
        };
        let artist = if self.media.has_session {
            if !self.media.artist.is_empty() {
                self.media.artist.as_str()
            } else if !self.media.album.is_empty() {
                self.media.album.as_str()
            } else {
                tr.playing_windows
            }
        } else {
            tr.ready_sub
        };

        // Ping-pong horizontal marquee for long song titles & artists so NOTHING EVER gets truncated with "..."!
        let title_avail_w = (meta_w - 128.0).max(70.0);
        let title_sz = 14.2 * fscale;
        let title_sig = hash_measure_sig(title, family, title_sz, 700);
        let title_w = if self.np_title_w_sig == title_sig {
            self.np_title_w
        } else {
            let w = r.measure_text_width(title, family, title_sz, 700).ceil();
            self.np_title_w_sig = title_sig;
            self.np_title_w = w;
            w
        };
        let title_overflow = (title_w - title_avail_w + 8.0).max(0.0);
        r.push_rect_clip(meta_x, art_y + 21.0, title_avail_w, 23.0);
        if title_overflow > 0.5 {
            let off = ping_pong_offset(self.title_marquee_secs, title_overflow, 26.0 * s);
            r.draw_text(
                title,
                meta_x - off,
                art_y + 22.0,
                title_w + 24.0,
                21.0,
                family,
                title_sz,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
                crisp,
            );
        } else {
            r.draw_text(
                title,
                meta_x,
                art_y + 22.0,
                title_avail_w.max(title_w + 20.0),
                21.0,
                family,
                title_sz,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
                crisp,
            );
        }
        r.pop_rect_clip();

        let artist_sz = 11.8 * fscale;
        let artist_sig = hash_measure_sig(artist, family, artist_sz, base_w);
        let artist_w = if self.np_artist_w_sig == artist_sig {
            self.np_artist_w
        } else {
            let w = r.measure_text_width(artist, family, artist_sz, base_w).ceil();
            self.np_artist_w_sig = artist_sig;
            self.np_artist_w = w;
            w
        };
        let has_tab_switcher = self.media.has_session && self.media.playing_tab_count > 1;
        let tab_sw_w = if self.media.playing_tab_count >= 10 {
            56.0
        } else {
            50.0
        };
        let artist_avail_w = if has_tab_switcher {
            (meta_w - tab_sw_w - 10.0).max(60.0)
        } else {
            meta_w
        };
        let artist_overflow = (artist_w - artist_avail_w + 8.0).max(0.0);
        r.push_rect_clip(meta_x, art_y + 42.0, artist_avail_w, 19.0);
        if artist_overflow > 0.5 {
            let off = ping_pong_offset(self.title_marquee_secs, artist_overflow, 24.0 * s);
            r.draw_text(
                artist,
                meta_x - off,
                art_y + 43.0,
                artist_w + 24.0,
                17.0,
                family,
                artist_sz,
                base_w,
                Rgba::new(1.0, 1.0, 1.0, 0.74),
                TextAlign::Left,
                crisp,
            );
        } else {
            r.draw_text(
                artist,
                meta_x,
                art_y + 43.0,
                artist_avail_w.max(artist_w + 20.0),
                17.0,
                family,
                artist_sz,
                base_w,
                Rgba::new(1.0, 1.0, 1.0, 0.74),
                TextAlign::Left,
                crisp,
            );
        }
        r.pop_rect_clip();
        self.title_has_overflow = title_overflow > 0.5 || artist_overflow > 0.5;

        // Browser media tab switcher pill placed cleanly on the right beside title/artist
        if has_tab_switcher {
            let tab_sw_h = 22.0;
            let tab_rect = RectF {
                x: cx + cw - pad_r - tab_sw_w,
                y: art_y + 39.0,
                w: tab_sw_w,
                h: tab_sw_h,
            };
            let tab_hov = tab_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                tab_rect.x,
                tab_rect.y,
                tab_rect.w,
                tab_rect.h,
                tab_sw_h * 0.5,
                tab_hov,
                false,
                accent,
            );
            let tab_cy = tab_rect.y + tab_sw_h * 0.5;
            let ic_x = tab_rect.x + 8.0;
            let ic_y = tab_cy - 3.6;
            let ic_col = Rgba::new(accent.r, accent.g, accent.b, 0.95);
            r.draw_rounded_rect(
                ic_x + 2.2,
                ic_y - 1.8,
                7.2,
                6.2,
                1.6,
                1.1,
                Rgba::new(1.0, 1.0, 1.0, 0.45),
            );
            r.draw_rounded_rect(ic_x, ic_y, 7.6, 6.6, 1.6, 1.25, ic_col);
            let tab_txt = format!(
                "{}/{}",
                self.media.playing_tab_index + 1,
                self.media.playing_tab_count
            );
            r.draw_text(
                &tab_txt,
                tab_rect.x + 16.0,
                tab_rect.y,
                tab_rect.w - 18.0,
                tab_rect.h,
                family,
                10.5 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.96),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: tab_rect,
                action: WidgetAction::MediaTabSwitch,
            });
        }

        // Tight, balanced vertical rhythm + optional centered 3-line Liquid Glass Live Lyrics stage!
        let show_lyr = self.has_expanded_lyrics();
        let lyrics_extra_h = if show_lyr { 114.0 * s } else { 0.0 };
        if show_lyr {
            let stage_x = cx + pad_x;
            let stage_y = cy + 82.0 * s;
            let stage_w = (cw - pad_x - pad_r).max(80.0);
            let stage_h = 106.0 * s;
            let panel_tint = self.art.as_ref().map(|a| a.tint).unwrap_or(accent);
            r.draw_liquid_glass_panel(
                stage_x,
                stage_y,
                stage_w,
                stage_h,
                15.0 * s,
                panel_tint,
                self.config.specular_intensity,
            );

            let tx = stage_x + 12.0 * s;
            let tw = (stage_w - 24.0 * s).max(40.0);
            let cur_sz = 13.0 * fscale;
            let sub_sz = 11.0 * fscale;
            let lyr_align = self.lyric_text_align();

            let exp_sig = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.lyrics.track_key.hash(&mut h);
                self.lyric_line_idx.hash(&mut h);
                self.lyric_is_real.hash(&mut h);
                self.lyric_cur_text.hash(&mut h);
                (tw * 2.0).round().to_bits().hash(&mut h);
                (cur_sz * 10.0).round().to_bits().hash(&mut h);
                family.hash(&mut h);
                lyr_align.hash(&mut h);
                h.finish()
            };
            if self.exp_lyr_sig != exp_sig {
                self.exp_lyr_sig = exp_sig;
                let (prev2_txt, prev_txt, cur_txt, next_txt) = self.resolve_lyric_window();
                let prev2_s = prev2_txt.to_string();
                let prev_s = prev_txt.to_string();
                let cur_s = cur_txt.to_string();
                let next_s = next_txt.to_string();
                if !self.lyric_is_real {
                    let intro_title = if !self.lyric_cur_text.is_empty() {
                        self.lyric_cur_text.clone()
                    } else {
                        self.media.title.trim().to_string()
                    };
                    self.exp_lyr_intro =
                        wrap_lyric_to_block(r, &intro_title, tw, family, cur_sz, 700, lyr_align);
                    self.exp_lyr_prev2 = WrappedBlock::default();
                    self.exp_lyr_prev = WrappedBlock::default();
                    self.exp_lyr_cur = WrappedBlock::default();
                    self.exp_lyr_next = WrappedBlock::default();
                } else {
                    self.exp_lyr_intro = WrappedBlock::default();
                    self.exp_lyr_prev2 = wrap_lyric_to_block_with_layout(
                        r, &prev2_s, tw, family, cur_sz, 700, sub_sz, 500, lyr_align,
                    );
                    self.exp_lyr_prev = wrap_lyric_to_block_with_layout(
                        r, &prev_s, tw, family, cur_sz, 700, sub_sz, 500, lyr_align,
                    );
                    self.exp_lyr_cur =
                        wrap_lyric_to_block(r, &cur_s, tw, family, cur_sz, 700, lyr_align);
                    self.exp_lyr_next = wrap_lyric_to_block_with_layout(
                        r, &next_s, tw, family, cur_sz, 700, sub_sz, 500, lyr_align,
                    );
                }
            }

            let prev2_wraps = self.exp_lyr_prev2.lines.len() > 1;
            let prev_wraps = self.exp_lyr_prev.lines.len() > 1;
            let cur_wraps = self.exp_lyr_cur.lines.len() > 1;
            let next_wraps = self.exp_lyr_next.lines.len() > 1;

            let row_h = 16.5 * s;
            let sub_lh = (sub_sz * 1.26).max(13.5 * s);
            let cur_lh = (cur_sz * 1.26).max(15.0 * s);
            let prev2_h = if prev2_wraps { sub_lh * 2.0 } else { row_h };
            let prev_h = if prev_wraps { sub_lh * 2.0 } else { row_h };
            let active_h = if cur_wraps { cur_lh * 2.0 } else { 19.5 * s };
            let next_h = if next_wraps { sub_lh * 2.0 } else { row_h };
            let max_gap = ((stage_h - 10.0 * s - (prev_h + active_h + next_h)) * 0.5).max(5.5 * s);
            let exp_gap = (if prev_wraps || cur_wraps || next_wraps {
                9.5 * s
            } else {
                10.5 * s
            })
            .min(max_gap);
            let total_h = prev_h + active_h + next_h + exp_gap * 2.0;
            let top_y = stage_y + (stage_h - total_h) * 0.5;
            let prev_y = top_y;
            let active_y = prev_y + prev_h + exp_gap;
            let next_y = active_y + active_h + exp_gap;
            let t = self.lyric_anim.clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(3);
            let shift = row_h * (1.0 - ease);

            r.push_rect_clip(tx, stage_y + 2.0 * s, tw, (stage_h - 4.0 * s).max(1.0));
            if !self.lyric_is_real {
                draw_wrapped_block(
                    r,
                    &self.exp_lyr_intro,
                    tx,
                    stage_y + 6.0 * s,
                    tw,
                    (stage_h - 12.0 * s).max(20.0),
                    family,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.92),
                    lyr_align,
                    crisp,
                );
            } else {
                if t < 0.999 && !self.exp_lyr_prev2.lines.is_empty() {
                    let a = 0.36 * (1.0 - ease);
                    if a > 0.02 {
                        draw_wrapped_block(
                            r,
                            &self.exp_lyr_prev2,
                            tx,
                            prev_y - prev2_h - exp_gap + shift,
                            tw,
                            prev2_h,
                            family,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                }
                if !self.exp_lyr_prev.lines.is_empty() {
                    let a = 0.38 + (0.96 - 0.38) * (1.0 - ease);
                    draw_wrapped_block(
                        r,
                        &self.exp_lyr_prev,
                        tx,
                        prev_y + shift,
                        tw,
                        prev_h,
                        family,
                        500,
                        Rgba::new(1.0, 1.0, 1.0, a),
                        lyr_align,
                        crisp,
                    );
                }
                if !self.exp_lyr_cur.lines.is_empty() {
                    let a = 0.44 + (0.98 - 0.44) * ease;
                    draw_wrapped_block(
                        r,
                        &self.exp_lyr_cur,
                        tx,
                        active_y + shift,
                        tw,
                        active_h,
                        family,
                        700,
                        Rgba::new(1.0, 1.0, 1.0, a),
                        lyr_align,
                        crisp,
                    );
                }
                if !self.exp_lyr_next.lines.is_empty() {
                    let a = 0.44 * ease;
                    if a > 0.02 {
                        draw_wrapped_block(
                            r,
                            &self.exp_lyr_next,
                            tx,
                            next_y + shift,
                            tw,
                            next_h,
                            family,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                }
            }
            r.pop_rect_clip();

            let stage_rect = RectF {
                x: stage_x,
                y: stage_y,
                w: stage_w,
                h: stage_h,
            };
            self.lyrics_stage_rect = Some(stage_rect);
            let song_off = self.current_song_offset();
            let stage_hov = stage_rect.contains(self.mouse_x, self.mouse_y);

            // Tap-to-Sync: clicking the previous or next lyric row snaps per-song offset in 1 click!
            if self.lyric_is_real && stage_hov {
                let (prev_idx, next_idx) = self.resolve_lyric_neighbor_indices();
                let toolbar_y_lim = stage_y + 24.0;
                if let Some(pidx) = prev_idx {
                    if !self.exp_lyr_prev.lines.is_empty() {
                        let pr = RectF {
                            x: tx,
                            y: prev_y.max(stage_y + 2.0 * s),
                            w: tw,
                            h: prev_h,
                        };
                        if pr.contains(self.mouse_x, self.mouse_y) && self.mouse_y >= toolbar_y_lim
                        {
                            r.fill_rounded_rect(
                                pr.x - 4.0,
                                pr.y - 1.0,
                                pr.w + 8.0,
                                pr.h + 2.0,
                                6.0,
                                Rgba::new(1.0, 1.0, 1.0, 0.08),
                            );
                        }
                        self.widgets.push(HitItem {
                            rect: pr,
                            action: WidgetAction::SyncToLyricLine(pidx),
                        });
                    }
                }
                if let Some(nidx) = next_idx {
                    if !self.exp_lyr_next.lines.is_empty() {
                        let nr = RectF {
                            x: tx,
                            y: next_y,
                            w: tw,
                            h: next_h.min((stage_y + stage_h - next_y - 2.0 * s).max(12.0)),
                        };
                        if nr.contains(self.mouse_x, self.mouse_y) {
                            r.fill_rounded_rect(
                                nr.x - 4.0,
                                nr.y - 1.0,
                                nr.w + 8.0,
                                nr.h + 2.0,
                                6.0,
                                Rgba::new(1.0, 1.0, 1.0, 0.08),
                            );
                        }
                        self.widgets.push(HitItem {
                            rect: nr,
                            action: WidgetAction::SyncToLyricLine(nidx),
                        });
                    }
                }
            }

            // Per-song quick lyric sync nudge pill: invisible unless hovering the lyrics box
            // (or showing a tiny saved offset / uncertain sync badge when idle!)
            if stage_hov {
                let bh = 18.0;
                let by = stage_y + 5.0;
                let m2_rect = RectF {
                    x: stage_x + stage_w - 134.0,
                    y: by,
                    w: 22.0,
                    h: bh,
                };
                let minus_rect = RectF {
                    x: stage_x + stage_w - 110.0,
                    y: by,
                    w: 20.0,
                    h: bh,
                };
                let val_rect = RectF {
                    x: stage_x + stage_w - 88.0,
                    y: by,
                    w: 38.0,
                    h: bh,
                };
                let plus_rect = RectF {
                    x: stage_x + stage_w - 48.0,
                    y: by,
                    w: 20.0,
                    h: bh,
                };
                let p2_rect = RectF {
                    x: stage_x + stage_w - 26.0,
                    y: by,
                    w: 22.0,
                    h: bh,
                };
                let m2_hov = m2_rect.contains(self.mouse_x, self.mouse_y);
                let m_hov = minus_rect.contains(self.mouse_x, self.mouse_y);
                let v_hov = val_rect.contains(self.mouse_x, self.mouse_y);
                let p_hov = plus_rect.contains(self.mouse_x, self.mouse_y);
                let p2_hov = p2_rect.contains(self.mouse_x, self.mouse_y);

                r.draw_glass_pill_btn(
                    m2_rect.x,
                    m2_rect.y,
                    m2_rect.w,
                    m2_rect.h,
                    9.0,
                    m2_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    "-2",
                    m2_rect.x,
                    m2_rect.y,
                    m2_rect.w,
                    m2_rect.h,
                    family,
                    9.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.90),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: m2_rect,
                    action: WidgetAction::NudgeSongLyricOffset(-2.0),
                });

                r.draw_glass_pill_btn(
                    minus_rect.x,
                    minus_rect.y,
                    minus_rect.w,
                    minus_rect.h,
                    9.0,
                    m_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    "-",
                    minus_rect.x,
                    minus_rect.y,
                    minus_rect.w,
                    minus_rect.h,
                    family,
                    11.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.95),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: minus_rect,
                    action: WidgetAction::NudgeSongLyricOffset(-0.5),
                });

                r.draw_glass_pill_btn(
                    val_rect.x,
                    val_rect.y,
                    val_rect.w,
                    val_rect.h,
                    9.0,
                    v_hov,
                    song_off.abs() >= 0.05,
                    accent,
                );
                let off_lbl = if song_off.abs() < 0.05 {
                    "0s".to_string()
                } else {
                    format!("{song_off:+.1}s")
                };
                r.draw_text(
                    &off_lbl,
                    val_rect.x,
                    val_rect.y,
                    val_rect.w,
                    val_rect.h,
                    family,
                    9.5 * fscale,
                    700,
                    if song_off.abs() >= 0.05 {
                        accent
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.82)
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: val_rect,
                    action: WidgetAction::ResetSongLyricOffset,
                });

                r.draw_glass_pill_btn(
                    plus_rect.x,
                    plus_rect.y,
                    plus_rect.w,
                    plus_rect.h,
                    9.0,
                    p_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    "+",
                    plus_rect.x,
                    plus_rect.y,
                    plus_rect.w,
                    plus_rect.h,
                    family,
                    11.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.95),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: plus_rect,
                    action: WidgetAction::NudgeSongLyricOffset(0.5),
                });

                r.draw_glass_pill_btn(
                    p2_rect.x,
                    p2_rect.y,
                    p2_rect.w,
                    p2_rect.h,
                    9.0,
                    p2_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    "+2",
                    p2_rect.x,
                    p2_rect.y,
                    p2_rect.w,
                    p2_rect.h,
                    family,
                    9.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.90),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: p2_rect,
                    action: WidgetAction::NudgeSongLyricOffset(2.0),
                });
            } else if song_off.abs() >= 0.05 {
                let tag_rect = RectF {
                    x: stage_x + stage_w - 44.0,
                    y: stage_y + 5.0,
                    w: 38.0,
                    h: 16.0,
                };
                r.fill_rounded_rect(
                    tag_rect.x,
                    tag_rect.y,
                    tag_rect.w,
                    tag_rect.h,
                    8.0,
                    Rgba::new(1.0, 1.0, 1.0, 0.12),
                );
                r.draw_text(
                    &format!("{song_off:+.1}s"),
                    tag_rect.x,
                    tag_rect.y,
                    tag_rect.w,
                    tag_rect.h,
                    family,
                    9.0 * fscale,
                    700,
                    accent.with_alpha(0.90),
                    TextAlign::Center,
                    crisp,
                );
            } else if self.lyrics.confidence == SyncConfidence::Uncertain {
                let tag_rect = RectF {
                    x: stage_x + stage_w - 48.0,
                    y: stage_y + 5.0,
                    w: 42.0,
                    h: 16.0,
                };
                r.fill_rounded_rect(
                    tag_rect.x,
                    tag_rect.y,
                    tag_rect.w,
                    tag_rect.h,
                    8.0,
                    Rgba::new(0.96, 0.68, 0.18, 0.18),
                );
                r.draw_text(
                    "~sync",
                    tag_rect.x,
                    tag_rect.y,
                    tag_rect.w,
                    tag_rect.h,
                    family,
                    8.5 * fscale,
                    700,
                    Rgba::new(0.99, 0.78, 0.32, 0.92),
                    TextAlign::Center,
                    crisp,
                );
            }
        }

        let media_base_h =
            ((164.0 + if show_lyr { 114.0 } else { 0.0 }) * self.config.scale.clamp(0.85, 1.25))
                .min(ch);
        let seek_y = cy + 86.0 * s + lyrics_extra_h;
        let eff_dur = if self.media.duration_secs > 0.0 {
            self.media.duration_secs
        } else if self.has_expanded_lyrics() {
            self.lyrics.duration_secs.unwrap_or(0.0)
        } else {
            0.0
        };
        let mut pos_buf = [0u8; 16];
        let mut dur_buf = [0u8; 16];
        let pos_txt = format_duration_buf(self.display_pos_secs, &mut pos_buf);
        let dur_txt = format_duration_buf(eff_dur, &mut dur_buf);
        r.draw_text(
            pos_txt,
            cx + pad_x,
            seek_y,
            36.0,
            20.0,
            family,
            11.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.76),
            TextAlign::Left,
            crisp,
        );
        let track_rect = RectF {
            x: cx + pad_x + 42.0,
            y: seek_y,
            w: (cw - pad_x - pad_r - 84.0).max(40.0),
            h: 20.0,
        };
        let pct = if eff_dur > 0.0 {
            (self.display_pos_secs / eff_dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        if self.config.progress_style == "wavy" {
            draw_wavy_progress(
                r,
                track_rect,
                pct,
                self.media.is_playing && !self.config.reduce_motion,
                self.wavy_phase,
                accent,
            );
        } else {
            draw_slider(r, track_rect, pct, accent);
        }
        if self.media.has_session && eff_dur > 0.0 {
            self.widgets.push(HitItem {
                rect: track_rect,
                action: WidgetAction::DragSlider {
                    id: SliderId::Seek,
                    min: 0.0,
                    max: self.media.duration_secs as f32,
                },
            });
        }
        r.draw_text(
            dur_txt,
            cx + cw - pad_r - 36.0,
            seek_y,
            36.0,
            20.0,
            family,
            11.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.76),
            TextAlign::Right,
            crisp,
        );

        // Bottom controls row: Prev, Play/Pause, Next, Shuffle, Repeat, (Spotify Like), EQ, and inline volume
        let ctrl_y = cy + 131.0 * s + lyrics_extra_h;
        let prev_rect = RectF {
            x: cx + pad_x,
            y: ctrl_y - 15.0,
            w: 30.0,
            h: 30.0,
        };
        let play_rect = RectF {
            x: cx + pad_x + 36.0,
            y: ctrl_y - 17.0,
            w: 34.0,
            h: 34.0,
        };
        let next_rect = RectF {
            x: cx + pad_x + 76.0,
            y: ctrl_y - 15.0,
            w: 30.0,
            h: 30.0,
        };

        let prev_hov = prev_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            prev_rect.x + 15.0,
            ctrl_y,
            15.0,
            prev_hov,
            false,
            false,
            accent,
        );
        draw_skip_icon(r, prev_rect.x + 15.0, ctrl_y, false, Rgba::new(1.0, 1.0, 1.0, 0.96));
        self.widgets.push(HitItem {
            rect: prev_rect,
            action: WidgetAction::MediaPrev,
        });

        let play_hov = play_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            play_rect.x + 17.0,
            ctrl_y,
            if play_hov { 18.0 } else { 17.0 },
            play_hov,
            false,
            true,
            accent,
        );
        draw_play_pause_icon(
            r,
            play_rect.x + 17.0,
            ctrl_y,
            self.media.is_playing,
            Rgba::new(1.0, 1.0, 1.0, 0.98),
        );
        self.widgets.push(HitItem {
            rect: play_rect,
            action: WidgetAction::MediaToggle,
        });

        let next_hov = next_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            next_rect.x + 15.0,
            ctrl_y,
            15.0,
            next_hov,
            false,
            false,
            accent,
        );
        draw_skip_icon(r, next_rect.x + 15.0, ctrl_y, true, Rgba::new(1.0, 1.0, 1.0, 0.96));
        self.widgets.push(HitItem {
            rect: next_rect,
            action: WidgetAction::MediaNext,
        });

        // Shuffle, Repeat & Like controls (gated by SMTC Controls / UIA / Browser Bridge capability)
        let mut next_btn_x = cx + pad_x + 112.0;
        if self.media.can_shuffle {
            let shuf_rect = RectF {
                x: next_btn_x,
                y: ctrl_y - 13.5,
                w: 27.0,
                h: 27.0,
            };
            let shuf_active = self.shuffle_local.unwrap_or(self.media.shuffle_active);
            let shuf_hov = shuf_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                shuf_rect.x + 13.5,
                ctrl_y,
                13.5,
                shuf_hov,
                shuf_active,
                false,
                accent,
            );
            draw_shuffle_icon(
                r,
                shuf_rect.x + 13.5,
                ctrl_y,
                if shuf_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.86)
                },
            );
            self.widgets.push(HitItem {
                rect: shuf_rect,
                action: WidgetAction::MediaShuffle,
            });
            next_btn_x += 32.0;
        }

        if self.media.can_repeat {
            let rep_rect = RectF {
                x: next_btn_x,
                y: ctrl_y - 13.5,
                w: 27.0,
                h: 27.0,
            };
            let rep_mode = self.repeat_local.unwrap_or(self.media.repeat_mode);
            let rep_active = rep_mode > 0;
            let rep_hov = rep_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                rep_rect.x + 13.5,
                ctrl_y,
                13.5,
                rep_hov,
                rep_active,
                false,
                accent,
            );
            draw_repeat_icon(
                r,
                rep_rect.x + 13.5,
                ctrl_y,
                rep_mode,
                if rep_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.86)
                },
            );
            self.widgets.push(HitItem {
                rect: rep_rect,
                action: WidgetAction::MediaRepeat,
            });
            next_btn_x += 32.0;
        }

        if self.media.can_like || (self.is_spotify_active() && self.spotify_connected) {
            let like_rect = RectF {
                x: next_btn_x,
                y: ctrl_y - 13.5,
                w: 27.0,
                h: 27.0,
            };
            let liked = self
                .spotify_liked_local
                .or(self.media.spotify_liked)
                .unwrap_or(false);
            let like_hov = like_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                like_rect.x + 13.5,
                ctrl_y,
                13.5,
                like_hov,
                liked,
                false,
                accent,
            );
            draw_heart_icon(
                r,
                like_rect.x + 13.5,
                ctrl_y,
                liked,
                if liked {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.88)
                },
            );
            self.widgets.push(HitItem {
                rect: like_rect,
                action: WidgetAction::MediaLike,
            });
            next_btn_x += 32.0;
        }

        // Inline Volume (Liquid Glass mute button)
        let vol_btn = RectF {
            x: cx + cw - pad_r - 122.0,
            y: ctrl_y - 13.5,
            w: 27.0,
            h: 27.0,
        };
        let viz_x = next_btn_x + 2.0;
        let has_switcher = self.media.session_count > 1;
        let sw_w = if self.media.session_count >= 10 {
            44.0
        } else {
            38.0
        };
        let sw_h = 22.0;
        let gap_total = vol_btn.x - next_btn_x;
        let show_viz = if has_switcher {
            gap_total >= sw_w + 28.0
        } else {
            vol_btn.x - viz_x >= 24.0
        };
        if show_viz {
            draw_visualizer_scaled(
                r,
                viz_x,
                ctrl_y,
                1.0,
                self.media.is_playing,
                self.eq_phase,
                &self.config.visualizer_style,
                &self.viz_smooth,
                self.spectrum_beat,
                accent,
            );
        }
        if has_switcher {
            let left_bound = if show_viz {
                viz_x + 20.0
            } else {
                next_btn_x + 2.0
            };
            let avail = (vol_btn.x - 4.0 - left_bound).max(sw_w);
            let sw_x = left_bound + ((avail - sw_w) * 0.5).max(0.0);
            let sw_rect = RectF {
                x: sw_x,
                y: ctrl_y - sw_h * 0.5,
                w: sw_w,
                h: sw_h,
            };
            let sw_hov = sw_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                sw_rect.x,
                sw_rect.y,
                sw_rect.w,
                sw_rect.h,
                sw_h * 0.5,
                sw_hov,
                false,
                accent,
            );
            let sw_txt = format!("{}/{}", self.media.session_index + 1, self.media.session_count);
            r.draw_text(
                &sw_txt,
                sw_rect.x,
                sw_rect.y,
                sw_rect.w,
                sw_rect.h,
                family,
                10.5 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.94),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: sw_rect,
                action: WidgetAction::MediaSwitch,
            });
        }
        let vol_hov = vol_btn.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            vol_btn.x + 13.5,
            ctrl_y,
            13.5,
            vol_hov,
            self.volume.muted,
            false,
            Rgba::u8(248, 113, 113, 1.0),
        );
        draw_volume_icon(
            r,
            vol_btn.x + 13.5,
            ctrl_y,
            self.volume.muted || self.volume.level == 0,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
        );
        self.widgets.push(HitItem {
            rect: vol_btn,
            action: WidgetAction::ToggleMute,
        });

        let vol_track = RectF {
            x: vol_btn.x + 32.0,
            y: ctrl_y - 10.0,
            w: 90.0,
            h: 20.0,
        };
        let vol_pct = if self.volume.muted {
            0.0
        } else {
            self.volume.level as f32 / 100.0
        };
        draw_slider(r, vol_track, vol_pct, accent);
        self.widgets.push(HitItem {
            rect: vol_track,
            action: WidgetAction::DragSlider {
                id: SliderId::Volume,
                min: 0.0,
                max: 100.0,
            },
        });

        // Inline expandable Audio Drawer: Output Device Switcher + Per-App Volume Mixer
        let picker_top = cy + media_base_h + 2.0;
        let picker_avail = (cy + ch - 10.0) - picker_top;
        if self.audio_picker_open && picker_avail > 28.0 {
            let picker_w = (cw - pad_x - pad_r).max(80.0);
            r.fill_rounded_rect(
                cx + pad_x,
                picker_top,
                picker_w,
                1.0,
                0.5,
                Rgba::new(1.0, 1.0, 1.0, 0.16),
            );

            // Segmented header tabs: [ Output ] [ App Mixer ] + compact refresh button
            let tab_y = picker_top + 5.0;
            let tab_h = 22.0;
            let out_tab_w = (r.measure_text_width(tr.audio_tab_output, family, 10.5 * fscale, 600)
                + 18.0)
                .clamp(68.0, 130.0);
            let out_tab_rect = RectF {
                x: cx + pad_x,
                y: tab_y,
                w: out_tab_w,
                h: tab_h,
            };
            let is_out_tab = self.audio_drawer_tab == AudioDrawerTab::Output;
            let out_hov = out_tab_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                out_tab_rect.x,
                out_tab_rect.y,
                out_tab_rect.w,
                out_tab_rect.h,
                11.0,
                out_hov,
                is_out_tab,
                accent,
            );
            r.draw_text(
                tr.audio_tab_output,
                out_tab_rect.x,
                out_tab_rect.y,
                out_tab_rect.w,
                out_tab_rect.h,
                family,
                10.5 * fscale,
                if is_out_tab { 700 } else { 600 },
                Rgba::new(1.0, 1.0, 1.0, if is_out_tab { 0.98 } else { 0.72 }),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: out_tab_rect,
                action: WidgetAction::SelectAudioDrawerTab(AudioDrawerTab::Output),
            });

            let mixer_label = if !self.app_audio_sessions.is_empty() {
                format!("{} ({})", tr.audio_tab_mixer, self.app_audio_sessions.len())
            } else {
                tr.audio_tab_mixer.to_string()
            };
            let mix_tab_w = (r.measure_text_width(&mixer_label, family, 10.5 * fscale, 600) + 18.0)
                .clamp(78.0, 164.0);
            let mix_tab_rect = RectF {
                x: out_tab_rect.x + out_tab_rect.w + 6.0,
                y: tab_y,
                w: mix_tab_w,
                h: tab_h,
            };
            let is_mix_tab = self.audio_drawer_tab == AudioDrawerTab::Mixer;
            let mix_hov = mix_tab_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                mix_tab_rect.x,
                mix_tab_rect.y,
                mix_tab_rect.w,
                mix_tab_rect.h,
                11.0,
                mix_hov,
                is_mix_tab,
                accent,
            );
            r.draw_text(
                &mixer_label,
                mix_tab_rect.x,
                mix_tab_rect.y,
                mix_tab_rect.w,
                mix_tab_rect.h,
                family,
                10.5 * fscale,
                if is_mix_tab { 700 } else { 600 },
                Rgba::new(1.0, 1.0, 1.0, if is_mix_tab { 0.98 } else { 0.72 }),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: mix_tab_rect,
                action: WidgetAction::SelectAudioDrawerTab(AudioDrawerTab::Mixer),
            });

            if is_mix_tab && SUPPORTS_APP_VOLUME {
                let ref_rect = RectF {
                    x: cx + pad_x + picker_w - 24.0,
                    y: tab_y + 1.0,
                    w: 24.0,
                    h: 20.0,
                };
                let ref_hov = ref_rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    ref_rect.x,
                    ref_rect.y,
                    ref_rect.w,
                    ref_rect.h,
                    10.0,
                    ref_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    "\u{21BB}",
                    ref_rect.x,
                    ref_rect.y - 0.5,
                    ref_rect.w,
                    ref_rect.h,
                    family,
                    11.5 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, if ref_hov { 0.98 } else { 0.76 }),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: ref_rect,
                    action: WidgetAction::RefreshAppAudioSessions,
                });
            }

            let list_y = picker_top + 32.0;
            let list_h = (cy + ch - 10.0 - list_y).max(1.0);
            let row_w = picker_w;

            if is_out_tab {
                let row_h = 30.0;
                let row_gap = 4.0;
                let total_h =
                    (self.audio_devices.len().max(1) as f32) * (row_h + row_gap) - row_gap;
                self.picker_max_scroll = (total_h - list_h).max(0.0);
                self.picker_scroll_y = self.picker_scroll_y.clamp(0.0, self.picker_max_scroll);

                r.push_rect_clip(cx + pad_x - 2.0, list_y, row_w + 4.0, list_h);
                if self.audio_devices.is_empty() {
                    r.draw_text(
                        tr.audio_no_devices,
                        cx + pad_x,
                        list_y,
                        row_w,
                        row_h,
                        family,
                        11.5 * fscale,
                        base_w,
                        Rgba::new(1.0, 1.0, 1.0, 0.62),
                        TextAlign::Center,
                        crisp,
                    );
                } else {
                    let mut ry = list_y - self.picker_scroll_y;
                    for i in 0..self.audio_devices.len() {
                        let row_rect = RectF {
                            x: cx + pad_x,
                            y: ry,
                            w: row_w,
                            h: row_h,
                        };
                        if row_rect.y + row_rect.h > list_y && row_rect.y < list_y + list_h {
                            let hov = row_rect.contains(self.mouse_x, self.mouse_y);
                            let is_def = self.audio_devices[i].is_default;
                            let is_hp = self.audio_devices[i].is_headphone;
                            r.draw_glass_pill_btn(
                                row_rect.x,
                                row_rect.y,
                                row_rect.w,
                                row_rect.h,
                                10.0,
                                hov,
                                is_def,
                                accent,
                            );
                            let icon_col = if is_def {
                                accent
                            } else {
                                Rgba::new(1.0, 1.0, 1.0, 0.80)
                            };
                            if is_hp {
                                draw_headphone_icon(
                                    r,
                                    row_rect.x + 15.0,
                                    row_rect.y + row_rect.h * 0.5,
                                    icon_col,
                                );
                            } else {
                                draw_speaker_output_icon(
                                    r,
                                    row_rect.x + 15.0,
                                    row_rect.y + row_rect.h * 0.5,
                                    icon_col,
                                );
                            }
                            r.draw_text(
                                &self.audio_devices[i].name,
                                row_rect.x + 30.0,
                                row_rect.y,
                                (row_rect.w - 56.0).max(40.0),
                                row_rect.h,
                                family,
                                11.5 * fscale,
                                if is_def { 600 } else { base_w },
                                Rgba::new(1.0, 1.0, 1.0, if is_def { 0.98 } else { 0.86 }),
                                TextAlign::Left,
                                crisp,
                            );
                            if is_def {
                                draw_check_icon(
                                    r,
                                    row_rect.x + row_rect.w - 15.0,
                                    row_rect.y + row_rect.h * 0.5,
                                    accent,
                                );
                            }
                            self.widgets.push(HitItem {
                                rect: row_rect,
                                action: WidgetAction::SelectAudioDevice(
                                    self.audio_devices[i].id.clone(),
                                ),
                            });
                        }
                        ry += row_h + row_gap;
                    }
                }
                r.pop_rect_clip();
            } else {
                // Per-App Volume Mixer tab
                let row_h = 34.0;
                let row_gap = 4.0;
                let total_h =
                    (self.app_audio_sessions.len().max(1) as f32) * (row_h + row_gap) - row_gap;
                self.picker_max_scroll = (total_h - list_h).max(0.0);
                self.picker_scroll_y = self.picker_scroll_y.clamp(0.0, self.picker_max_scroll);

                r.push_rect_clip(cx + pad_x - 2.0, list_y, row_w + 4.0, list_h);
                if !SUPPORTS_APP_VOLUME {
                    r.draw_text(
                        tr.audio_mixer_unsupported,
                        cx + pad_x,
                        list_y,
                        row_w,
                        row_h,
                        family,
                        11.0 * fscale,
                        base_w,
                        Rgba::new(1.0, 1.0, 1.0, 0.62),
                        TextAlign::Center,
                        crisp,
                    );
                } else if self.app_audio_sessions.is_empty() {
                    r.draw_text(
                        tr.audio_no_apps,
                        cx + pad_x,
                        list_y,
                        row_w,
                        row_h,
                        family,
                        11.5 * fscale,
                        base_w,
                        Rgba::new(1.0, 1.0, 1.0, 0.62),
                        TextAlign::Center,
                        crisp,
                    );
                } else {
                    let mut ry = list_y - self.picker_scroll_y;
                    let pct_w = 34.0;
                    let slider_w = (row_w * 0.30).clamp(84.0, 118.0);
                    let mute_d = 24.0;
                    for i in 0..self.app_audio_sessions.len() {
                        let row_rect = RectF {
                            x: cx + pad_x,
                            y: ry,
                            w: row_w,
                            h: row_h,
                        };
                        if row_rect.y + row_rect.h > list_y && row_rect.y < list_y + list_h {
                            let sess = &self.app_audio_sessions[i];
                            let row_cy = row_rect.y + row_rect.h * 0.5;
                            let row_hov = row_rect.contains(self.mouse_x, self.mouse_y);
                            r.draw_glass_pill_btn(
                                row_rect.x,
                                row_rect.y,
                                row_rect.w,
                                row_rect.h,
                                10.0,
                                row_hov,
                                false,
                                accent,
                            );

                            let mute_rect = RectF {
                                x: row_rect.x + 5.0,
                                y: row_cy - mute_d * 0.5,
                                w: mute_d,
                                h: mute_d,
                            };
                            let mute_hov = mute_rect.contains(self.mouse_x, self.mouse_y);
                            let is_muted = sess.muted || sess.volume == 0;
                            r.draw_glass_circle_btn(
                                mute_rect.x + mute_d * 0.5,
                                row_cy,
                                mute_d * 0.5,
                                mute_hov,
                                sess.muted,
                                false,
                                Rgba::u8(248, 113, 113, 1.0),
                            );
                            draw_volume_icon(
                                r,
                                mute_rect.x + mute_d * 0.5,
                                row_cy,
                                is_muted,
                                Rgba::new(1.0, 1.0, 1.0, if is_muted { 0.65 } else { 0.94 }),
                            );
                            self.widgets.push(HitItem {
                                rect: mute_rect,
                                action: WidgetAction::ToggleAppAudioMute(i),
                            });

                            let pct_x = row_rect.x + row_rect.w - pct_w - 6.0;
                            let slider_x = pct_x - slider_w - 6.0;
                            let name_x = if sess.is_active && !is_muted {
                                r.fill_circle(
                                    mute_rect.x + mute_d + 8.0,
                                    row_cy,
                                    2.6,
                                    Rgba::u8(52, 211, 153, 0.95),
                                );
                                mute_rect.x + mute_d + 15.0
                            } else {
                                mute_rect.x + mute_d + 8.0
                            };
                            let name_w = (slider_x - name_x - 8.0).max(40.0);
                            r.draw_text(
                                &sess.name,
                                name_x,
                                row_rect.y,
                                name_w,
                                row_rect.h,
                                family,
                                11.2 * fscale,
                                if sess.is_active { 600 } else { base_w },
                                Rgba::new(1.0, 1.0, 1.0, if is_muted { 0.55 } else { 0.94 }),
                                TextAlign::Left,
                                crisp,
                            );

                            let slider_rect = RectF {
                                x: slider_x,
                                y: row_cy - 10.0,
                                w: slider_w,
                                h: 20.0,
                            };
                            let eff_pct = if sess.muted {
                                0.0
                            } else {
                                (sess.volume as f32 / 100.0).clamp(0.0, 1.0)
                            };
                            let slider_col = if is_muted {
                                Rgba::new(1.0, 1.0, 1.0, 0.35)
                            } else {
                                accent
                            };
                            draw_slider(r, slider_rect, eff_pct, slider_col);
                            self.widgets.push(HitItem {
                                rect: slider_rect,
                                action: WidgetAction::DragSlider {
                                    id: SliderId::AppVolume(i),
                                    min: 0.0,
                                    max: 100.0,
                                },
                            });

                            let pct_txt = if sess.muted {
                                "0%".to_string()
                            } else {
                                format!("{}%", sess.volume)
                            };
                            r.draw_text(
                                &pct_txt,
                                pct_x,
                                row_rect.y,
                                pct_w,
                                row_rect.h,
                                family,
                                10.2 * fscale,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, if is_muted { 0.45 } else { 0.78 }),
                                TextAlign::Right,
                                crisp,
                            );
                        }
                        ry += row_h + row_gap;
                    }
                }
                r.pop_rect_clip();
            }
        } else if self.media_launcher_open && !self.media.has_session && picker_avail > 24.0 {
            let bar_w = (cw - pad_x - pad_r).max(80.0);
            r.fill_rounded_rect(
                cx + pad_x,
                picker_top,
                bar_w,
                1.0,
                0.5,
                Rgba::new(1.0, 1.0, 1.0, 0.16),
            );
            const SOURCES: [(&str, &str, Rgba); 5] = [
                ("YouTube", "https://www.youtube.com", Rgba::u8(255, 69, 58, 1.0)),
                ("YT Music", "https://music.youtube.com", Rgba::u8(255, 45, 85, 1.0)),
                ("Spotify", "https://open.spotify.com", Rgba::u8(29, 185, 84, 1.0)),
                ("SoundCloud", "https://soundcloud.com", Rgba::u8(255, 107, 0, 1.0)),
                ("Zing MP3", "https://zingmp3.vn", Rgba::u8(168, 85, 247, 1.0)),
            ];
            let gap = 5.0;
            let btn_h = 26.0;
            let btn_y = picker_top + 10.0;
            let n = SOURCES.len() as f32;
            let btn_w = ((bar_w - gap * (n - 1.0)) / n).max(48.0);
            for (idx, (label, url, dot_col)) in SOURCES.iter().enumerate() {
                let bx = cx + pad_x + (idx as f32) * (btn_w + gap);
                let rect = RectF {
                    x: bx,
                    y: btn_y,
                    w: btn_w,
                    h: btn_h,
                };
                let hov = rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    btn_h * 0.5,
                    hov,
                    false,
                    *dot_col,
                );
                r.fill_circle(rect.x + 9.0, rect.y + btn_h * 0.5, 3.0, *dot_col);
                r.draw_text(
                    label,
                    rect.x + 14.0,
                    rect.y,
                    (rect.w - 17.0).max(20.0),
                    rect.h,
                    family,
                    9.8 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, if hov { 1.0 } else { 0.90 }),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect,
                    action: WidgetAction::LaunchMediaUrl(url),
                });
            }
        }
        draw_page_dots(r, &mut self.widgets, ExpandedPanel::Media);
    }

    #[allow(clippy::too_many_arguments)]
    fn render_studio(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let pad = 16.0;
        let inner_x = cx + pad;
        let inner_w = cw - pad * 2.0;
        let lang = Lang::from_code(&self.config.language);
        let tr = i18n::tr(lang);

        // Top Row: Back + Title + [EN | VI | 中文] + Close X
        let back_rect = RectF {
            x: inner_x,
            y: cy + 14.0,
            w: 28.0,
            h: 28.0,
        };
        r.fill_circle(
            back_rect.x + 14.0,
            back_rect.y + 14.0,
            14.0,
            Rgba::new(
                1.0,
                1.0,
                1.0,
                if back_rect.contains(self.mouse_x, self.mouse_y) {
                    0.24
                } else {
                    0.12
                },
            ),
        );
        draw_back_icon(r, back_rect.x + 14.0, back_rect.y + 14.0, Rgba::new(1.0, 1.0, 1.0, 0.94));
        self.widgets.push(HitItem {
            rect: back_rect,
            action: WidgetAction::CloseStudio,
        });

        r.draw_text(
            tr.studio_title,
            inner_x + 36.0,
            cy + 14.0,
            inner_w - 190.0,
            28.0,
            family,
            13.5 * fscale,
            700,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );

        // Compact 1-click language switcher (EN | VI | 中文) in Studio header
        let lang_box_w = 114.0;
        let lang_box_h = 24.0;
        let lang_box_x = inner_x + inner_w - 28.0 - 8.0 - lang_box_w;
        let lang_box_y = cy + 16.0;
        r.fill_rounded_rect(
            lang_box_x,
            lang_box_y,
            lang_box_w,
            lang_box_h,
            12.0,
            Rgba::new(1.0, 1.0, 1.0, 0.10),
        );
        let lang_items = [("EN", "en", Lang::En), ("VI", "vi", Lang::Vi), ("中文", "zh", Lang::Zh)];
        let seg_w = (lang_box_w - 4.0) / 3.0;
        for (i, (lbl, code, l)) in lang_items.iter().enumerate() {
            let lr = RectF {
                x: lang_box_x + 2.0 + i as f32 * seg_w,
                y: lang_box_y + 2.0,
                w: seg_w,
                h: lang_box_h - 4.0,
            };
            let active = lang == *l;
            let hov = lr.contains(self.mouse_x, self.mouse_y);
            if active || hov {
                r.fill_rounded_rect(
                    lr.x,
                    lr.y,
                    lr.w,
                    lr.h,
                    10.0,
                    if active {
                        Rgba::new(1.0, 1.0, 1.0, 0.24)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.14)
                    },
                );
            }
            r.draw_text(
                lbl,
                lr.x,
                lr.y,
                lr.w,
                lr.h,
                family,
                10.5 * fscale,
                if active { 700 } else { 600 },
                if active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.78)
                },
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: lr,
                action: WidgetAction::SetLanguage(code),
            });
        }

        let close_rect = RectF {
            x: inner_x + inner_w - 28.0,
            y: cy + 14.0,
            w: 28.0,
            h: 28.0,
        };
        r.fill_circle(
            close_rect.x + 14.0,
            close_rect.y + 14.0,
            14.0,
            Rgba::new(
                1.0,
                1.0,
                1.0,
                if close_rect.contains(self.mouse_x, self.mouse_y) {
                    0.24
                } else {
                    0.12
                },
            ),
        );
        draw_close_icon(
            r,
            close_rect.x + 14.0,
            close_rect.y + 14.0,
            Rgba::new(1.0, 1.0, 1.0, 0.94),
        );
        self.widgets.push(HitItem {
            rect: close_rect,
            action: WidgetAction::CollapseAll,
        });

        // Row 2: 3 Clean Tabs (Engine / Glass / Island)
        let nav_y = cy + 50.0;
        let nav_h = 30.0;
        r.fill_rounded_rect(inner_x, nav_y, inner_w, nav_h, 15.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
        let tabs = [
            (StudioTab::Engine, tr.tab_engine),
            (StudioTab::Glass, tr.tab_glass),
            (StudioTab::Island, tr.tab_island),
        ];
        let tab_w = (inner_w - 8.0) / 3.0;
        for (i, (tab, label)) in tabs.iter().enumerate() {
            let tr = RectF {
                x: inner_x + 4.0 + i as f32 * tab_w,
                y: nav_y + 3.0,
                w: tab_w - 2.0,
                h: nav_h - 6.0,
            };
            let active = self.studio_tab == *tab;
            let hov = tr.contains(self.mouse_x, self.mouse_y);
            if active || hov {
                r.fill_rounded_rect(
                    tr.x,
                    tr.y,
                    tr.w,
                    tr.h,
                    12.0,
                    Rgba::new(1.0, 1.0, 1.0, if active { 0.24 } else { 0.10 }),
                );
            }
            r.draw_text(
                label,
                tr.x,
                tr.y,
                tr.w,
                tr.h,
                family,
                12.0 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, if active { 1.0 } else { 0.76 }),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: tr,
                action: WidgetAction::SelectTab(*tab),
            });
        }

        // Scrollable content viewport
        let view_y = nav_y + nav_h + 10.0;
        let view_h = (cy + ch - view_y - 12.0).max(60.0);
        r.push_rect_clip(inner_x, view_y, inner_w, view_h);

        let mut y = view_y - self.scroll_y;
        let start_y = y;
        let row_w = inner_w;

        match self.studio_tab {
            StudioTab::Engine => {
                // Target Refresh Rate (Hz)
                let det = self.hardware.detected_refresh_hz;
                let fps_sub = i18n::target_fps_sub(lang, self.config.target_fps, det);
                let fps_auto = self.config.target_fps == 0;
                y = self.draw_auto_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.target_fps_title,
                    &fps_sub,
                    tr.auto,
                    fps_auto,
                    WidgetAction::SetTargetFpsAuto,
                    FieldId::TargetFps,
                    "Hz",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // RAM Mode (1 clean row!)
                let mem_mode = self.config.memory_mode.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ram_mode_title,
                    tr.ram_mode_sub,
                    &[
                        (tr.ram_ultra, mem_mode == "ultra-low", WidgetAction::SetMemoryMode("ultra-low")),
                        (tr.ram_balanced, mem_mode == "balanced", WidgetAction::SetMemoryMode("balanced")),
                        (tr.ram_perf, mem_mode == "performance", WidgetAction::SetMemoryMode("performance")),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Animation Speed
                let anim_sub = i18n::anim_speed_sub(lang, self.config.animation_speed);
                let anim_val = self.config.animation_speed;
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.anim_speed_title,
                    &anim_sub,
                    SliderId::AnimSpeed,
                    anim_val,
                    0.3,
                    2.0,
                    FieldId::AnimSpeed,
                    "x",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // VSync & Motion pills
                let uncap = self.config.uncap_fps;
                let red = self.config.reduce_motion;
                let show_fps = self.config.show_fps_overlay;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.vsync_title,
                    tr.vsync_sub,
                    &[
                        (
                            if uncap { tr.pill_uncap } else { tr.pill_vsync },
                            uncap,
                            WidgetAction::ToggleUncap,
                        ),
                        (
                            if red { tr.pill_no_anim } else { tr.pill_smooth },
                            red,
                            WidgetAction::ToggleReduceMotion,
                        ),
                        (tr.pill_fps, show_fps, WidgetAction::ToggleShowFps),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Rendering Sharpness
                let sharp = self.config.font_sharpness.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_render_title,
                    tr.font_render_sub,
                    &[
                        (tr.sharp_crisp, sharp == "crisp", WidgetAction::SetFontSharpness("crisp")),
                        (tr.sharp_smooth, sharp == "smooth", WidgetAction::SetFontSharpness("smooth")),
                        (tr.sharp_native, sharp == "native", WidgetAction::SetFontSharpness("native")),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Family (2-row clean card: 4 presets on row 1 + editable font box on row 2)
                let cur_font = self.config.font_family.clone();
                y = self.draw_font_family_card(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_family_title,
                    tr.font_family_sub,
                    &cur_font,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Scale
                let fs_pct = (self.config.font_scale * 100.0).round();
                let fs_sub = i18n::font_scale_sub(lang, fs_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_scale_title,
                    &fs_sub,
                    SliderId::FontScale,
                    fs_pct,
                    85.0,
                    135.0,
                    FieldId::FontScale,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Weight
                let fw = self.config.font_weight as f32;
                let fw_sub = i18n::font_weight_sub(lang, self.config.font_weight);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_weight_title,
                    &fw_sub,
                    SliderId::FontWeight,
                    fw,
                    400.0,
                    700.0,
                    FieldId::FontWeight,
                    "",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );
            }

            StudioTab::Glass => {
                // 4 Glass Preset Cards
                let presets = [
                    ("liquid", tr.preset_liquid),
                    ("crystal", tr.preset_crystal),
                    ("frosted", tr.preset_frosted),
                    ("smoked", tr.preset_smoked),
                ];
                let pw = (row_w - 18.0) / 4.0;
                for (i, (id, lbl)) in presets.iter().enumerate() {
                    let pr = RectF {
                        x: inner_x + i as f32 * (pw + 6.0),
                        y,
                        w: pw,
                        h: 34.0,
                    };
                    let active = self.config.glass_preset == *id;
                    let hov = pr.contains(self.mouse_x, self.mouse_y);
                    r.fill_rounded_rect(
                        pr.x,
                        pr.y,
                        pr.w,
                        pr.h,
                        12.0,
                        if active {
                            Rgba::new(1.0, 1.0, 1.0, 0.24)
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, if hov { 0.16 } else { 0.08 })
                        },
                    );
                    r.draw_rounded_rect(
                        pr.x,
                        pr.y,
                        pr.w,
                        pr.h,
                        12.0,
                        1.0,
                        if active {
                            Rgba::new(1.0, 1.0, 1.0, 0.52)
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.16)
                        },
                    );
                    r.draw_text(
                        lbl,
                        pr.x,
                        pr.y,
                        pr.w,
                        pr.h,
                        family,
                        12.0 * fscale,
                        if active { 700 } else { 600 },
                        if active {
                            accent
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.90)
                        },
                        TextAlign::Center,
                        crisp,
                    );
                    if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                        self.widgets.push(HitItem {
                            rect: pr,
                            action: WidgetAction::SetGlassPreset(id),
                        });
                    }
                }
                y += 42.0;

                let op_pct = (self.config.glass_opacity * 100.0).round();
                let op_sub = i18n::glass_opacity_sub(lang, op_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.glass_opacity_title,
                    &op_sub,
                    SliderId::GlassOpacity,
                    op_pct,
                    20.0,
                    88.0,
                    FieldId::GlassOpacity,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sp_pct = (self.config.specular_intensity * 100.0).round();
                let sp_sub = i18n::specular_sub(lang, sp_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.specular_title,
                    &sp_sub,
                    SliderId::Specular,
                    sp_pct,
                    0.0,
                    100.0,
                    FieldId::Specular,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sh_pct = (self.config.shadow_intensity * 100.0).round();
                let sh_sub = i18n::shadow_sub(lang, sh_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.shadow_title,
                    &sh_sub,
                    SliderId::Shadow,
                    sh_pct,
                    0.0,
                    100.0,
                    FieldId::Shadow,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let amb = self.config.ambient_glow;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ambient_title,
                    tr.ambient_sub,
                    amb,
                    WidgetAction::ToggleAmbientGlow,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Accent Color Row
                let rh = 48.0;
                r.fill_rounded_rect(inner_x, y, row_w, rh, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
                r.draw_text(
                    tr.accent_title,
                    inner_x + 12.0,
                    y + 7.0,
                    180.0,
                    17.0,
                    family,
                    12.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
                r.draw_text(
                    tr.accent_sub,
                    inner_x + 12.0,
                    y + 24.0,
                    200.0,
                    16.0,
                    family,
                    11.0 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.65),
                    TextAlign::Left,
                    crisp,
                );
                let dots_start = inner_x + row_w - (ACCENT_PALETTE.len() as f32 * 26.0) - 8.0;
                for (i, hex) in ACCENT_PALETTE.iter().enumerate() {
                    let dr = RectF {
                        x: dots_start + i as f32 * 26.0,
                        y: y + 14.0,
                        w: 20.0,
                        h: 20.0,
                    };
                    let col = Rgba::from_hex(hex, 1.0);
                    let active = self.config.accent_color.eq_ignore_ascii_case(hex);
                    r.fill_circle(dr.x + 10.0, dr.y + 10.0, if active { 10.0 } else { 8.5 }, col);
                    if active {
                        r.draw_circle(
                            dr.x + 10.0,
                            dr.y + 10.0,
                            10.0,
                            2.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.95),
                        );
                    }
                    if dr.y + dr.h > view_y && dr.y < view_y + view_h {
                        self.widgets.push(HitItem {
                            rect: dr,
                            action: WidgetAction::SetAccent(hex),
                        });
                    }
                }
                y += rh + 8.0;

                // Island Shape: Floating Pill vs. Top-Edge Flush Notch
                let shape = self.config.island_shape.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.island_shape_title,
                    tr.island_shape_sub,
                    &[
                        (
                            tr.shape_pill,
                            shape != "notch",
                            WidgetAction::SetIslandShape("pill"),
                        ),
                        (
                            tr.shape_notch,
                            shape == "notch",
                            WidgetAction::SetIslandShape("notch"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Audio Visualizer: Live WASAPI 5-Band Bars | Beat Pulse Orb | Classic
                let viz = self.config.visualizer_style.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.viz_style_title,
                    tr.viz_style_sub,
                    &[
                        (
                            tr.viz_bars,
                            viz != "pulse" && viz != "classic",
                            WidgetAction::SetVisualizerStyle("bars"),
                        ),
                        (
                            tr.viz_pulse,
                            viz == "pulse",
                            WidgetAction::SetVisualizerStyle("pulse"),
                        ),
                        (
                            tr.viz_classic,
                            viz == "classic",
                            WidgetAction::SetVisualizerStyle("classic"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Progress Bar Style: Animated Wavy vs. Sleek Slim
                let prog = self.config.progress_style.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.progress_style_title,
                    tr.progress_style_sub,
                    &[
                        (
                            tr.prog_wavy,
                            prog != "slim",
                            WidgetAction::SetProgressStyle("wavy"),
                        ),
                        (
                            tr.prog_slim,
                            prog == "slim",
                            WidgetAction::SetProgressStyle("slim"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );
            }

            StudioTab::Island => {
                // Spotify Login (OAuth PKCE) — pinned at the very top of Island Behavior
                {
                    let card_h = 122.0;
                    if y + card_h > view_y && y < view_y + view_h {
                        r.fill_rounded_rect(
                            inner_x,
                            y,
                            row_w,
                            card_h,
                            14.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.08),
                        );
                        r.draw_rounded_rect(
                            inner_x,
                            y,
                            row_w,
                            card_h,
                            14.0,
                            1.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.14),
                        );
                        r.draw_text(
                            tr.spotify_auth_title,
                            inner_x + 12.0,
                            y + 7.0,
                            row_w - 110.0,
                            17.0,
                            family,
                            12.5 * fscale,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, 0.96),
                            TextAlign::Left,
                            crisp,
                        );
                        if self.spotify_connected {
                            let status_txt = format!("\u{25CF} {}", tr.spotify_connected);
                            r.draw_text(
                                &status_txt,
                                inner_x + row_w - 102.0,
                                y + 7.0,
                                90.0,
                                17.0,
                                family,
                                11.0 * fscale,
                                700,
                                accent,
                                TextAlign::Right,
                                crisp,
                            );
                        }
                        r.draw_text(
                            tr.spotify_step1,
                            inner_x + 12.0,
                            y + 26.0,
                            row_w - 24.0,
                            16.0,
                            family,
                            11.0 * fscale,
                            base_w,
                            Rgba::new(1.0, 1.0, 1.0, 0.72),
                            TextAlign::Left,
                            crisp,
                        );

                        // Redirect URI box + 1-click Copy URI button
                        let copy_w = 82.0;
                        let uri_w = (row_w - copy_w - 30.0).max(120.0);
                        let uri_y = y + 45.0;
                        r.fill_rounded_rect(
                            inner_x + 12.0,
                            uri_y,
                            uri_w,
                            22.0,
                            7.0,
                            Rgba::new(0.0, 0.0, 0.0, 0.24),
                        );
                        r.draw_text(
                            crate::spotify_auth::REDIRECT_URI,
                            inner_x + 19.0,
                            uri_y,
                            uri_w - 14.0,
                            22.0,
                            family,
                            11.0 * fscale,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, 0.86),
                            TextAlign::Left,
                            crisp,
                        );
                        let copy_rect = RectF {
                            x: inner_x + row_w - copy_w - 10.0,
                            y: uri_y,
                            w: copy_w,
                            h: 22.0,
                        };
                        let copied_active = self
                            .spotify_uri_copied_until
                            .is_some_and(|t| Instant::now() < t);
                        let copy_hov = copy_rect.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(
                            copy_rect.x,
                            copy_rect.y,
                            copy_rect.w,
                            copy_rect.h,
                            11.0,
                            copy_hov,
                            copied_active,
                            accent,
                        );
                        r.draw_text(
                            if copied_active {
                                tr.spotify_copied
                            } else {
                                tr.spotify_copy_uri
                            },
                            copy_rect.x,
                            copy_rect.y,
                            copy_rect.w,
                            copy_rect.h,
                            family,
                            11.0 * fscale,
                            600,
                            if copied_active {
                                accent
                            } else {
                                Rgba::new(1.0, 1.0, 1.0, 0.92)
                            },
                            TextAlign::Center,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: copy_rect,
                            action: WidgetAction::CopySpotifyUri,
                        });

                        // Step 2 + Client ID input + Connect/Disconnect
                        r.draw_text(
                            tr.spotify_step2,
                            inner_x + 12.0,
                            y + 71.0,
                            row_w - 24.0,
                            16.0,
                            family,
                            11.0 * fscale,
                            base_w,
                            Rgba::new(1.0, 1.0, 1.0, 0.72),
                            TextAlign::Left,
                            crisp,
                        );
                        let btn_w = 96.0;
                        let input_y = y + 90.0;
                        let btn_rect = RectF {
                            x: inner_x + row_w - btn_w - 10.0,
                            y: input_y,
                            w: btn_w,
                            h: 24.0,
                        };
                        let id_rect = RectF {
                            x: inner_x + 12.0,
                            y: input_y,
                            w: (row_w - btn_w - 30.0).max(120.0),
                            h: 24.0,
                        };
                        self.draw_field_box(
                            r,
                            id_rect,
                            FieldId::SpotifyClientId,
                            "",
                            view_y,
                            view_h,
                            accent,
                            family,
                            fscale,
                            crisp,
                        );
                        let btn_hov = btn_rect.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(
                            btn_rect.x,
                            btn_rect.y,
                            btn_rect.w,
                            btn_rect.h,
                            11.5,
                            btn_hov,
                            self.spotify_connected,
                            accent,
                        );
                        r.draw_text(
                            if self.spotify_connected {
                                tr.spotify_disconnect
                            } else {
                                tr.spotify_connect
                            },
                            btn_rect.x,
                            btn_rect.y,
                            btn_rect.w,
                            btn_rect.h,
                            family,
                            11.0 * fscale,
                            600,
                            if self.spotify_connected {
                                accent
                            } else {
                                Rgba::new(1.0, 1.0, 1.0, 0.94)
                            },
                            TextAlign::Center,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: btn_rect,
                            action: if self.spotify_connected {
                                WidgetAction::SpotifyDisconnect
                            } else {
                                WidgetAction::SpotifyConnect
                            },
                        });
                    }
                    y += card_h + 8.0;
                }

                // Expanded Pages Manager (enable/disable & reorder expanded Island panels)
                {
                    let ordered = self.ordered_expanded_panels();
                    let enabled_count = self.enabled_expanded_panels().len();
                    let is_default = self.is_default_expanded_panels();
                    let item_h = 30.0;
                    let item_gap = 5.0;
                    let list_h = ordered.len() as f32 * item_h
                        + (ordered.len().saturating_sub(1) as f32) * item_gap;
                    let card_h = 46.0 + list_h + 10.0;

                    if y + card_h > view_y && y < view_y + view_h {
                        r.fill_rounded_rect(
                            inner_x,
                            y,
                            row_w,
                            card_h,
                            14.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.08),
                        );
                        r.draw_rounded_rect(
                            inner_x,
                            y,
                            row_w,
                            card_h,
                            14.0,
                            1.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.14),
                        );
                        r.draw_text(
                            tr.expanded_pages_title,
                            inner_x + 12.0,
                            y + 7.0,
                            row_w - 86.0,
                            17.0,
                            family,
                            12.0 * fscale,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, 0.96),
                            TextAlign::Left,
                            crisp,
                        );
                        r.draw_text(
                            tr.expanded_pages_sub,
                            inner_x + 12.0,
                            y + 24.0,
                            row_w - 86.0,
                            15.0,
                            family,
                            10.6 * fscale,
                            base_w,
                            Rgba::new(1.0, 1.0, 1.0, 0.65),
                            TextAlign::Left,
                            crisp,
                        );

                        if !is_default {
                            let rst_w = (r.measure_text_width(
                                tr.reset_btn,
                                family,
                                10.2 * fscale,
                                600,
                            ) + 16.0)
                                .clamp(52.0, 78.0);
                            let rst_rect = RectF {
                                x: inner_x + row_w - rst_w - 10.0,
                                y: y + 10.0,
                                w: rst_w,
                                h: 22.0,
                            };
                            if rst_rect.y + rst_rect.h > view_y && rst_rect.y < view_y + view_h {
                                let rst_hov = rst_rect.contains(self.mouse_x, self.mouse_y);
                                r.draw_glass_pill_btn(
                                    rst_rect.x,
                                    rst_rect.y,
                                    rst_rect.w,
                                    rst_rect.h,
                                    11.0,
                                    rst_hov,
                                    false,
                                    accent,
                                );
                                r.draw_text(
                                    tr.reset_btn,
                                    rst_rect.x,
                                    rst_rect.y,
                                    rst_rect.w,
                                    rst_rect.h,
                                    family,
                                    10.2 * fscale,
                                    600,
                                    Rgba::new(1.0, 1.0, 1.0, 0.90),
                                    TextAlign::Center,
                                    crisp,
                                );
                                self.widgets.push(HitItem {
                                    rect: rst_rect,
                                    action: WidgetAction::ResetExpandedPanels,
                                });
                            }
                        }

                        let mut py = y + 46.0;
                        let mut active_rank = 0usize;
                        for (idx, panel) in ordered.iter().copied().enumerate() {
                            let enabled = self.is_expanded_panel_enabled(panel);
                            if enabled {
                                active_rank += 1;
                            }
                            let pr = RectF {
                                x: inner_x + 10.0,
                                y: py,
                                w: row_w - 20.0,
                                h: item_h,
                            };
                            if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                                r.fill_rounded_rect(
                                    pr.x,
                                    pr.y,
                                    pr.w,
                                    pr.h,
                                    9.5,
                                    Rgba::new(1.0, 1.0, 1.0, if enabled { 0.08 } else { 0.035 }),
                                );

                                let badge_txt = if enabled {
                                    active_rank.to_string()
                                } else {
                                    "\u{2022}".to_string()
                                };
                                r.draw_text(
                                    &badge_txt,
                                    pr.x + 6.0,
                                    pr.y,
                                    18.0,
                                    pr.h,
                                    family,
                                    10.5 * fscale,
                                    700,
                                    if enabled {
                                        accent
                                    } else {
                                        Rgba::new(1.0, 1.0, 1.0, 0.32)
                                    },
                                    TextAlign::Center,
                                    crisp,
                                );

                                r.draw_text(
                                    panel.label(tr),
                                    pr.x + 26.0,
                                    pr.y,
                                    (pr.w - 134.0).max(60.0),
                                    pr.h,
                                    family,
                                    11.4 * fscale,
                                    if enabled { 600 } else { base_w },
                                    Rgba::new(1.0, 1.0, 1.0, if enabled { 0.94 } else { 0.46 }),
                                    TextAlign::Left,
                                    crisp,
                                );

                                // Move Up & Move Down buttons
                                let btn_w = 24.0;
                                let btn_h = 22.0;
                                let btn_y = pr.y + (pr.h - btn_h) * 0.5;
                                let sw_x = pr.x + pr.w - 44.0;
                                let down_rect = RectF {
                                    x: sw_x - btn_w - 6.0,
                                    y: btn_y,
                                    w: btn_w,
                                    h: btn_h,
                                };
                                let up_rect = RectF {
                                    x: down_rect.x - btn_w - 4.0,
                                    y: btn_y,
                                    w: btn_w,
                                    h: btn_h,
                                };

                                let can_up = idx > 0;
                                let up_hov = can_up && up_rect.contains(self.mouse_x, self.mouse_y);
                                r.draw_glass_pill_btn(
                                    up_rect.x,
                                    up_rect.y,
                                    up_rect.w,
                                    up_rect.h,
                                    7.0,
                                    up_hov,
                                    false,
                                    accent,
                                );
                                r.draw_text(
                                    "\u{25B2}",
                                    up_rect.x,
                                    up_rect.y - 0.5,
                                    up_rect.w,
                                    up_rect.h,
                                    family,
                                    8.5 * fscale,
                                    700,
                                    Rgba::new(1.0, 1.0, 1.0, if can_up { 0.88 } else { 0.22 }),
                                    TextAlign::Center,
                                    crisp,
                                );
                                if can_up {
                                    self.widgets.push(HitItem {
                                        rect: up_rect,
                                        action: WidgetAction::MoveExpandedPanelUp(panel),
                                    });
                                }

                                let can_down = idx + 1 < ordered.len();
                                let dn_hov =
                                    can_down && down_rect.contains(self.mouse_x, self.mouse_y);
                                r.draw_glass_pill_btn(
                                    down_rect.x,
                                    down_rect.y,
                                    down_rect.w,
                                    down_rect.h,
                                    7.0,
                                    dn_hov,
                                    false,
                                    accent,
                                );
                                r.draw_text(
                                    "\u{25BC}",
                                    down_rect.x,
                                    down_rect.y + 0.5,
                                    down_rect.w,
                                    down_rect.h,
                                    family,
                                    8.5 * fscale,
                                    700,
                                    Rgba::new(1.0, 1.0, 1.0, if can_down { 0.88 } else { 0.22 }),
                                    TextAlign::Center,
                                    crisp,
                                );
                                if can_down {
                                    self.widgets.push(HitItem {
                                        rect: down_rect,
                                        action: WidgetAction::MoveExpandedPanelDown(panel),
                                    });
                                }

                                // Enable / Disable toggle switch
                                let sw = RectF {
                                    x: sw_x,
                                    y: pr.y + (pr.h - 22.0) * 0.5,
                                    w: 38.0,
                                    h: 22.0,
                                };
                                let locked_last = enabled && enabled_count <= 1;
                                r.fill_rounded_rect(
                                    sw.x,
                                    sw.y,
                                    sw.w,
                                    sw.h,
                                    11.0,
                                    if enabled {
                                        if locked_last {
                                            accent.with_alpha(0.52)
                                        } else {
                                            accent
                                        }
                                    } else {
                                        Rgba::new(1.0, 1.0, 1.0, 0.22)
                                    },
                                );
                                let knob_x = if enabled { sw.x + 27.0 } else { sw.x + 11.0 };
                                r.fill_circle(
                                    knob_x,
                                    sw.y + 11.0,
                                    8.5,
                                    Rgba::new(1.0, 1.0, 1.0, if locked_last { 0.72 } else { 0.98 }),
                                );
                                if !locked_last {
                                    self.widgets.push(HitItem {
                                        rect: sw,
                                        action: WidgetAction::ToggleExpandedPanel(panel),
                                    });
                                }
                            }
                            py += item_h + item_gap;
                        }
                    }
                    y += card_h + 8.0;
                }

                let pos = self.config.dock_position.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.align_title,
                    tr.align_sub,
                    &[
                        (
                            tr.align_taskbar,
                            pos == "taskbar-left",
                            WidgetAction::SetDockPosition("taskbar-left"),
                        ),
                        (
                            tr.align_center,
                            pos == "top-center",
                            WidgetAction::SetDockPosition("top-center"),
                        ),
                        (
                            tr.align_left,
                            pos == "top-left",
                            WidgetAction::SetDockPosition("top-left"),
                        ),
                        (
                            tr.align_right,
                            pos == "top-right",
                            WidgetAction::SetDockPosition("top-right"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let hover_open = self.config.hover_to_open;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.hover_open_title,
                    tr.hover_open_sub,
                    hover_open,
                    WidgetAction::ToggleHoverOpen,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if hover_open {
                    let hd = self.config.hover_open_delay_ms as f32;
                    let hd_sub = i18n::hover_delay_sub(lang, self.config.hover_open_delay_ms);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.hover_delay_title,
                        &hd_sub,
                        SliderId::HoverDelay,
                        hd,
                        0.0,
                        800.0,
                        FieldId::HoverDelay,
                        "ms",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let inst = self.config.instant_collapse;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.instant_collapse_title,
                    tr.instant_collapse_sub,
                    inst,
                    WidgetAction::ToggleInstantCollapse,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if !inst {
                    let ac = self.config.auto_collapse_ms as f32;
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.auto_collapse_title,
                        if self.config.auto_collapse_ms == 0 {
                            tr.auto_collapse_manual
                        } else {
                            tr.auto_collapse_sub
                        },
                        SliderId::AutoCollapse,
                        ac,
                        0.0,
                        6000.0,
                        FieldId::AutoCollapse,
                        "ms",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let sc_pct = (self.config.scale * 100.0).round();
                let sc_sub = i18n::island_scale_sub(lang, sc_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.scale_title,
                    &sc_sub,
                    SliderId::IslandScale,
                    sc_pct,
                    85.0,
                    125.0,
                    FieldId::IslandScale,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Live Synced Lyrics + optional Icon row
                let lyrics_on = self.config.show_lyrics;
                let lyrics_icon = self.config.lyrics_show_icon;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.lyrics_title,
                    tr.lyrics_sub,
                    &[
                        (tr.lyrics_icon, lyrics_icon, WidgetAction::ToggleLyricsIcon),
                        (
                            if lyrics_on { tr.clock_shown } else { tr.clock_hidden },
                            lyrics_on,
                            WidgetAction::ToggleLyrics,
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Web Browsing Mode: auto-ignore short social/feed videos
                let web_browse = self.config.web_browsing_mode;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.web_browse_title,
                    tr.web_browse_sub,
                    &[(
                        if web_browse {
                            tr.web_browse_on
                        } else {
                            tr.web_browse_off
                        },
                        web_browse,
                        WidgetAction::ToggleWebBrowsingMode,
                    )],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if lyrics_on {
                    let idle_lines = self.config.lyrics_idle_lines.clamp(1, 3);
                    let dyn_w = self.config.lyrics_dynamic_width;
                    y = self.draw_pills_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_style_title,
                        tr.lyrics_style_sub,
                        &[
                            ("1", idle_lines == 1, WidgetAction::SetLyricsIdleLines(1)),
                            ("2", idle_lines == 2, WidgetAction::SetLyricsIdleLines(2)),
                            ("3", idle_lines == 3, WidgetAction::SetLyricsIdleLines(3)),
                            (
                                if dyn_w {
                                    tr.lyrics_width_dyn
                                } else {
                                    tr.lyrics_width_fixed
                                },
                                dyn_w,
                                WidgetAction::ToggleLyricsDynamicWidth,
                            ),
                        ],
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    // 1-line transition style selector (ONLY shown & applied for 1-line mode; 2-3 lines use default!)
                    if idle_lines == 1 {
                        let lt = self.config.lyrics_transition.clone();
                        y = self.draw_pills_row(
                            r,
                            inner_x,
                            y,
                            row_w,
                            view_y,
                            view_h,
                            tr.lyrics_trans_title,
                            tr.lyrics_trans_sub,
                            &[
                                (
                                    tr.trans_fade,
                                    lt == "fade" || lt == "wipe",
                                    WidgetAction::SetLyricsTransition("fade"),
                                ),
                                (
                                    tr.trans_slide,
                                    lt == "slide",
                                    WidgetAction::SetLyricsTransition("slide"),
                                ),
                                (
                                    tr.trans_karaoke,
                                    lt == "karaoke",
                                    WidgetAction::SetLyricsTransition("karaoke"),
                                ),
                                (
                                    tr.trans_none,
                                    lt == "none",
                                    WidgetAction::SetLyricsTransition("none"),
                                ),
                            ],
                            accent,
                            family,
                            fscale,
                            base_w,
                            crisp,
                        );
                    }

                    // Lyric text alignment selector (Left | Center | Right)
                    let la = self.config.lyrics_align.clone();
                    y = self.draw_pills_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_align_title,
                        tr.lyrics_align_sub,
                        &[
                            (
                                tr.lyrics_align_left,
                                la == "left",
                                WidgetAction::SetLyricsAlign("left"),
                            ),
                            (
                                tr.lyrics_align_center,
                                la != "left" && la != "right",
                                WidgetAction::SetLyricsAlign("center"),
                            ),
                            (
                                tr.lyrics_align_right,
                                la == "right",
                                WidgetAction::SetLyricsAlign("right"),
                            ),
                        ],
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    // Lyric transition speed slider + exact numeric input
                    let lspd = self.config.lyrics_transition_speed.clamp(0.3, 2.5);
                    let lspd_sub = i18n::lyrics_speed_sub(lang, lspd);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_speed_title,
                        &lspd_sub,
                        SliderId::LyricsTransSpeed,
                        lspd,
                        0.3,
                        2.5,
                        FieldId::LyricsTransSpeed,
                        "x",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                    // Lyric sync offset fine-tuner (slider -5.0s .. +5.0s, direct input -60s .. +60s)
                    let loff = self.config.lyrics_offset_secs.clamp(-60.0, 60.0);
                    let loff_sub = i18n::lyrics_offset_sub(lang, loff);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_offset_title,
                        &loff_sub,
                        SliderId::LyricsOffset,
                        loff,
                        -5.0,
                        5.0,
                        FieldId::LyricsOffset,
                        "s",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    // Auto Wired vs. Bluetooth Lyrics Offset
                    let auto_bt = self.config.auto_bt_lyrics_offset;
                    y = self.draw_toggle_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_bt_auto_title,
                        tr.lyrics_bt_auto_sub,
                        auto_bt,
                        WidgetAction::ToggleAutoBtLyricsOffset,
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                    if auto_bt {
                        let btoff = self.config.lyrics_bt_offset_secs.clamp(-60.0, 60.0);
                        let btoff_sub = i18n::lyrics_offset_sub(lang, btoff);
                        y = self.draw_slider_num_row(
                            r,
                            inner_x,
                            y,
                            row_w,
                            view_y,
                            view_h,
                            tr.lyrics_bt_offset_title,
                            &btoff_sub,
                            SliderId::LyricsBtOffset,
                            btoff,
                            -5.0,
                            5.0,
                            FieldId::LyricsBtOffset,
                            "s",
                            accent,
                            family,
                            fscale,
                            base_w,
                            crisp,
                        );
                    }
                }

                // Clock + 24h row
                let show_clk = self.config.show_clock;
                let c24 = self.config.clock_24h;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.clock_title,
                    tr.clock_sub,
                    &[
                        (
                            if c24 { "24h" } else { "12h" },
                            c24,
                            WidgetAction::ToggleClock24h,
                        ),
                        (
                            if show_clk { tr.clock_shown } else { tr.clock_hidden },
                            show_clk,
                            WidgetAction::ToggleClock,
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sys_on = self.config.show_sys_stats;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.sys_stats_title,
                    tr.sys_stats_sub,
                    sys_on,
                    WidgetAction::ToggleSysStats,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let bat_on = self.config.show_battery;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.battery_title,
                    tr.battery_sub,
                    bat_on,
                    WidgetAction::ToggleBattery,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let priv_on = self.config.show_privacy_dots;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.privacy_dots_title,
                    tr.privacy_dots_sub,
                    priv_on,
                    WidgetAction::TogglePrivacyDots,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let notif_on = self.config.show_notifications;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.notif_title,
                    tr.notif_sub,
                    notif_on,
                    WidgetAction::ToggleNotifications,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if notif_on {
                    #[cfg(target_os = "windows")]
                    {
                        let hide_native = self.config.hide_native_notifications;
                        y = self.draw_toggle_row(
                            r,
                            inner_x,
                            y,
                            row_w,
                            view_y,
                            view_h,
                            tr.hide_native_notif_title,
                            tr.hide_native_notif_sub,
                            hide_native,
                            WidgetAction::ToggleHideNativeNotifications,
                            accent,
                            family,
                            fscale,
                            base_w,
                            crisp,
                        );
                    }

                    let secs = ((self.config.notif_duration_ms + 500) / 1000).clamp(2, 15);
                    let nd_sub = i18n::notif_duration_sub(lang, secs);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.notif_duration_title,
                        &nd_sub,
                        SliderId::NotifDuration,
                        secs as f32,
                        2.0,
                        15.0,
                        FieldId::NotifDuration,
                        "s",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let fs_hide = self.config.fullscreen_auto_hide;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.fullscreen_hide_title,
                    tr.fullscreen_hide_sub,
                    fs_hide,
                    WidgetAction::ToggleFullscreenHide,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let ctrl_pass = self.config.ctrl_click_through;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ctrl_pass_title,
                    tr.ctrl_pass_sub,
                    ctrl_pass,
                    WidgetAction::ToggleCtrlClickThrough,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let auto_hide_edge = self.config.auto_hide_edge;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.auto_hide_edge_title,
                    tr.auto_hide_edge_sub,
                    auto_hide_edge,
                    WidgetAction::ToggleAutoHideEdge,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let keep_expanded = self.config.keep_expanded;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.keep_expanded_title,
                    tr.keep_expanded_sub,
                    keep_expanded,
                    WidgetAction::ToggleKeepExpanded,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let magnetic_snap = self.config.magnetic_snap;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.magnetic_snap_title,
                    tr.magnetic_snap_sub,
                    magnetic_snap,
                    WidgetAction::ToggleMagneticSnap,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sys_huds = self.config.show_system_huds;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.sys_huds_title,
                    tr.sys_huds_sub,
                    sys_huds,
                    WidgetAction::ToggleSystemHuds,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                #[cfg(target_os = "windows")]
                {
                    let hide_vol_flyout = self.config.hide_native_volume_flyout;
                    y = self.draw_toggle_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.hide_native_vol_title,
                        tr.hide_native_vol_sub,
                        hide_vol_flyout,
                        WidgetAction::ToggleHideNativeVolumeFlyout,
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    let hide_bright_flyout = self.config.hide_native_brightness_flyout;
                    y = self.draw_toggle_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.hide_native_bright_title,
                        tr.hide_native_bright_sub,
                        hide_bright_flyout,
                        WidgetAction::ToggleHideNativeBrightnessFlyout,
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let ghost_on = self.config.ghost_mode;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ghost_mode_title,
                    tr.ghost_mode_sub,
                    ghost_on,
                    WidgetAction::ToggleGhostMode,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let startup_on = self.config.start_with_windows;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.startup_title,
                    tr.startup_sub,
                    startup_on,
                    WidgetAction::ToggleStartWithWindows,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Reset row
                let rrow_h = 46.0;
                r.fill_rounded_rect(inner_x, y, row_w, rrow_h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
                r.draw_text(
                    tr.reset_title,
                    inner_x + 12.0,
                    y + 7.0,
                    240.0,
                    17.0,
                    family,
                    12.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
                r.draw_text(
                    tr.reset_sub,
                    inner_x + 12.0,
                    y + 23.0,
                    280.0,
                    16.0,
                    family,
                    11.0 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.65),
                    TextAlign::Left,
                    crisp,
                );
                let reset_btn = RectF {
                    x: inner_x + row_w - 76.0,
                    y: y + 10.0,
                    w: 66.0,
                    h: 26.0,
                };
                let rhov = reset_btn.contains(self.mouse_x, self.mouse_y);
                r.fill_rounded_rect(
                    reset_btn.x,
                    reset_btn.y,
                    reset_btn.w,
                    reset_btn.h,
                    10.0,
                    Rgba::u8(248, 113, 113, if rhov { 0.34 } else { 0.22 }),
                );
                r.draw_text(
                    tr.reset_btn,
                    reset_btn.x,
                    reset_btn.y,
                    reset_btn.w,
                    reset_btn.h,
                    family,
                    11.5 * fscale,
                    700,
                    Rgba::u8(254, 202, 202, 1.0),
                    TextAlign::Center,
                    crisp,
                );
                if reset_btn.y + reset_btn.h > view_y && reset_btn.y < view_y + view_h {
                    self.widgets.push(HitItem {
                        rect: reset_btn,
                        action: WidgetAction::ResetConfig,
                    });
                }
                y += rrow_h + 6.0;
            }
        }

        let content_h = y - start_y;
        self.max_scroll = (content_h - view_h).max(0.0);
        if self.scroll_y > self.max_scroll {
            self.scroll_y = self.max_scroll;
        }

        r.pop_rect_clip();
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_auto_num_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        auto_label: &str,
        is_auto: bool,
        auto_action: WidgetAction,
        field: FieldId,
        unit: &str,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
        let auto_w = (r.measure_text_width(auto_label, family, 11.0 * fscale, 600) + 18.0).max(48.0);
        let right_reserved = 86.0 + auto_w + 18.0;
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            (w - right_reserved).max(120.0),
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            (w - right_reserved).max(120.0),
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let auto_btn = RectF {
            x: x + w - 86.0 - auto_w,
            y: y + 12.0,
            w: auto_w,
            h: 24.0,
        };
        let hov = auto_btn.contains(self.mouse_x, self.mouse_y);
        r.fill_rounded_rect(
            auto_btn.x,
            auto_btn.y,
            auto_btn.w,
            auto_btn.h,
            12.0,
            if is_auto {
                Rgba::new(1.0, 1.0, 1.0, 0.24)
            } else {
                Rgba::new(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.10 })
            },
        );
        if is_auto {
            r.draw_rounded_rect(
                auto_btn.x,
                auto_btn.y,
                auto_btn.w,
                auto_btn.h,
                12.0,
                1.0,
                Rgba::new(1.0, 1.0, 1.0, 0.48),
            );
        }
        r.draw_text(
            auto_label,
            auto_btn.x,
            auto_btn.y,
            auto_btn.w,
            auto_btn.h,
            family,
            11.0 * fscale,
            if is_auto { 700 } else { 600 },
            if is_auto {
                accent
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.80)
            },
            TextAlign::Center,
            crisp,
        );
        if auto_btn.y + auto_btn.h > view_y && auto_btn.y < view_y + view_h {
            self.widgets.push(HitItem {
                rect: auto_btn,
                action: auto_action,
            });
        }

        self.draw_field_box(
            r,
            RectF {
                x: x + w - 80.0,
                y: y + 11.0,
                w: 70.0,
                h: 26.0,
            },
            field,
            unit,
            view_y,
            view_h,
            accent,
            family,
            fscale,
            crisp,
        );

        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_pills_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        pills: &[(&str, bool, WidgetAction)],
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));

        // Measure total pills width first so they NEVER wrap!
        let mut widths = [0.0f32; 8];
        let mut total_pw = 0.0f32;
        for (i, (lbl, _, _)) in pills.iter().take(widths.len()).enumerate() {
            let pw = (r.measure_text_width(lbl, family, 11.0 * fscale, 600) + 18.0).max(40.0);
            widths[i] = pw;
            total_pw += pw;
        }
        total_pw += (pills.len().min(widths.len()).saturating_sub(1) as f32) * 5.0;

        let label_w = (w - total_pw - 26.0).max(110.0);
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            label_w,
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            label_w,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let mut px = x + w - 10.0 - total_pw;
        for (i, (lbl, active, act)) in pills.iter().enumerate() {
            let pw = widths[i];
            let pr = RectF {
                x: px,
                y: y + 12.0,
                w: pw,
                h: 24.0,
            };
            let hov = pr.contains(self.mouse_x, self.mouse_y);
            r.fill_rounded_rect(
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                12.0,
                if *active {
                    Rgba::new(1.0, 1.0, 1.0, 0.24)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.10 })
                },
            );
            if *active {
                r.draw_rounded_rect(
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    12.0,
                    1.0,
                    Rgba::new(1.0, 1.0, 1.0, 0.48),
                );
            }
            r.draw_text(
                lbl,
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                family,
                11.0 * fscale,
                if *active { 700 } else { 600 },
                if *active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.82)
                },
                TextAlign::Center,
                crisp,
            );
            if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                self.widgets.push(HitItem {
                    rect: pr,
                    action: act.clone(),
                });
            }
            px += pw + 5.0;
        }
        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_font_family_card(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        cur_font: &str,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));

        // 3 clean presets rendered in their own font: native Segoe Var + embedded Inter & Plus Jakarta Sans (SIL OFL)
        let presets = [
            ("Segoe Var", "Segoe UI Variable Text"),
            ("Inter", "Inter"),
            ("Jakarta", "Plus Jakarta Sans"),
        ];
        let mut widths = [0.0f32; 3];
        let mut total = 0.0f32;
        for (i, (lbl, font_id)) in presets.iter().enumerate() {
            widths[i] = (r.measure_text_width(lbl, font_id, 11.5 * fscale, 600) + 20.0).max(56.0);
            total += widths[i];
        }
        total += 10.0;

        let label_w = (w - total - 26.0).max(120.0);
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            label_w,
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            label_w,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let mut px = x + w - 10.0 - total;
        for (i, (lbl, font_id)) in presets.iter().enumerate() {
            let pr = RectF {
                x: px,
                y: y + 12.0,
                w: widths[i],
                h: 24.0,
            };
            let active = cur_font.eq_ignore_ascii_case(font_id);
            let hov = pr.contains(self.mouse_x, self.mouse_y);
            r.fill_rounded_rect(
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                12.0,
                if active {
                    Rgba::new(1.0, 1.0, 1.0, 0.24)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.10 })
                },
            );
            if active {
                r.draw_rounded_rect(
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    12.0,
                    1.0,
                    Rgba::new(1.0, 1.0, 1.0, 0.48),
                );
            }
            r.draw_text(
                lbl,
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                font_id,
                11.5 * fscale,
                if active { 700 } else { 600 },
                if active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.86)
                },
                TextAlign::Center,
                crisp,
            );
            if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                self.widgets.push(HitItem {
                    rect: pr,
                    action: WidgetAction::SetFontFamily(font_id),
                });
            }
            px += widths[i] + 5.0;
        }

        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_slider_num_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        slider_id: SliderId,
        val: f32,
        min: f32,
        max: f32,
        field: FieldId,
        unit: &str,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            w - 208.0,
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            w - 208.0,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let track = RectF {
            x: x + w - 194.0,
            y: y + 14.0,
            w: 106.0,
            h: 20.0,
        };
        let ratio = ((val - min) / (max - min).max(0.001)).clamp(0.0, 1.0);
        draw_slider(r, track, ratio, accent);
        if track.y + track.h > view_y && track.y < view_y + view_h {
            self.widgets.push(HitItem {
                rect: track,
                action: WidgetAction::DragSlider {
                    id: slider_id,
                    min,
                    max,
                },
            });
        }

        self.draw_field_box(
            r,
            RectF {
                x: x + w - 80.0,
                y: y + 11.0,
                w: 70.0,
                h: 26.0,
            },
            field,
            unit,
            view_y,
            view_h,
            accent,
            family,
            fscale,
            crisp,
        );

        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_toggle_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        on: bool,
        action: WidgetAction,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            w - 68.0,
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            w - 68.0,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let sw = RectF {
            x: x + w - 50.0,
            y: y + 13.0,
            w: 38.0,
            h: 22.0,
        };
        r.fill_rounded_rect(
            sw.x,
            sw.y,
            sw.w,
            sw.h,
            11.0,
            if on {
                accent
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.22)
            },
        );
        let knob_x = if on { sw.x + 27.0 } else { sw.x + 11.0 };
        r.fill_circle(knob_x, sw.y + 11.0, 8.5, Rgba::new(1.0, 1.0, 1.0, 0.98));

        if sw.y + sw.h > view_y && sw.y < view_y + view_h {
            self.widgets.push(HitItem { rect: sw, action });
        }
        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_field_box(
        &mut self,
        r: &mut NativeRenderer,
        rect: RectF,
        field: FieldId,
        unit: &str,
        view_y: f32,
        view_h: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        crisp: bool,
    ) {
        let focused = self.focused_field == Some(field);
        let hov = rect.contains(self.mouse_x, self.mouse_y);
        r.fill_rounded_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            8.0,
            if focused {
                accent.with_alpha(0.18)
            } else {
                Rgba::new(1.0, 1.0, 1.0, if hov { 0.16 } else { 0.11 })
            },
        );
        r.draw_rounded_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            8.0,
            1.0,
            if focused {
                accent.with_alpha(0.9)
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.22)
            },
        );

        let text = if focused {
            let blink = (SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                / 500)
                .is_multiple_of(2);
            if blink {
                format!("{}|", self.edit_buffer)
            } else {
                self.edit_buffer.clone()
            }
        } else {
            let val = self.read_field_text(field);
            if field == FieldId::SpotifyClientId && val.is_empty() {
                "Client ID".to_string()
            } else {
                val
            }
        };

        let unit_w = if unit.is_empty() { 0.0 } else { 20.0 };
        let align = if field == FieldId::SpotifyClientId {
            TextAlign::Left
        } else {
            TextAlign::Right
        };
        r.draw_text(
            &text,
            rect.x + 8.0,
            rect.y,
            (rect.w - 16.0 - unit_w).max(10.0),
            rect.h,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.98),
            align,
            crisp,
        );
        if !unit.is_empty() {
            r.draw_text(
                unit,
                rect.x + rect.w - unit_w - 6.0,
                rect.y,
                unit_w,
                rect.h,
                family,
                10.5 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.56),
                TextAlign::Right,
                crisp,
            );
        }

        if rect.y + rect.h > view_y && rect.y < view_y + view_h {
            self.widgets.push(HitItem {
                rect,
                action: WidgetAction::FocusField(field),
            });
        }
    }
}

fn draw_slider(r: &NativeRenderer, rect: RectF, ratio: f32, accent: Rgba) {
    let mid_y = rect.y + rect.h * 0.5;
    let rail_h = 5.0;
    r.fill_rounded_rect(
        rect.x,
        mid_y - rail_h * 0.5,
        rect.w,
        rail_h,
        2.5,
        Rgba::new(1.0, 1.0, 1.0, 0.22),
    );
    let fill_w = (rect.w * ratio.clamp(0.0, 1.0)).max(0.0);
    if fill_w > 1.0 {
        r.fill_rounded_rect(rect.x, mid_y - rail_h * 0.5, fill_w, rail_h, 2.5, accent);
    }
    let thumb_x = rect.x + fill_w;
    r.fill_circle(thumb_x, mid_y, 6.2, Rgba::new(1.0, 1.0, 1.0, 0.98));
}

fn draw_wavy_progress(
    r: &NativeRenderer,
    rect: RectF,
    ratio: f32,
    playing: bool,
    phase: f32,
    accent: Rgba,
) {
    let mid_y = rect.y + rect.h * 0.5;
    let rail_h = 4.4;
    let fill_w = (rect.w * ratio.clamp(0.0, 1.0)).max(0.0);
    // Unplayed flat rail on right
    let rem_x = rect.x + fill_w;
    let rem_w = (rect.w - fill_w).max(0.0);
    if rem_w > 1.0 {
        r.fill_rounded_rect(
            rem_x,
            mid_y - rail_h * 0.5,
            rem_w,
            rail_h,
            2.2,
            Rgba::new(1.0, 1.0, 1.0, 0.22),
        );
    }
    // Animated smooth sinusoidal squiggle along the played portion while playing; flattens when paused!
    if fill_w > 2.0 {
        if playing {
            let amp = 2.6f32;
            let freq = 0.28f32;
            let step = 3.0f32;
            let mut pts = [(0.0f32, 0.0f32); 180];
            let mut n = 0usize;
            let end_x = rect.x + fill_w;
            let mut x = rect.x;
            loop {
                let env = ((x - rect.x) / 8.0)
                    .min((end_x - x) / 8.0)
                    .clamp(0.0, 1.0);
                let py = mid_y + (x * freq - phase).sin() * amp * env;
                pts[n] = (x, py);
                n += 1;
                if x >= end_x || n >= pts.len() {
                    break;
                }
                x = (x + step).min(end_x);
            }
            r.draw_polyline(&pts[..n], 2.8, accent);
        } else {
            r.fill_rounded_rect(rect.x, mid_y - rail_h * 0.5, fill_w, rail_h, 2.2, accent);
        }
    }
    let thumb_x = rect.x + fill_w;
    r.fill_circle(thumb_x, mid_y, 5.8, Rgba::new(1.0, 1.0, 1.0, 0.98));
}

#[allow(clippy::too_many_arguments)]
fn draw_visualizer_scaled(
    r: &NativeRenderer,
    x: f32,
    mid_y: f32,
    scale: f32,
    playing: bool,
    phase: f32,
    style: &str,
    bars: &[f32; 4],
    beat: f32,
    accent: Rgba,
) {
    if style == "pulse" {
        let cx = x + 8.5 * scale;
        let energy = if playing {
            if beat > 0.015 {
                beat.clamp(0.0, 1.0)
            } else {
                (phase * 1.1).sin() * 0.35 + 0.5
            }
        } else {
            0.12
        };
        let outer = (5.0 + energy * 4.5) * scale;
        let core = (3.0 + energy * 2.2) * scale;
        r.fill_circle(cx, mid_y, outer, accent.with_alpha(0.24 + energy * 0.25));
        r.fill_circle(cx, mid_y, core, accent.with_alpha(if playing { 0.98 } else { 0.60 }));
        return;
    }
    // Centered Apple-style 4-bar waveform (tall, symmetric, zero 4<->5 bar jitter!)
    let max_h = 15.5 * scale;
    let bar_w = 2.4 * scale;
    let step = 4.5 * scale;
    for (i, &lvl) in bars.iter().enumerate() {
        let level = if playing {
            lvl.clamp(0.28, 1.0)
        } else {
            0.30
        };
        let bh = max_h * level;
        r.fill_rounded_rect(
            x + i as f32 * step,
            mid_y - bh * 0.5,
            bar_w,
            bh,
            bar_w * 0.5,
            accent.with_alpha(if playing { 0.96 } else { 0.65 }),
        );
    }
}

fn draw_lock_icon(r: &NativeRenderer, cx: f32, cy: f32, locked: bool, color: Rgba) {
    // Crisp padlock body
    r.fill_rounded_rect(cx - 4.6, cy - 0.6, 9.2, 6.6, 1.8, color);
    // Shackle arch (closed when locked, lifted slightly right when unlocked)
    let sh_y = if locked { cy - 0.6 } else { cy - 2.2 };
    r.draw_line(cx - 2.6, cy - 0.6, cx - 2.6, cy - 3.6, 1.45, color);
    r.draw_line(cx - 2.6, cy - 3.6, cx - 1.2, cy - 5.2, 1.45, color);
    r.draw_line(cx - 1.2, cy - 5.2, cx + 1.2, cy - 5.2, 1.45, color);
    r.draw_line(cx + 1.2, cy - 5.2, cx + 2.6, cy - 3.6, 1.45, color);
    r.draw_line(cx + 2.6, cy - 3.6, cx + 2.6, sh_y, 1.45, color);
}

fn draw_pin_icon(r: &NativeRenderer, cx: f32, cy: f32, pinned: bool, color: Rgba) {
    // Minimalist thumbtack / pushpin icon
    let head_r = if pinned { 3.2 } else { 2.7 };
    r.fill_rounded_rect(cx - head_r, cy - 5.0, head_r * 2.0, 2.2, 1.1, color);
    r.fill_rounded_rect(cx - 2.2, cy - 2.8, 4.4, 3.4, 1.0, color);
    r.fill_rounded_rect(cx - 4.4, cy + 0.4, 8.8, 1.8, 0.9, color);
    r.draw_line(cx, cy + 2.2, cx, cy + 5.8, 1.5, color);
}

fn draw_shuffle_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    // Two crossing shuffle paths with small right arrowheads
    r.draw_line(cx - 5.2, cy + 2.8, cx - 1.6, cy + 2.8, 1.4, color);
    r.draw_line(cx - 1.6, cy + 2.8, cx + 1.8, cy - 2.8, 1.4, color);
    r.draw_line(cx + 1.8, cy - 2.8, cx + 5.0, cy - 2.8, 1.4, color);
    r.fill_triangle((cx + 3.4, cy - 4.8), (cx + 3.4, cy - 0.8), (cx + 6.0, cy - 2.8), color);

    r.draw_line(cx - 5.2, cy - 2.8, cx - 1.6, cy - 2.8, 1.4, color);
    r.draw_line(cx - 1.6, cy - 2.8, cx + 1.8, cy + 2.8, 1.4, color);
    r.draw_line(cx + 1.8, cy + 2.8, cx + 5.0, cy + 2.8, 1.4, color);
    r.fill_triangle((cx + 3.4, cy + 0.8), (cx + 3.4, cy + 4.8), (cx + 6.0, cy + 2.8), color);
}

fn draw_repeat_icon(r: &NativeRenderer, cx: f32, cy: f32, mode: u8, color: Rgba) {
    // Top loop left -> right with arrowhead, bottom loop right -> left with arrowhead
    r.draw_line(cx - 4.8, cy - 0.8, cx - 4.8, cy - 3.2, 1.4, color);
    r.draw_line(cx - 4.8, cy - 3.2, cx + 3.8, cy - 3.2, 1.4, color);
    r.fill_triangle((cx + 2.4, cy - 5.2), (cx + 2.4, cy - 1.2), (cx + 5.2, cy - 3.2), color);

    r.draw_line(cx + 4.8, cy + 0.8, cx + 4.8, cy + 3.2, 1.4, color);
    r.draw_line(cx + 4.8, cy + 3.2, cx - 3.8, cy + 3.2, 1.4, color);
    r.fill_triangle((cx - 2.4, cy + 1.2), (cx - 2.4, cy + 5.2), (cx - 5.2, cy + 3.2), color);

    if mode == 2 {
        // Subtle "1" bar in center for Repeat Track
        r.draw_line(cx, cy - 1.6, cx, cy + 1.8, 1.5, color);
    }
}

fn draw_heart_icon(r: &NativeRenderer, cx: f32, cy: f32, filled: bool, color: Rgba) {
    if filled {
        r.fill_circle(cx - 2.8, cy - 1.6, 3.1, color);
        r.fill_circle(cx + 2.8, cy - 1.6, 3.1, color);
        r.fill_triangle(
            (cx - 5.6, cy - 0.5),
            (cx + 5.6, cy - 0.5),
            (cx, cy + 5.6),
            color,
        );
    } else {
        // Crisp outline heart
        r.draw_line(cx, cy - 1.8, cx - 2.0, cy - 4.0, 1.5, color);
        r.draw_line(cx - 2.0, cy - 4.0, cx - 4.6, cy - 3.6, 1.5, color);
        r.draw_line(cx - 4.6, cy - 3.6, cx - 5.6, cy - 1.0, 1.5, color);
        r.draw_line(cx - 5.6, cy - 1.0, cx, cy + 5.0, 1.5, color);
        r.draw_line(cx, cy - 1.8, cx + 2.0, cy - 4.0, 1.5, color);
        r.draw_line(cx + 2.0, cy - 4.0, cx + 4.6, cy - 3.6, 1.5, color);
        r.draw_line(cx + 4.6, cy - 3.6, cx + 5.6, cy - 1.0, 1.5, color);
        r.draw_line(cx + 5.6, cy - 1.0, cx, cy + 5.0, 1.5, color);
    }
}

fn draw_folder_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_rounded_rect(cx - 5.5, cy - 3.2, 11.0, 7.6, 1.8, 1.35, color);
    r.draw_line(cx - 5.0, cy - 4.4, cx - 1.2, cy - 4.4, 1.4, color);
    r.draw_line(cx - 1.2, cy - 4.4, cx + 0.2, cy - 3.2, 1.4, color);
}

fn draw_drag_handle_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    for dy in [-3.2f32, 0.0, 3.2] {
        r.fill_circle(cx - 1.8, cy + dy, 1.0, color);
        r.fill_circle(cx + 1.8, cy + dy, 1.0, color);
    }
}

fn draw_music_icon(r: &NativeRenderer, cx: f32, cy: f32, s: f32, color: Rgba) {
    r.fill_circle(cx - s * 0.35, cy + s * 0.45, s * 0.28, color);
    r.fill_circle(cx + s * 0.45, cy + s * 0.30, s * 0.28, color);
    r.draw_line(
        cx - s * 0.12,
        cy + s * 0.4,
        cx - s * 0.12,
        cy - s * 0.55,
        1.6,
        color,
    );
    r.draw_line(
        cx + s * 0.68,
        cy + s * 0.25,
        cx + s * 0.68,
        cy - s * 0.70,
        1.6,
        color,
    );
    r.draw_line(
        cx - s * 0.12,
        cy - s * 0.55,
        cx + s * 0.68,
        cy - s * 0.70,
        2.0,
        color,
    );
}

fn draw_play_pause_icon(r: &NativeRenderer, cx: f32, cy: f32, playing: bool, color: Rgba) {
    if playing {
        r.fill_rounded_rect(cx - 5.0, cy - 6.0, 3.4, 12.0, 1.2, color);
        r.fill_rounded_rect(cx + 1.6, cy - 6.0, 3.4, 12.0, 1.2, color);
    } else {
        r.fill_triangle((cx - 4.0, cy - 6.5), (cx - 4.0, cy + 6.5), (cx + 6.5, cy), color);
    }
}

fn draw_skip_icon(r: &NativeRenderer, cx: f32, cy: f32, forward: bool, color: Rgba) {
    if forward {
        r.fill_triangle((cx - 5.5, cy - 5.0), (cx - 5.5, cy + 5.0), (cx + 2.5, cy), color);
        r.fill_rounded_rect(cx + 3.2, cy - 5.0, 2.2, 10.0, 1.0, color);
    } else {
        r.fill_rounded_rect(cx - 5.4, cy - 5.0, 2.2, 10.0, 1.0, color);
        r.fill_triangle((cx + 5.5, cy - 5.0), (cx + 5.5, cy + 5.0), (cx - 2.5, cy), color);
    }
}

fn format_net_speed(bps: u64) -> String {
    if bps < 1024 {
        format!("{bps} B/s")
    } else if bps < 1024 * 1024 {
        let kb = bps as f64 / 1024.0;
        if kb >= 100.0 {
            format!("{kb:.0} KB/s")
        } else {
            format!("{kb:.1} KB/s")
        }
    } else if bps < 1024 * 1024 * 1024 {
        let mb = bps as f64 / (1024.0 * 1024.0);
        if mb >= 100.0 {
            format!("{mb:.0} MB/s")
        } else {
            format!("{mb:.1} MB/s")
        }
    } else {
        let gb = bps as f64 / (1024.0 * 1024.0 * 1024.0);
        format!("{gb:.2} GB/s")
    }
}

fn draw_mini_sparkline(
    r: &mut NativeRenderer,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    samples: &[u8],
    color: Rgba,
) {
    const SLOTS: usize = 24;
    if w < 12.0 || h < 4.0 {
        return;
    }
    let gap = 1.1;
    let bar_w = ((w - gap * (SLOTS as f32 - 1.0)) / SLOTS as f32).max(1.2);
    let offset = SLOTS.saturating_sub(samples.len());
    for i in 0..SLOTS {
        let bx = x + i as f32 * (bar_w + gap);
        if i < offset {
            r.fill_rounded_rect(
                bx,
                y + h - 1.8,
                bar_w,
                1.8,
                0.7,
                Rgba::new(1.0, 1.0, 1.0, 0.14),
            );
        } else {
            let v = samples[i - offset].min(100) as f32 / 100.0;
            let bh = (h * v).max(2.0).min(h);
            let age_alpha = 0.42 + 0.56 * ((i - offset + 1) as f32 / samples.len().max(1) as f32);
            r.fill_rounded_rect(
                bx,
                y + h - bh,
                bar_w,
                bh,
                bar_w * 0.45,
                color.with_alpha(age_alpha),
            );
        }
    }
}

fn draw_volume_icon(r: &NativeRenderer, cx: f32, cy: f32, muted: bool, color: Rgba) {
    r.fill_rounded_rect(cx - 6.0, cy - 2.5, 3.5, 5.0, 1.0, color);
    r.fill_triangle((cx - 3.0, cy - 2.5), (cx - 3.0, cy + 2.5), (cx + 1.5, cy - 5.5), color);
    r.fill_triangle((cx - 3.0, cy + 2.5), (cx + 1.5, cy - 5.5), (cx + 1.5, cy + 5.5), color);
    if muted {
        r.draw_line(cx + 3.5, cy - 3.0, cx + 7.5, cy + 3.0, 1.4, Rgba::u8(248, 113, 113, 1.0));
        r.draw_line(cx + 7.5, cy - 3.0, cx + 3.5, cy + 3.0, 1.4, Rgba::u8(248, 113, 113, 1.0));
    } else {
        r.draw_line(cx + 4.0, cy - 2.5, cx + 4.0, cy + 2.5, 1.4, color);
        r.draw_line(cx + 6.5, cy - 4.2, cx + 6.5, cy + 4.2, 1.4, color.with_alpha(0.75));
    }
}

fn draw_gear_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_circle(cx, cy, 4.2, 1.6, color);
    for i in 0..6 {
        let ang = i as f32 * std::f32::consts::PI / 3.0;
        let x1 = cx + ang.cos() * 4.8;
        let y1 = cy + ang.sin() * 4.8;
        let x2 = cx + ang.cos() * 6.5;
        let y2 = cy + ang.sin() * 6.5;
        r.draw_line(x1, y1, x2, y2, 1.5, color);
    }
}

fn draw_back_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx + 4.0, cy, cx - 4.0, cy, 1.7, color);
    r.draw_line(cx - 4.0, cy, cx - 0.5, cy - 3.8, 1.7, color);
    r.draw_line(cx - 4.0, cy, cx - 0.5, cy + 3.8, 1.7, color);
}

fn draw_close_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx - 4.2, cy - 4.2, cx + 4.2, cy + 4.2, 1.7, color);
    r.draw_line(cx + 4.2, cy - 4.2, cx - 4.2, cy + 4.2, 1.7, color);
}

fn draw_headphone_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    // Crisp headband arch + left/right ear cups
    r.draw_line(cx - 5.2, cy + 0.5, cx - 4.4, cy - 3.2, 1.5, color);
    r.draw_line(cx - 4.4, cy - 3.2, cx - 1.8, cy - 5.2, 1.5, color);
    r.draw_line(cx - 1.8, cy - 5.2, cx + 1.8, cy - 5.2, 1.5, color);
    r.draw_line(cx + 1.8, cy - 5.2, cx + 4.4, cy - 3.2, 1.5, color);
    r.draw_line(cx + 4.4, cy - 3.2, cx + 5.2, cy + 0.5, 1.5, color);
    r.fill_rounded_rect(cx - 6.5, cy - 0.5, 2.8, 5.8, 1.3, color);
    r.fill_rounded_rect(cx + 3.7, cy - 0.5, 2.8, 5.8, 1.3, color);
}

fn draw_speaker_output_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    // Crisp speaker cabinet with tweeter & woofer
    r.draw_rounded_rect(cx - 4.5, cy - 6.0, 9.0, 12.0, 2.0, 1.4, color);
    r.fill_circle(cx, cy - 2.6, 1.3, color);
    r.draw_circle(cx, cy + 2.2, 2.3, 1.3, color);
}

fn draw_check_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx - 4.0, cy + 0.2, cx - 1.2, cy + 3.2, 1.8, color);
    r.draw_line(cx - 1.2, cy + 3.2, cx + 4.4, cy - 3.0, 1.8, color);
}

fn draw_battery_icon(
    r: &NativeRenderer,
    x: f32,
    mid_y: f32,
    s: f32,
    percent: u8,
    charging: bool,
) {
    // Pixel-snapped Direct2D coordinates for razor-sharp outline & symmetrical inner fill
    let bw = (17.0 * s).round();
    let bh = (10.0 * s).round();
    let bx = x.round();
    let by = (mid_y - bh * 0.5).round();
    let col = if charging {
        Rgba::u8(52, 211, 153, 0.96)
    } else if percent <= 20 {
        Rgba::u8(248, 113, 113, 0.96)
    } else {
        Rgba::new(1.0, 1.0, 1.0, 0.92)
    };
    let stroke = (1.2 * s).max(1.0);
    r.draw_rounded_rect(
        bx + 0.5,
        by + 0.5,
        bw - 1.0,
        bh - 1.0,
        2.5 * s,
        stroke,
        col.with_alpha(0.88),
    );
    // Crisp battery positive terminal nub centered vertically
    let nub_h = (4.0 * s).round().max(3.0);
    r.fill_rounded_rect(
        bx + bw + 1.0,
        (by + (bh - nub_h) * 0.5).round(),
        (1.8 * s).round().max(1.5),
        nub_h,
        0.8,
        col.with_alpha(0.82),
    );
    let inset = (2.2 * s).round().max(2.0);
    let inner_w = (bw - inset * 2.0).max(2.0);
    let inner_h = (bh - inset * 2.0).max(2.0);
    let fill_w = (inner_w * (percent.min(100) as f32 / 100.0)).max(2.0);
    r.fill_rounded_rect(
        bx + inset,
        by + inset,
        fill_w,
        inner_h,
        1.1 * s,
        col,
    );
}

fn format_clock_now(is24h: bool) -> String {
    #[cfg(target_os = "windows")]
    let (h, m) = unsafe {
        use windows::Win32::Foundation::SYSTEMTIME;
        use windows::Win32::System::SystemInformation::GetLocalTime;
        let st: SYSTEMTIME = GetLocalTime();
        (st.wHour, st.wMinute)
    };
    #[cfg(not(target_os = "windows"))]
    let (h, m) = unsafe {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&secs, &mut tm);
        (tm.tm_hour.clamp(0, 23) as u16, tm.tm_min.clamp(0, 59) as u16)
    };
    if is24h {
        format!("{h:02}:{m:02}")
    } else {
        let suffix = if h >= 12 { "PM" } else { "AM" };
        let h12 = if h.is_multiple_of(12) { 12 } else { h % 12 };
        format!("{h12}:{m:02} {suffix}")
    }
}

fn hash_measure_sig(text: &str, family: &str, size: f32, weight: u16) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    0xffu8.hash(&mut h);
    family.hash(&mut h);
    (size * 10.0).round().to_bits().hash(&mut h);
    weight.hash(&mut h);
    h.finish()
}

fn format_duration_buf(secs: f64, buf: &mut [u8; 16]) -> &str {
    use std::io::Write;
    let total = if !secs.is_finite() || secs < 0.0 {
        0u64
    } else {
        secs.floor() as u64
    };
    let m = total / 60;
    let s = total % 60;
    let mut cur = std::io::Cursor::new(&mut buf[..]);
    let _ = write!(cur, "{m}:{s:02}");
    let len = cur.position() as usize;
    std::str::from_utf8(&buf[..len]).unwrap_or("0:00")
}

/// Smooth Apple Music-style ping-pong horizontal scroll offset (pause -> glide left -> pause -> glide back).
fn ping_pong_offset(elapsed: f32, overflow: f32, speed: f32) -> f32 {
    if overflow <= 0.5 || speed <= 1.0 {
        return 0.0;
    }
    let pause_start = 1.3;
    let pause_end = 1.1;
    let travel = (overflow / speed).max(0.4);
    let period = pause_start + travel + pause_end + travel;
    let t = elapsed.rem_euclid(period);
    if t < pause_start {
        0.0
    } else if t < pause_start + travel {
        let p = ((t - pause_start) / travel).clamp(0.0, 1.0);
        // Smoothstep S-curve for gentle acceleration/deceleration at ends
        let s = p * p * (3.0 - 2.0 * p);
        overflow * s
    } else if t < pause_start + travel + pause_end {
        overflow
    } else {
        let p = ((t - pause_start - travel - pause_end) / travel).clamp(0.0, 1.0);
        let s = p * p * (3.0 - 2.0 * p);
        overflow * (1.0 - s)
    }
}

/// Zero-allocation Spotify-style balanced 2-line split at natural word/comma/parenthesis boundaries
/// (visual wrapping ONLY — keeps the exact same LRC timestamp so sync never drifts!).
fn split_balanced_two_lines(text: &str) -> Option<(&str, &str)> {
    let trimmed = text.trim();
    let total_chars = trimmed.chars().count();
    if total_chars < 14 {
        return None;
    }
    let mid = total_chars as f32 * 0.5;
    let mut best_byte: Option<usize> = None;
    let mut best_score = f32::INFINITY;

    let mut char_idx = 0usize;
    let mut prev_char = '\0';
    let mut iter = trimmed.char_indices().peekable();
    while let Some((byte_idx, ch)) = iter.next() {
        if ch == ' ' && char_idx >= 3 && total_chars.saturating_sub(char_idx) >= 3 {
            let next_char = iter.peek().map(|&(_, c)| c).unwrap_or('\0');
            let dist = (char_idx as f32 - mid).abs();
            // Prefer splitting naturally after ','/';'/'!'/'?' or right before '(' (e.g. ad-lib parentheticals!)
            let bonus = if prev_char == ','
                || prev_char == ';'
                || prev_char == '!'
                || prev_char == '?'
                || next_char == '('
            {
                4.5
            } else {
                0.0
            };
            let score = dist - bonus;
            if score < best_score {
                best_score = score;
                best_byte = Some(byte_idx);
            }
        }
        prev_char = ch;
        char_idx += 1;
    }

    let split_at = best_byte?;
    let a = trimmed[..split_at].trim();
    let b = trimmed[split_at..].trim();
    if a.is_empty() || b.is_empty() {
        None
    } else {
        Some((a, b))
    }
}

/// Zero-allocation Spotify-style balanced 3-line split at natural word/comma/parenthesis boundaries
/// for extra-long sentences (e.g. > 2 lines at column width) so pill width stays sleek without wide side gaps!
fn split_balanced_three_lines(text: &str) -> Option<(&str, &str, &str)> {
    let trimmed = text.trim();
    let total_chars = trimmed.chars().count();
    if total_chars < 24 {
        return None;
    }
    let target1 = total_chars as f32 / 3.0;
    let mut best_byte1: Option<usize> = None;
    let mut best_score1 = f32::INFINITY;

    let mut char_idx = 0usize;
    let mut prev_char = '\0';
    let mut iter = trimmed.char_indices().peekable();
    while let Some((byte_idx, ch)) = iter.next() {
        if ch == ' ' && char_idx >= 4 && total_chars.saturating_sub(char_idx) >= 12 {
            let next_char = iter.peek().map(|&(_, c)| c).unwrap_or('\0');
            let dist = (char_idx as f32 - target1).abs();
            let bonus = if prev_char == ','
                || prev_char == ';'
                || prev_char == '!'
                || prev_char == '?'
                || next_char == '('
            {
                4.5
            } else {
                0.0
            };
            let score = dist - bonus;
            if score < best_score1 {
                best_score1 = score;
                best_byte1 = Some(byte_idx);
            }
        }
        prev_char = ch;
        char_idx += 1;
    }

    let s1 = best_byte1?;
    let first = trimmed[..s1].trim();
    let rest = trimmed[s1..].trim();
    let (second, third) = split_balanced_two_lines(rest)?;
    if first.is_empty() || second.is_empty() || third.is_empty() {
        None
    } else {
        Some((first, second, third))
    }
}

/// Wraps a lyric sentence into 1, 2, or 3 balanced sub-lines against `wrap_w` (ZERO heap allocs!).
fn wrap_lyric_lines<'a>(
    r: &mut NativeRenderer,
    text: &'a str,
    wrap_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> ([&'a str; 3], usize) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return (["", "", ""], 0);
    }
    let full_w = r.measure_text_width(trimmed, family, size, weight);
    if full_w <= wrap_w + 1.0 {
        return ([trimmed, "", ""], 1);
    }
    if let Some((a, b)) = split_balanced_two_lines(trimmed) {
        let wa = r.measure_text_width(a, family, size, weight);
        let wb = r.measure_text_width(b, family, size, weight);
        if wa.max(wb) <= wrap_w + 8.0 {
            return ([a, b, ""], 2);
        }
        if let Some((x, y, z)) = split_balanced_three_lines(trimmed) {
            return ([x, y, z], 3);
        }
        return ([a, b, ""], 2);
    }
    ([trimmed, "", ""], 1)
}

/// Greedy word-wrapping (1..=3 sub-lines) that fills each line naturally up to `wrap_w`
/// — matches Spotify's left/right lyric layout with ZERO wasted empty space on the trailing edge!
fn wrap_lyric_greedy<'a>(
    r: &mut NativeRenderer,
    text: &'a str,
    wrap_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> ([&'a str; 3], usize) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return (["", "", ""], 0);
    }
    if r.measure_text_width(trimmed, family, size, weight) <= wrap_w + 1.0 {
        return ([trimmed, "", ""], 1);
    }

    let mut out = ["", "", ""];
    let mut rem = trimmed;
    let mut count = 0usize;

    while !rem.is_empty() && count < 3 {
        if count == 2 || r.measure_text_width(rem, family, size, weight) <= wrap_w + 1.0 {
            out[count] = rem;
            count += 1;
            break;
        }
        // Greedily pick the longest prefix ending at a space that fits within `wrap_w`
        let mut best_end: Option<usize> = None;
        for (byte_idx, ch) in rem.char_indices() {
            if ch == ' ' && byte_idx > 0 {
                let candidate = rem[..byte_idx].trim_end();
                if !candidate.is_empty() {
                    if r.measure_text_width(candidate, family, size, weight) <= wrap_w + 1.0 {
                        best_end = Some(byte_idx);
                    } else {
                        break;
                    }
                }
            }
        }
        let split_at = best_end.or_else(|| rem.find(' '));
        if let Some(idx) = split_at {
            let line = rem[..idx].trim();
            let tail = rem[idx..].trim();
            if line.is_empty() || tail.is_empty() {
                out[count] = rem;
                count += 1;
                break;
            }
            out[count] = line;
            count += 1;
            rem = tail;
        } else {
            out[count] = rem;
            count += 1;
            break;
        }
    }
    (out, count)
}

/// Alignment-aware lyric wrapper:
/// - `Center`: symmetrical balanced 1 / 2 / 3-line splits
/// - `Left` / `Right`: Spotify-style greedy word-wrap filling each line cleanly without empty side gaps!
fn wrap_lyric_for_align<'a>(
    r: &mut NativeRenderer,
    text: &'a str,
    wrap_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    align: TextAlign,
) -> ([&'a str; 3], usize) {
    match align {
        TextAlign::Center => wrap_lyric_lines(r, text, wrap_w, family, size, weight),
        TextAlign::Left | TextAlign::Right => {
            wrap_lyric_greedy(r, text, wrap_w, family, size, weight)
        }
    }
}

/// Chromium Blink `ScoreLineBreaker` + `ParagraphLineBreaker` DP optimal lyric line wrapper:
/// - Minimizes squared raggedness `(target_w - line_w)^2` across 1..=3 lines so every line is
///   compact & visually balanced (zero lopsided half-empty trailing space!)
/// - Applies Chromium's `kOrphansPenalty` (`12_000`) to prevent stranding a lonely 1-word orphan
/// - Prefers natural musical breaks after `,` / `;` / `!` / `?` or before `(`
/// - Runs ONCE per sentence change and caches pre-measured widths -> ZERO per-frame DirectWrite allocs!
fn measure_space_width(r: &mut NativeRenderer, family: &str, size: f32, weight: u16) -> f32 {
    (r.measure_text_width("a a", family, size, weight)
        - r.measure_text_width("aa", family, size, weight))
    .max(size * 0.24)
}

fn score_wrap_lyric_dp(
    r: &mut NativeRenderer,
    text: &str,
    max_col_w: f32,
    max_fit_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> WrappedBlock {
    let sp = measure_space_width(r, family, size, weight);
    score_wrap_lyric_dp_with_space(r, text, max_col_w, max_fit_w, family, size, weight, sp)
}

#[allow(clippy::too_many_arguments)]
fn score_wrap_lyric_dp_with_space(
    r: &mut NativeRenderer,
    text: &str,
    max_col_w: f32,
    max_fit_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    sp: f32,
) -> WrappedBlock {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return WrappedBlock::default();
    }
    let full_w = r.measure_text_width(trimmed, family, size, weight).ceil();
    if full_w <= max_col_w + 1.0 {
        let fit_sz = if full_w > max_fit_w - 2.0 {
            (size * ((max_fit_w - 2.0) / full_w)).clamp(9.0, size)
        } else {
            size
        };
        let eff_w = if (fit_sz - size).abs() > 0.05 {
            r.measure_text_width(trimmed, family, fit_sz, weight).ceil()
        } else {
            full_w
        };
        return WrappedBlock {
            lines: vec![trimmed.to_string()],
            widths: vec![eff_w],
            fit_sz,
        };
    }

    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let m = words.len();
    if m <= 1 {
        let fit_sz = if full_w > max_fit_w - 2.0 {
            (size * ((max_fit_w - 2.0) / full_w)).clamp(9.0, size)
        } else {
            size
        };
        let eff_w = r.measure_text_width(trimmed, family, fit_sz, weight).ceil();
        return WrappedBlock {
            lines: vec![trimmed.to_string()],
            widths: vec![eff_w],
            fit_sz,
        };
    }

    let mut ww: Vec<f32> = Vec::with_capacity(m);
    for &w in &words {
        ww.push(r.measure_text_width(w, family, size, weight));
    }

    // Prefix sum of word widths for O(1) span width queries
    let mut pref: Vec<f32> = Vec::with_capacity(m + 1);
    pref.push(0.0);
    for &w in &ww {
        pref.push(pref.last().copied().unwrap_or(0.0) + w);
    }
    let span_w = |i: usize, j: usize| -> f32 {
        if j <= i {
            0.0
        } else {
            (pref[j] - pref[i]) + sp * ((j - i - 1) as f32)
        }
    };

    let total_w = span_w(0, m);
    let stride = m + 1;
    let max_k = 4.min(m).max(2);
    let mut dp = vec![f32::INFINITY; (max_k + 1) * stride];
    let mut prev = vec![0usize; (max_k + 1) * stride];

    let mut run_dp = |n_lines: usize| -> Vec<(usize, usize)> {
        let target_w = (total_w / n_lines as f32).clamp(max_col_w * 0.45, max_col_w);
        dp[..(n_lines + 1) * stride].fill(f32::INFINITY);
        dp[0] = 0.0;

        for k in 1..=n_lines {
            let row = k * stride;
            let prev_row = (k - 1) * stride;
            for j in k..=m {
                if k == n_lines && j != m {
                    continue;
                }
                for i in (k - 1)..j {
                    let base = dp[prev_row + i];
                    if !base.is_finite() {
                        continue;
                    }
                    let lw = span_w(i, j);
                    let mut penalty = 0.0f32;
                    if lw > max_col_w + 3.0 && (j - i) > 1 {
                        let over = lw - max_col_w;
                        penalty += 50_000.0 + over * over * 50.0;
                    }
                    let diff = target_w - lw;
                    penalty += diff * diff;
                    if k == n_lines && j == m && (j - i) == 1 && m >= 4 && lw < target_w * 0.48 {
                        penalty += 12_000.0;
                    }
                    if j < m {
                        let last_ch = words[j - 1].chars().last().unwrap_or('\0');
                        let next_ch = words[j].chars().next().unwrap_or('\0');
                        if matches!(last_ch, ',' | ';' | '!' | '?') || next_ch == '(' {
                            penalty -= 400.0;
                        }
                    }
                    let total = base + penalty;
                    if total < dp[row + j] {
                        dp[row + j] = total;
                        prev[row + j] = i;
                    }
                }
            }
        }

        let mut bounds: Vec<(usize, usize)> = Vec::with_capacity(n_lines);
        let mut cur = m;
        for k in (1..=n_lines).rev() {
            let start = prev[k * stride + cur];
            bounds.push((start, cur));
            cur = start;
        }
        bounds.reverse();
        bounds
    };

    let mut lines: Vec<String> = Vec::new();
    let mut widths: Vec<f32> = Vec::new();
    let mut widest = 0.0f32;

    for k_try in 2..=max_k {
        let bounds = run_dp(k_try);
        let mut cand_lines: Vec<String> = Vec::with_capacity(bounds.len());
        let mut cand_widths: Vec<f32> = Vec::with_capacity(bounds.len());
        let mut cand_widest = 0.0f32;
        for (s_i, e_i) in bounds {
            if s_i < e_i {
                let line = words[s_i..e_i].join(" ");
                let lw = r.measure_text_width(&line, family, size, weight).ceil();
                if lw > cand_widest {
                    cand_widest = lw;
                }
                cand_lines.push(line);
                cand_widths.push(lw);
            }
        }
        lines = cand_lines;
        widths = cand_widths;
        widest = cand_widest;
        if widest <= max_col_w + 3.0 {
            break;
        }
    }

    let fit_sz = if widest > max_fit_w - 2.0 && widest > 1.0 {
        (size * ((max_fit_w - 2.0) / widest)).clamp(9.0, size)
    } else {
        size
    };
    if (fit_sz - size).abs() > 0.05 {
        for (line, w_slot) in lines.iter().zip(widths.iter_mut()) {
            *w_slot = r.measure_text_width(line, family, fit_sz, weight).ceil();
        }
    }

    WrappedBlock {
        lines,
        widths,
        fit_sz,
    }
}

/// Draws a pre-wrapped `WrappedBlock` with ZERO DirectWrite measuring or allocations per frame!
#[allow(clippy::too_many_arguments)]
fn draw_wrapped_block(
    r: &mut NativeRenderer,
    block: &WrappedBlock,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    family: &str,
    weight: u16,
    color: Rgba,
    align: TextAlign,
    crisp: bool,
) {
    let count = block.lines.len();
    if count == 0 || w <= 2.0 || color.a <= 0.01 {
        return;
    }
    let sz = block.fit_sz;
    let draw_line = |r: &mut NativeRenderer, line: &str, lw: f32, dy: f32, dh: f32| {
        let box_w = w.max(lw + 16.0);
        let draw_x = match align {
            TextAlign::Left => x,
            TextAlign::Right => x + w - box_w,
            TextAlign::Center => x - (box_w - w) * 0.5,
        };
        r.draw_text(
            line,
            draw_x,
            dy,
            box_w,
            dh,
            family,
            sz,
            weight,
            color,
            align,
            crisp,
        );
    };
    if count == 1 {
        draw_line(r, &block.lines[0], block.widths[0], y, h);
    } else {
        let line_h = (sz * 1.26).max(13.5);
        let top = y + (h - line_h * count as f32) * 0.5;
        for (i, (line, &lw)) in block.lines.iter().zip(block.widths.iter()).enumerate() {
            // Give 4 DIP extra vertical headroom so D2D1_DRAW_TEXT_OPTIONS_CLIP never slices descenders/diacritics
            draw_line(r, line, lw, top + line_h * i as f32 - 2.0, line_h + 4.0);
        }
    }
}

/// Draws a sequential line-by-line karaoke highlight overlay across a wrapped lyric block:
/// sweeps sub-line 0 left-to-right from 0%→100% FIRST, then sub-line 1, then sub-line 2...
#[allow(clippy::too_many_arguments)]
fn draw_wrapped_block_karaoke(
    r: &mut NativeRenderer,
    block: &WrappedBlock,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    family: &str,
    weight: u16,
    color: Rgba,
    align: TextAlign,
    crisp: bool,
    progress: f32,
) {
    let count = block.lines.len();
    if count == 0 || w <= 2.0 || color.a <= 0.01 {
        return;
    }
    let sz = block.fit_sz;
    let total_w: f32 = block
        .widths
        .iter()
        .copied()
        .map(|lw| lw.min(w).max(1.0))
        .sum();
    if total_w <= 1.0 {
        return;
    }
    let mut rem = total_w * progress.clamp(0.0, 1.0);
    let line_h = if count == 1 {
        h
    } else {
        (sz * 1.26).max(13.5)
    };
    let top = if count == 1 {
        y
    } else {
        y + (h - line_h * count as f32) * 0.5
    };

    for (i, (line, &raw_lw)) in block.lines.iter().zip(block.widths.iter()).enumerate() {
        let lw = raw_lw.min(w).max(1.0);
        let sub_lit = rem.clamp(0.0, lw);
        rem = (rem - lw).max(0.0);
        if sub_lit <= 0.5 {
            break;
        }
        let dy = if count == 1 {
            y
        } else {
            top + line_h * i as f32
        };
        let box_w = w.max(raw_lw + 16.0);
        let draw_x = match align {
            TextAlign::Left => x,
            TextAlign::Right => x + w - box_w,
            TextAlign::Center => x - (box_w - w) * 0.5,
        };
        let line_left = match align {
            TextAlign::Left => x,
            TextAlign::Right => x + (w - lw).max(0.0),
            TextAlign::Center => x + ((w - lw) * 0.5).max(0.0),
        };
        let (clip_y, clip_h, text_y, text_h) = if count == 1 {
            (dy + 1.0, (line_h - 2.0).max(1.0), dy, line_h)
        } else {
            (dy - 2.0, line_h + 4.0, dy - 2.0, line_h + 4.0)
        };
        r.push_rect_clip(line_left, clip_y, sub_lit, clip_h);
        r.draw_text(
            line,
            draw_x,
            text_y,
            box_w,
            text_h,
            family,
            sz,
            weight,
            color,
            align,
            crisp,
        );
        r.pop_rect_clip();
    }
}

fn restyle_wrapped_block(
    r: &mut NativeRenderer,
    mut block: WrappedBlock,
    max_fit_w: f32,
    family: &str,
    render_size: f32,
    render_weight: u16,
) -> WrappedBlock {
    if block.lines.is_empty() {
        return block;
    }
    let max_fit = max_fit_w.max(20.0);
    let mut widths = Vec::with_capacity(block.lines.len());
    let mut widest = 0.0f32;
    for line in &block.lines {
        let pw = r
            .measure_text_width(line, family, render_size, render_weight)
            .ceil();
        if pw > widest {
            widest = pw;
        }
        widths.push(pw);
    }
    let fit_sz = if widest > max_fit - 2.0 && widest > 1.0 {
        (render_size * ((max_fit - 2.0) / widest)).clamp(9.0, render_size)
    } else {
        render_size
    };
    if (fit_sz - render_size).abs() > 0.05 {
        for (line, slot) in block.lines.iter().zip(widths.iter_mut()) {
            *slot = r
                .measure_text_width(line, family, fit_sz, render_weight)
                .ceil();
        }
    }
    block.widths = widths;
    block.fit_sz = fit_sz;
    block
}

#[allow(clippy::too_many_arguments)]
fn wrap_lyric_to_block_with_layout(
    r: &mut NativeRenderer,
    text: &str,
    max_w: f32,
    family: &str,
    layout_size: f32,
    layout_weight: u16,
    render_size: f32,
    render_weight: u16,
    align: TextAlign,
) -> WrappedBlock {
    if text.trim().is_empty() || max_w <= 2.0 {
        return WrappedBlock::default();
    }
    let max_fit = max_w.max(20.0);
    let (parts, count) = wrap_lyric_for_align(
        r,
        text,
        (max_fit - 2.0).max(20.0),
        family,
        layout_size,
        layout_weight,
        align,
    );
    if count == 0 {
        return WrappedBlock::default();
    }
    let block = WrappedBlock {
        lines: parts.iter().take(count).map(|s| (*s).to_string()).collect(),
        widths: Vec::new(),
        fit_sz: render_size,
    };
    restyle_wrapped_block(r, block, max_fit, family, render_size, render_weight)
}

fn wrap_lyric_to_block(
    r: &mut NativeRenderer,
    text: &str,
    max_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    align: TextAlign,
) -> WrappedBlock {
    wrap_lyric_to_block_with_layout(r, text, max_w, family, size, weight, size, weight, align)
}

fn format_focus_clock(total_secs: u32) -> String {
    if total_secs >= 3600 {
        let h = total_secs / 3600;
        let m = (total_secs % 3600) / 60;
        let s = total_secs % 60;
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
    }
}

/// Parses flexible custom Focus Timer inputs into `1..=86_400` seconds:
/// - Plain minutes: `"10"`, `"45"`, `"90"`, `"1.5"` -> `600`, `2700`, `5400`, `90`
/// - Clock syntax: `"MM:SS"` (`"1:30"`, `"0:45"`) or `"HH:MM:SS"` (`"1:30:00"`)
/// - Unit suffixes: `"30s"`, `"45m"`, `"2h"`, `"1h30m"`, `"2m 30s"`, `"1h30"`
fn parse_focus_duration_secs(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 1. Colon-separated MM:SS or HH:MM:SS
    if trimmed.contains(':') {
        let parts: Vec<&str> = trimmed.split(':').map(str::trim).collect();
        let total_u64 = match parts.as_slice() {
            [m_str, s_str] => {
                let m = m_str.parse::<u64>().ok()?;
                let s = s_str.parse::<u64>().ok()?;
                m.checked_mul(60)?.checked_add(s)?
            }
            [h_str, m_str, s_str] => {
                let h = h_str.parse::<u64>().ok()?;
                let m = m_str.parse::<u64>().ok()?;
                let s = s_str.parse::<u64>().ok()?;
                h.checked_mul(3600)?
                    .checked_add(m.checked_mul(60)?)?
                    .checked_add(s)?
            }
            _ => return None,
        };
        if total_u64 == 0 {
            return None;
        }
        return Some(total_u64.min(86_400) as u32);
    }

    // 2. Unit-suffixed expressions like "30s", "1h30m", "2m 15s", "1h30"
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains('h') || lower.contains('m') || lower.contains('s') {
        let mut total_secs = 0.0f64;
        let mut num_buf = String::new();
        let mut last_unit: Option<char> = None;
        let mut seen_any = false;

        for ch in lower.chars() {
            if ch.is_ascii_digit() || ch == '.' {
                num_buf.push(ch);
            } else if matches!(ch, 'h' | 'm' | 's') {
                if num_buf.is_empty() {
                    return None;
                }
                let val = num_buf.parse::<f64>().ok()?;
                num_buf.clear();
                let mul = match ch {
                    'h' => 3600.0,
                    'm' => 60.0,
                    's' => 1.0,
                    _ => unreachable!(),
                };
                total_secs += val * mul;
                last_unit = Some(ch);
                seen_any = true;
            } else if ch.is_ascii_whitespace() {
                continue;
            } else {
                return None;
            }
        }

        if !num_buf.is_empty() {
            let val = num_buf.parse::<f64>().ok()?;
            let mul = match last_unit {
                Some('h') => 60.0,
                Some('m') => 1.0,
                _ => 60.0,
            };
            total_secs += val * mul;
            seen_any = true;
        }

        if !seen_any || !total_secs.is_finite() || total_secs < 1.0 {
            return None;
        }
        return Some(total_secs.round().clamp(1.0, 86_400.0) as u32);
    }

    // 3. Plain number (integer or decimal) treated as minutes
    let mins = trimmed.parse::<f64>().ok()?;
    if !mins.is_finite() || mins <= 0.0 {
        return None;
    }
    let secs = (mins * 60.0).round();
    if secs < 1.0 {
        return None;
    }
    Some(secs.clamp(1.0, 86_400.0) as u32)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagneticSnapResult {
    pub left: f32,
    pub top: f32,
    pub preset: Option<&'static str>,
}

/// Magnetically snaps a dragged capsule `(left, top, w, h)` in monitor-relative DIPs to canonical
/// anchor points (top-center, top-left, top-right, taskbar-left, bottom work-area/center/edges)
/// whenever within `threshold` DIPs.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn compute_magnetic_snap(
    left: f32,
    top: f32,
    w: f32,
    h: f32,
    mon_w: f32,
    mon_h: f32,
    work_bottom: f32,
    notch_mode: bool,
    threshold: f32,
) -> MagneticSnapResult {
    let left_edge = 12.0f32;
    let center_x = ((mon_w - w) * 0.5).max(4.0);
    let right_edge = (mon_w - w - 12.0).max(4.0);

    let h_targets: [(u8, f32); 3] = [(0, left_edge), (1, center_x), (2, right_edge)];
    let mut best_h: Option<(u8, f32, f32)> = None;
    for (idx, tx) in h_targets {
        let d = (left - tx).abs();
        if d <= threshold && best_h.is_none_or(|(_, _, bd)| d < bd) {
            best_h = Some((idx, tx, d));
        }
    }

    let top_edge = if notch_mode { 0.0f32 } else { 10.0f32 };
    let tb_h = (mon_h - work_bottom).max(48.0);
    let tb_top = (mon_h - tb_h).max(0.0);
    let tb_pill_top = (tb_top + (tb_h - h) * 0.5).clamp(4.0, (mon_h - h - 2.0).max(4.0));
    let work_pill_top = (work_bottom - h - 8.0).clamp(4.0, (mon_h - h - 4.0).max(4.0));

    let v_targets: [(u8, f32); 3] = [(0, top_edge), (1, tb_pill_top), (2, work_pill_top)];
    let mut best_v: Option<(u8, f32, f32)> = None;
    for (idx, ty) in v_targets {
        let d = (top - ty).abs();
        if d <= threshold && best_v.is_none_or(|(_, _, bd)| d < bd) {
            best_v = Some((idx, ty, d));
        }
    }

    let in_taskbar_band = best_v.map(|y| y.0) == Some(1) || (top + h * 0.5) >= tb_top;
    if in_taskbar_band {
        return MagneticSnapResult {
            left: left_edge,
            top: tb_pill_top,
            preset: Some("taskbar-left"),
        };
    }

    let snapped_left = best_h.map(|(_, tx, _)| tx).unwrap_or(left);
    let snapped_top = best_v.map(|(_, ty, _)| ty).unwrap_or(top);
    let preset = match (best_h.map(|x| x.0), best_v.map(|y| y.0)) {
        (Some(1), Some(0)) => Some("top-center"),
        (Some(0), Some(0)) => Some("top-left"),
        (Some(2), Some(0)) => Some("top-right"),
        _ => None,
    };

    MagneticSnapResult {
        left: snapped_left,
        top: snapped_top,
        preset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_fps_overlay_does_not_force_continuous_idle_animation() {
        let cfg = AppConfig {
            show_fps_overlay: true,
            dock_position: "taskbar-left".to_string(),
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 144,
            effective_fps_target: 144,
            effective_hit_test_hz: 60,
            cpu_cores: 8,
            total_ram_gb: 16.0,
            app_ram_mb: 12.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(true, 0);
        // Settle springs onto target dimensions
        let (tw, th, tr) = ui.target_size();
        ui.cur_w = tw;
        ui.cur_h = th;
        ui.cur_r = tr;
        ui.cur_x = ui.target_x(tw);
        assert!(
            !ui.is_animating(),
            "show_fps_overlay must observe real FPS without spinning the render loop while idle"
        );
        // When live_fps is still non-zero after an animation finishes, schedule a one-shot reset wake
        ui.live_fps = 120;
        assert!(
            ui.next_deadline_us().is_some(),
            "non-zero live_fps should schedule a single one-shot reset deadline"
        );
        ui.live_fps = 0;
        assert!(
            ui.next_deadline_us().is_none(),
            "once live_fps resets to 0 while idle, main loop must sleep infinitely at 0% CPU"
        );
    }

    #[test]
    fn bluetooth_auto_lyrics_offset_switches_automatically() {
        let cfg = AppConfig {
            lyrics_offset_secs: -0.1,
            lyrics_bt_offset_secs: 0.25,
            auto_bt_lyrics_offset: true,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.audio_devices = vec![
            AudioDevice {
                id: "wired".to_string(),
                name: "Speakers (Realtek)".to_string(),
                is_default: true,
                is_headphone: false,
                is_bluetooth: false,
            },
            AudioDevice {
                id: "bt".to_string(),
                name: "AirPods Pro Stereo".to_string(),
                is_default: false,
                is_headphone: true,
                is_bluetooth: true,
            },
        ];
        assert!((ui.effective_lyrics_offset() - (-0.1)).abs() < 1e-4);

        ui.audio_devices[0].is_default = false;
        ui.audio_devices[1].is_default = true;
        assert!((ui.effective_lyrics_offset() - 0.25).abs() < 1e-4);

        ui.config.auto_bt_lyrics_offset = false;
        assert!((ui.effective_lyrics_offset() - (-0.1)).abs() < 1e-4);
    }

    #[test]
    fn notch_mode_flushes_top_edge_to_zero() {
        let cfg = AppConfig {
            island_shape: "notch".to_string(),
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(false, 1);
        assert!(ui.is_notch_mode());
        assert_eq!(ui.capsule_y(38.0), 0.0);
        // Bottom-docked taskbar never clips top edge
        ui.set_anchor(true, 0);
        assert!(!ui.is_notch_mode());
    }

    #[test]
    fn file_shelf_dedups_and_caps_at_twelve() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let paths: Vec<String> = (0..15).map(|i| format!("C:\\tmp\\file_{i}.txt")).collect();
        let fx = ui.on_files_dropped(paths);
        assert!(!fx.is_empty());
        assert_eq!(ui.config.pinned_files.len(), 12);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);
        assert!(ui.expanded);
        // Duplicate drop does not add a second copy
        let fx_dup = ui.on_files_dropped(vec!["c:\\tmp\\FILE_14.TXT".to_string()]);
        assert!(fx_dup.is_empty());
        assert_eq!(ui.config.pinned_files.len(), 12);
    }

    #[test]
    fn focus_timer_uses_one_second_deadline_without_gpu_spin() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let (tw, th, tr) = ui.target_size();
        ui.cur_w = tw;
        ui.cur_h = th;
        ui.cur_r = tr;
        ui.cur_x = ui.target_x(tw);
        ui.focus_running = true;
        ui.focus_last_tick = Instant::now();
        assert!(
            !ui.is_animating(),
            "Pomodoro focus timer must NOT spin GPU frames between 1s ticks"
        );
        let dl = ui.next_deadline_us().expect("1s focus timer deadline");
        assert!(dl <= 1_050_000);
    }

    #[test]
    fn wheel_cycles_expanded_pages_and_controls_volume_when_collapsed() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        // Collapsed pill -> wheel adjusts volume
        let eff_collapsed = ui.on_wheel(120);
        assert!(matches!(
            eff_collapsed.first(),
            Some(UiEffect::AdjustVolume(4))
        ));

        // Expanded Island -> wheel down cycles Media -> Focus -> Shelf -> Perf -> Notifications -> Vpn -> Media
        ui.expanded = true;
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        assert!(!ui.wants_live_sys_stats());
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Focus);
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Perf);
        assert!(ui.wants_live_sys_stats());
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Notifications);
        assert!(!ui.wants_live_sys_stats());
        let vpn_eff = ui.on_wheel(-120);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Vpn);
        assert!(matches!(vpn_eff.first(), Some(UiEffect::VpnRefresh)));
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        assert!(!ui.wants_live_sys_stats());
        // Wheel up cycles backwards
        assert!(ui.on_wheel(120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Vpn);
    }

    #[test]
    fn notification_history_records_dedups_and_handles_silent_seed() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let mk = |id: u64, title: &str, body: &str, silent: bool| NotifBanner {
            id,
            app_name: "Zalo".to_string(),
            title: title.to_string(),
            body: body.to_string(),
            accent_hex: "#0068FF",
            badge_text: "Z",
            target_hwnd: 0,
            app_match_hint: "Zalo".to_string(),
            unread_count: 0,
            silent,
            winrt_id: None,
        };

        // Silent seed populates history without popping a live banner
        ui.on_notification(mk(1, "Old Msg", "Earlier", true));
        assert!(ui.active_notif.is_none());
        assert_eq!(ui.notif_history.len(), 1);
        assert!(!ui.notif_history[0].unread);

        // Live notification pops banner + inserts at index 0 as unread
        ui.on_notification(mk(2, "Alice", "Hello!", false));
        assert!(ui.active_notif.is_some());
        assert_eq!(ui.notif_history.len(), 2);
        assert_eq!(ui.notif_history[0].banner.title, "Alice");
        assert!(ui.notif_history[0].unread);

        // Duplicate within 2s is deduplicated in history
        ui.on_notification(mk(3, "Alice", "Hello!", false));
        assert_eq!(ui.notif_history.len(), 2);

        // Switching to Notifications panel marks all as read
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Perf;
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Notifications);
        assert!(ui.notif_history.iter().all(|n| !n.unread));
    }

    #[test]
    fn notification_clear_all_and_remove_emit_system_sync_and_clip_scrolled_rows() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        for i in 1..=6u64 {
            ui.on_notification(NotifBanner {
                id: i,
                app_name: "Zalo".to_string(),
                title: format!("Msg {i}"),
                body: format!("Body {i}"),
                accent_hex: "#0068FF",
                badge_text: "Z",
                target_hwnd: 0,
                app_match_hint: "Zalo".to_string(),
                unread_count: 0,
                silent: false,
                winrt_id: Some(100 + i as u32),
            });
        }
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Notifications;
        ui.notif_scroll_y = 42.0;
        ui.notif_max_scroll = 90.0;

        // A scrolled row extending above clip_top must be clipped out of the header Clear All area
        let clip_rect = RectF {
            x: 10.0,
            y: 52.0,
            w: 400.0,
            h: 204.0,
        };
        let scrolled_row = RectF {
            x: 20.0,
            y: 16.0,
            w: 340.0,
            h: 42.0,
        };
        let clr_rect = RectF {
            x: 150.0,
            y: 15.0,
            w: 72.0,
            h: 22.0,
        };
        let clipped_row = scrolled_row.intersect(clip_rect).expect("partially visible row");
        assert!(clipped_row.y >= clip_rect.y);
        assert!(!clipped_row.contains(clr_rect.x + 10.0, clr_rect.y + 10.0));

        // Simulate clicking single-item remove button
        ui.widgets.clear();
        let rm_rect = RectF {
            x: 350.0,
            y: 60.0,
            w: 22.0,
            h: 22.0,
        };
        ui.widgets.push(HitItem {
            rect: rm_rect,
            action: WidgetAction::NotifRemoveItem(0),
        });
        let (eff_rm, can_drag_rm) = ui.on_mouse_down(360.0, 70.0);
        assert!(!can_drag_rm);
        assert_eq!(ui.notif_history.len(), 5);
        assert!(eff_rm
            .iter()
            .any(|e| matches!(e, UiEffect::RemoveSystemNotification(106))));

        // Simulate clicking Clear All button even when a clipped row exists in widgets
        ui.widgets.clear();
        ui.widgets.push(HitItem {
            rect: clipped_row,
            action: WidgetAction::NotifOpenItem(0),
        });
        ui.widgets.push(HitItem {
            rect: clr_rect,
            action: WidgetAction::NotifClearAll,
        });
        let (eff_clr, can_drag_clr) = ui.on_mouse_down(clr_rect.x + 12.0, clr_rect.y + 10.0);
        assert!(!can_drag_clr);
        assert!(ui.notif_history.is_empty());
        assert!(ui.active_notif.is_none());
        assert_eq!(ui.notif_scroll_y, 0.0);
        assert_eq!(ui.notif_max_scroll, 0.0);
        assert!(eff_clr
            .iter()
            .any(|e| matches!(e, UiEffect::ClearNotifications)));
    }

    #[test]
    fn taskbar_dedup_hides_only_taskbar_items_when_docked_and_locked() {
        let cfg = AppConfig {
            show_clock: true,
            show_battery: true,
            show_sys_stats: true,
            show_privacy_dots: true,
            lock_position: false,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 16.0,
            app_ram_mb: 12.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.stats.has_battery = true;
        ui.stats.camera_active = true;
        ui.stats.mic_active = true;

        // Docked in taskbar, but NOT locked -> nothing suppressed yet
        ui.set_taskbar_presence(TaskbarPresence {
            docked_in_taskbar: true,
            has_clock: true,
            has_battery: true,
            has_mic_privacy: true,
            has_camera_privacy: false,
            has_sys_stats: false,
        });
        assert!(!ui.taskbar_dedup_active());
        assert!(ui.eff_show_clock());
        assert!(ui.eff_show_battery());
        assert!(ui.eff_show_sys_stats());
        assert!(ui.eff_show_mic_dot());
        assert!(ui.eff_show_camera_dot());

        // Locked while inside taskbar -> hides ONLY clock, battery, mic (keeps camera & sys_stats!)
        ui.config.lock_position = true;
        assert!(ui.taskbar_dedup_active());
        assert!(!ui.eff_show_clock());
        assert!(!ui.eff_show_battery());
        assert!(ui.eff_show_sys_stats());
        assert!(!ui.eff_show_mic_dot());
        assert!(ui.eff_show_camera_dot());

        // Moved outside taskbar while still locked -> reverts everything back to normal!
        ui.set_taskbar_presence(TaskbarPresence::default());
        assert!(!ui.taskbar_dedup_active());
        assert!(ui.eff_show_clock());
        assert!(ui.eff_show_battery());
        assert!(ui.eff_show_sys_stats());
        assert!(ui.eff_show_mic_dot());
        assert!(ui.eff_show_camera_dot());
    }

    #[test]
    fn per_song_lyric_offset_keys_by_youtube_video_id_and_adds_to_base() {
        let cfg = AppConfig {
            lyrics_offset_secs: 0.2,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.media.title = "Nếu Những Tiếc Nuối".to_string();
        ui.media.artist = "Vũ.".to_string();
        ui.media.browser_tab_hint = Some(crate::notifications::BrowserTabHint {
            hwnd: 0,
            tab_index: Some(0),
            tab_title: "Nếu Những Tiếc Nuối - YouTube Music".to_string(),
            video_id: Some("e5Td3zrVdX4".to_string()),
            is_spotify_web: false,
        });
        assert_eq!(
            ui.active_song_offset_key().as_deref(),
            Some("yt:e5Td3zrVdX4")
        );
        ui.config
            .song_lyrics_offsets
            .insert("yt:e5Td3zrVdX4".to_string(), -12.0);
        assert!((ui.effective_lyrics_offset() - (-11.8)).abs() < 1e-4);

        // Switching to the Official Audio cut (different videoId) uses its own 0.0s per-song offset!
        ui.media.browser_tab_hint.as_mut().unwrap().video_id = Some("AAAAAAAAAAA".to_string());
        assert!((ui.effective_lyrics_offset() - 0.2).abs() < 1e-4);
    }

    #[test]
    fn file_drop_shelf_height_stays_above_render_threshold_and_auto_collapses_unhovered() {
        let cfg = AppConfig {
            scale: 0.85,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw.clone());
        let fx = ui.on_files_dropped(vec!["C:\\tmp\\report.pdf".to_string()]);
        assert!(!fx.is_empty());
        assert!(ui.expanded);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);
        assert!(ui.collapse_at.is_some()); // unhovered drop schedules graceful collapse
        let (_tw, th, _tr) = ui.target_size();
        assert!(th > 90.0 * 0.85 + 20.0);

        // Empty/whitespace drop does not trap the pill expanded
        let mut ui2 = UiState::new(AppConfig::default(), hw);
        assert!(ui2.on_files_dropped(vec!["   ".to_string()]).is_empty());
        assert!(!ui2.expanded);
    }

    #[test]
    fn auto_hide_edge_tucks_to_slim_lip_and_widens_hover_trigger() {
        let cfg = AppConfig {
            auto_hide_edge: true,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(false, 1);
        assert!(ui.is_edge_tucked());
        let (tw, th, _tr) = ui.target_size();
        assert!((th - 4.5).abs() < 0.01);
        ui.capsule_rect = RectF {
            x: ui.target_x(tw),
            y: ui.capsule_y(th),
            w: tw,
            h: th,
        };
        assert!(ui.capsule_rect.y <= 2.5);
        let hit = ui.hover_hit_rect();
        assert!(hit.y <= 0.1 && hit.h >= 14.0 && hit.w >= 140.0);

        ui.media.has_session = true;
        ui.on_hover_enter();
        // With hover_open_delay_ms > 0, Island stays tucked until expanded (skipping compact pill)
        assert!(ui.is_edge_tucked());
        ui.expanded = true;
        assert!(!ui.is_edge_tucked());
        // Once revealed (e.g. expanded at y=12, h=164), top-edge cursor (y=4) MUST stay inside hover_hit_rect
        // so holding the cursor at the top monitor bezel never oscillates open/closed!
        ui.capsule_rect = RectF {
            x: ui.target_x(210.0),
            y: 12.0,
            w: 210.0,
            h: 36.0,
        };
        let revealed_hit = ui.hover_hit_rect();
        assert!(revealed_hit.y <= 0.1);
        assert!(revealed_hit.contains(ui.capsule_rect.x + 105.0, 4.0));
        assert!(revealed_hit.contains(ui.capsule_rect.x + 105.0, 30.0));
        assert!(!revealed_hit.contains(ui.capsule_rect.x + 105.0, 56.0));
    }

    #[test]
    fn auto_hide_edge_skips_idle_rustamic_pill() {
        let cfg = AppConfig {
            auto_hide_edge: true,
            instant_collapse: true,
            show_clock: false,
            show_battery: false,
            show_sys_stats: false,
            show_media_in_idle: false,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(false, 1);
        // Stays tucked on hover until expanded, even when media is active
        ui.on_hover_enter();
        assert!(ui.is_edge_tucked());
        ui.media.has_session = true;
        assert!(ui.is_edge_tucked());
        ui.media.has_session = false;
        ui.expanded = true;
        assert!(!ui.is_edge_tucked());
        // Collapsing tucks straight back to top edge without lingering on any compact pill
        ui.on_hover_leave();
        assert!(!ui.expanded);
        assert!(ui.is_edge_tucked());

        // When auto_hide_edge is off and nothing is shown in idle, target_size() is a clean circle
        ui.config.auto_hide_edge = false;
        let (cw, ch, cr) = ui.target_size();
        assert!((cw - ch).abs() < 0.01);
        assert!((cr - ch * 0.5).abs() < 0.01);
    }

    #[test]
    fn magnetic_snap_clicks_to_canonical_anchors_and_edges() {
        let top_c = compute_magnetic_snap(855.0, 18.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(top_c.preset, Some("top-center"));
        assert!((top_c.left - 860.0).abs() < 0.01);
        assert!((top_c.top - 10.0).abs() < 0.01);

        let tb_l = compute_magnetic_snap(18.0, 1044.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(tb_l.preset, Some("taskbar-left"));
        assert!((tb_l.left - 12.0).abs() < 0.01);

        // Dropping anywhere horizontally along the taskbar anchors fixed to taskbar-left!
        let tb_mid = compute_magnetic_snap(900.0, 1042.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(tb_mid.preset, Some("taskbar-left"));
        assert!((tb_mid.left - 12.0).abs() < 0.01);

        let tb_right = compute_magnetic_snap(1620.0, 1040.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(tb_right.preset, Some("taskbar-left"));
        assert!((tb_right.left - 12.0).abs() < 0.01);

        let free = compute_magnetic_snap(420.0, 360.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(free.preset, None);
        assert!((free.left - 420.0).abs() < 0.01);
        assert!((free.top - 360.0).abs() < 0.01);
    }

    #[test]
    fn keep_expanded_prevents_auto_collapse_on_leave_and_tick() {
        let cfg = AppConfig {
            keep_expanded: true,
            instant_collapse: true,
            auto_collapse_ms: 500,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        assert!(ui.expanded);
        ui.on_hover_enter();
        ui.on_hover_leave();
        assert!(ui.expanded);
        ui.collapse_at = Some(Instant::now() - std::time::Duration::from_secs(1));
        ui.tick(1.0 / 60.0);
        assert!(ui.expanded);
    }

    #[test]
    fn two_subline_compact_lyric_pill_has_descender_clearance() {
        let cfg = AppConfig {
            show_lyrics: true,
            lyrics_idle_lines: 1,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.media.has_session = true;
        ui.media.is_playing = true;
        ui.media.title = "Song".to_string();
        ui.media.artist = "Artist".to_string();
        ui.lyrics.track_key = "Song|Artist".to_string();
        ui.lyrics.status = LyricStatus::Ready;
        ui.lyrics.lines.push(crate::lyrics::LyricLine {
            time_secs: 1.0,
            text: "Nếu lời nói mày không thể giữ thì còn giá trị gì lời thề?".to_string(),
        });
        ui.lyric_is_real = true;
        ui.lyric_active_sublines = 2;
        let (_w, h, _r) = ui.target_size();
        // 2 * 16.128 + 22.0 = ~54 DIP (ample room for Vietnamese descenders & dot-below diacritics)
        assert!(h >= 52.0, "expected >= 52.0 DIP for 2-subline lyric pill, got {h}");
    }

    #[test]
    fn focus_duration_parser_and_formatter_handle_custom_inputs() {
        assert_eq!(parse_focus_duration_secs("10"), Some(600));
        assert_eq!(parse_focus_duration_secs("45"), Some(2700));
        assert_eq!(parse_focus_duration_secs("90"), Some(5400));
        assert_eq!(parse_focus_duration_secs("1.5"), Some(90));
        assert_eq!(parse_focus_duration_secs("0.5"), Some(30));
        assert_eq!(parse_focus_duration_secs("25:00"), Some(1500));
        assert_eq!(parse_focus_duration_secs("1:30"), Some(90));
        assert_eq!(parse_focus_duration_secs("0:45"), Some(45));
        assert_eq!(parse_focus_duration_secs("1:30:00"), Some(5400));
        assert_eq!(parse_focus_duration_secs("2:05:30"), Some(7530));
        assert_eq!(parse_focus_duration_secs("30s"), Some(30));
        assert_eq!(parse_focus_duration_secs("1h30m"), Some(5400));
        assert_eq!(parse_focus_duration_secs("1h 30m 15s"), Some(5415));
        assert_eq!(parse_focus_duration_secs("1h30"), Some(5400));
        assert_eq!(parse_focus_duration_secs("2m30s"), Some(150));
        assert_eq!(parse_focus_duration_secs(""), None);
        assert_eq!(parse_focus_duration_secs("0"), None);
        assert_eq!(parse_focus_duration_secs("0:00"), None);
        assert_eq!(parse_focus_duration_secs("abc"), None);

        assert_eq!(format_focus_clock(45), "00:45");
        assert_eq!(format_focus_clock(1500), "25:00");
        assert_eq!(format_focus_clock(5400), "1:30:00");
    }

    #[test]
    fn focus_timer_custom_typing_steppers_wheel_and_start_commit() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let cfg = AppConfig {
            focus_duration_secs: 18 * 60,
            instant_collapse: true,
            ..Default::default()
        };
        let mut ui = UiState::new(cfg, hw);
        assert_eq!(ui.focus_total_secs, 18 * 60);
        assert_eq!(ui.focus_rem_secs, 18 * 60);

        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Focus;
        let edit_rect = RectF {
            x: 200.0,
            y: 60.0,
            w: 78.0,
            h: 24.0,
        };
        let run_rect = RectF {
            x: 220.0,
            y: 120.0,
            w: 84.0,
            h: 30.0,
        };
        let plus_rect = RectF {
            x: 285.0,
            y: 60.0,
            w: 24.0,
            h: 24.0,
        };
        ui.widgets.push(HitItem {
            rect: edit_rect,
            action: WidgetAction::FocusField(FieldId::FocusDuration),
        });
        ui.widgets.push(HitItem {
            rect: run_rect,
            action: WidgetAction::FocusToggleRun,
        });
        ui.widgets.push(HitItem {
            rect: plus_rect,
            action: WidgetAction::FocusAdjustSecs(60),
        });

        // Clicking the duration field arms replace-on-type & prevents auto-collapse on cursor leave
        let (eff_f, _) = ui.on_mouse_down(220.0, 70.0);
        assert_eq!(ui.focused_field, Some(FieldId::FocusDuration));
        assert_eq!(ui.edit_buffer, "18:00");
        assert!(eff_f.iter().any(|e| matches!(e, UiEffect::SetFocusable(true))));
        ui.on_hover_leave();
        assert!(ui.expanded, "must not auto-collapse while typing custom timer");

        // First typed char replaces prefilled "18:00" cleanly -> type "12:30"
        for ch in "12:30".chars() {
            ui.on_char(ch);
        }
        assert_eq!(ui.edit_buffer, "12:30");

        // Clicking Start directly commits "12:30" (750s) and starts running immediately!
        let (eff_start, _) = ui.on_mouse_down(240.0, 130.0);
        assert_eq!(ui.focused_field, None);
        assert_eq!(ui.focus_total_secs, 750);
        assert_eq!(ui.focus_rem_secs, 750);
        assert_eq!(ui.config.focus_duration_secs, 750);
        assert!(ui.focus_running);
        assert!(eff_start.iter().any(|e| matches!(e, UiEffect::SaveConfig)));
        assert!(eff_start.iter().any(|e| matches!(e, UiEffect::SetFocusable(false))));

        // Clicking '+' steps duration up by 60s
        let (eff_plus, _) = ui.on_mouse_down(295.0, 70.0);
        assert_eq!(ui.focus_total_secs, 810);
        assert_eq!(ui.focus_rem_secs, 810);
        assert!(!ui.focus_running);
        assert!(eff_plus.iter().any(|e| matches!(e, UiEffect::SaveConfig)));

        // Wheeling over the duration box adjusts duration without changing expanded panel
        ui.mouse_x = 220.0;
        ui.mouse_y = 70.0;
        let eff_w = ui.on_wheel(-120);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Focus);
        assert_eq!(ui.focus_total_secs, 750);
        assert!(eff_w.iter().any(|e| matches!(e, UiEffect::SaveConfig)));
    }

    #[test]
    fn lyrics_video_id_isolation_tap_to_sync_and_wheel_nudge() {
        let hw = HardwareProfile {
            detected_refresh_hz: 144,
            effective_fps_target: 144,
            effective_hit_test_hz: 60,
            cpu_cores: 8,
            total_ram_gb: 16.0,
            app_ram_mb: 12.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.config.show_lyrics = true;
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Media;

        // Play Video A of "Tìm Em"
        let m1 = MediaInfo {
            has_session: true,
            is_playing: true,
            title: "Tìm Em".into(),
            artist: "Hồ Quang Hiếu".into(),
            duration_secs: 240.0,
            position_secs: 30.0,
            has_valid_position: true,
            browser_tab_hint: Some(crate::notifications::BrowserTabHint {
                video_id: Some("VideoAAAAAA".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        ui.on_media_update(m1);

        ui.on_lyrics_update(TrackLyrics {
            track_key: "Tìm Em|Hồ Quang Hiếu".into(),
            video_id: Some("VideoAAAAAA".into()),
            status: LyricStatus::Ready,
            duration_secs: Some(240.0),
            confidence: SyncConfidence::Uncertain,
            lines: vec![
                crate::lyrics::LyricLine { time_secs: 10.0, text: "Câu một".into() },
                crate::lyrics::LyricLine { time_secs: 25.0, text: "Câu hai".into() },
                crate::lyrics::LyricLine { time_secs: 45.0, text: "Câu ba".into() },
            ],
        });
        assert!(ui.has_expanded_lyrics());
        assert_eq!(ui.lyric_line_idx, Some(1)); // at 30s -> "Câu hai"

        // Tap-to-Sync onto line 0 ("Câu một" at 10.0s) while song is at 30.0s -> offset = +19.95s -> rounded +20.0s
        ui.widgets.push(HitItem {
            rect: RectF { x: 20.0, y: 100.0, w: 200.0, h: 20.0 },
            action: WidgetAction::SyncToLyricLine(0),
        });
        let (eff_sync, _) = ui.on_mouse_down(50.0, 110.0);
        assert!(eff_sync.iter().any(|e| matches!(e, UiEffect::SaveConfig)));
        assert!((ui.current_song_offset() - 20.0).abs() < 0.15);
        assert_eq!(ui.lyric_line_idx, Some(0));

        // Scroll wheel over lyrics stage nudges offset by +0.5s without leaving Media panel
        ui.lyrics_stage_rect = Some(RectF { x: 10.0, y: 90.0, w: 300.0, h: 100.0 });
        ui.mouse_x = 120.0;
        ui.mouse_y = 140.0;
        let eff_wheel = ui.on_wheel(120);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        assert!(eff_wheel.iter().any(|e| matches!(e, UiEffect::SaveConfig)));
        assert!((ui.current_song_offset() - 20.5).abs() < 0.15);

        // Switching to Video B with the EXACT same title/artist must NOT reuse Video A's lyrics!
        let mut m2 = ui.media.clone();
        m2.browser_tab_hint = Some(crate::notifications::BrowserTabHint {
            video_id: Some("VideoBBBBBB".into()),
            ..Default::default()
        });
        ui.on_media_update(m2);
        assert!(!ui.has_expanded_lyrics(), "Video B must not show Video A's lyrics");
        assert_eq!(ui.current_song_offset(), 0.0, "Video B must have independent per-video offset");
    }

    #[test]
    fn per_app_volume_mixer_tab_slider_mute_and_wheel_emit_effects() {
        let hw = HardwareProfile {
            detected_refresh_hz: 144,
            effective_fps_target: 144,
            effective_hit_test_hz: 60,
            cpu_cores: 8,
            total_ram_gb: 16.0,
            app_ram_mb: 12.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Media;
        ui.audio_picker_open = true;
        ui.audio_drawer_tab = AudioDrawerTab::Mixer;
        ui.app_audio_sessions = vec![AppAudioSession {
            id: "proc:chrome".to_string(),
            name: "Chrome".to_string(),
            volume: 60,
            muted: false,
            is_active: true,
        }];

        let mute_rect = RectF { x: 20.0, y: 200.0, w: 24.0, h: 24.0 };
        let slider_rect = RectF { x: 200.0, y: 202.0, w: 100.0, h: 20.0 };
        ui.widgets.push(HitItem {
            rect: mute_rect,
            action: WidgetAction::ToggleAppAudioMute(0),
        });
        ui.widgets.push(HitItem {
            rect: slider_rect,
            action: WidgetAction::DragSlider {
                id: SliderId::AppVolume(0),
                min: 0.0,
                max: 100.0,
            },
        });

        // Clicking mute toggles muted and emits SetAppAudioMute
        let (eff_mute, _) = ui.on_mouse_down(30.0, 210.0);
        assert!(ui.app_audio_sessions[0].muted);
        assert!(eff_mute
            .iter()
            .any(|e| matches!(e, UiEffect::SetAppAudioMute(id, true) if id == "proc:chrome")));

        // Dragging slider to 80% unmutes and emits SetAppAudioVolume(80)
        let (eff_drag, _) = ui.on_mouse_down(280.0, 212.0);
        assert_eq!(ui.app_audio_sessions[0].volume, 80);
        assert!(!ui.app_audio_sessions[0].muted);
        assert!(eff_drag
            .iter()
            .any(|e| matches!(e, UiEffect::SetAppAudioVolume(id, 80) if id == "proc:chrome")));
        ui.active_slider = None;

        // Scrolling wheel over app slider nudges volume +5% -> 85%
        ui.mouse_x = 250.0;
        ui.mouse_y = 212.0;
        let eff_wheel = ui.on_wheel(120);
        assert_eq!(ui.app_audio_sessions[0].volume, 85);
        assert!(eff_wheel
            .iter()
            .any(|e| matches!(e, UiEffect::SetAppAudioVolume(id, 85) if id == "proc:chrome")));
    }

    #[test]
    fn studio_expanded_pages_toggle_reorder_and_wheel_cycle() {
        let hw = HardwareProfile {
            detected_refresh_hz: 144,
            effective_fps_target: 144,
            effective_hit_test_hz: 60,
            cpu_cores: 8,
            total_ram_gb: 16.0,
            app_ram_mb: 12.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Media;

        // Move Vpn up once (before Notifications)
        ui.widgets.push(HitItem {
            rect: RectF { x: 10.0, y: 10.0, w: 24.0, h: 22.0 },
            action: WidgetAction::MoveExpandedPanelUp(ExpandedPanel::Vpn),
        });
        let (eff_up, _) = ui.on_mouse_down(15.0, 15.0);
        assert!(eff_up.iter().any(|e| matches!(e, UiEffect::SaveConfig)));
        assert_eq!(
            ui.ordered_expanded_panels(),
            vec![
                ExpandedPanel::Media,
                ExpandedPanel::Focus,
                ExpandedPanel::Shelf,
                ExpandedPanel::Perf,
                ExpandedPanel::Vpn,
                ExpandedPanel::Notifications,
            ]
        );

        // Disable Focus, Shelf, Perf, Notifications -> only Media and Vpn remain
        for panel in [
            ExpandedPanel::Focus,
            ExpandedPanel::Shelf,
            ExpandedPanel::Perf,
            ExpandedPanel::Notifications,
        ] {
            ui.widgets.clear();
            ui.widgets.push(HitItem {
                rect: RectF { x: 10.0, y: 10.0, w: 38.0, h: 22.0 },
                action: WidgetAction::ToggleExpandedPanel(panel),
            });
            let (eff, _) = ui.on_mouse_down(20.0, 20.0);
            assert!(eff.iter().any(|e| matches!(e, UiEffect::SaveConfig)));
        }
        assert_eq!(
            ui.enabled_expanded_panels(),
            vec![ExpandedPanel::Media, ExpandedPanel::Vpn]
        );

        // Wheel cycling goes Media -> Vpn -> Media, skipping disabled panels
        ui.widgets.clear();
        let eff_w1 = ui.on_wheel(-120);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Vpn);
        assert!(eff_w1.iter().any(|e| matches!(e, UiEffect::VpnRefresh)));
        let _ = ui.on_wheel(-120);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);

        // Disabling current panel (Media) auto-switches to remaining enabled panel (Vpn)
        ui.widgets.push(HitItem {
            rect: RectF { x: 10.0, y: 10.0, w: 38.0, h: 22.0 },
            action: WidgetAction::ToggleExpandedPanel(ExpandedPanel::Media),
        });
        let _ = ui.on_mouse_down(20.0, 20.0);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Vpn);

        // Cannot disable the very last enabled panel (Vpn)
        ui.widgets.clear();
        ui.widgets.push(HitItem {
            rect: RectF { x: 10.0, y: 10.0, w: 38.0, h: 22.0 },
            action: WidgetAction::ToggleExpandedPanel(ExpandedPanel::Vpn),
        });
        let (eff_last, _) = ui.on_mouse_down(20.0, 20.0);
        assert!(eff_last.is_empty());
        assert_eq!(ui.enabled_expanded_panels(), vec![ExpandedPanel::Vpn]);

        // Reset restores all 6 panels in default order
        ui.widgets.clear();
        ui.widgets.push(HitItem {
            rect: RectF { x: 10.0, y: 10.0, w: 52.0, h: 22.0 },
            action: WidgetAction::ResetExpandedPanels,
        });
        let (eff_rst, _) = ui.on_mouse_down(20.0, 20.0);
        assert!(eff_rst.iter().any(|e| matches!(e, UiEffect::SaveConfig)));
        assert_eq!(ui.enabled_expanded_panels(), ExpandedPanel::ALL.to_vec());
    }

    #[test]
    fn perf_monitor_records_sparkline_history_formats_net_and_opens_task_mgr() {
        let hw = HardwareProfile {
            detected_refresh_hz: 144,
            effective_fps_target: 144,
            effective_hit_test_hz: 60,
            cpu_cores: 8,
            total_ram_gb: 16.0,
            app_ram_mb: 12.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        for i in 1..=30u8 {
            ui.on_stats_update(SystemStats {
                cpu_percent: i,
                ram_percent: 40 + i,
                ram_total_gb: 16.0,
                net_rx_bps: 2 * 1024 * 1024,
                net_tx_bps: 512 * 1024,
                ..Default::default()
            });
        }
        assert_eq!(ui.cpu_history.len(), 24);
        assert_eq!(ui.cpu_history[0], 7);
        assert_eq!(ui.cpu_history[23], 30);
        assert_eq!(ui.ram_history.len(), 24);
        assert_eq!(format_net_speed(512), "512 B/s");
        assert_eq!(format_net_speed(1536), "1.5 KB/s");
        assert_eq!(format_net_speed(2 * 1024 * 1024), "2.0 MB/s");

        ui.widgets.push(HitItem {
            rect: RectF { x: 100.0, y: 10.0, w: 72.0, h: 20.0 },
            action: WidgetAction::OpenSystemMonitor,
        });
        let (eff, _) = ui.on_mouse_down(120.0, 15.0);
        assert!(eff.iter().any(|e| matches!(e, UiEffect::OpenSystemMonitor)));
    }
}
