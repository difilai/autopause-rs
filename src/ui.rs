//! Окно настроек и значок в трее — Win32 напрямую, без GUI-фреймворков.

use crate::audio::{self, IGNORE, THRESHOLD};
use crate::browser::{self, InstalledBrowser};
use crate::catalog;
use crate::config::{self, Config, APP_NAME};
use crate::i18n::{pick, Lang};
use crate::players::Player;
use crate::state::Shared;
use crate::smtc;
use crate::update;
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const WW: i32 = 360;
const WH: i32 = 580;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_REPO_URL: &str = "https://github.com/difilai/autopause-rs";
const APP_IDEA_URL: &str = "https://github.com/difilai/autopause-rs/issues/new?template=idea.yml";
const ROW_H: i32 = 20;
const ROWS_VISIBLE: usize = 6;
const LIST_TOP: i32 = 228;

const WM_APP_TRAY: u32 = WM_APP + 1;
const WM_APP_SHOW: u32 = WM_APP + 2;
const WM_APP_REFRESH: u32 = WM_APP + 3;
pub(crate) const WM_APP_UPDATE: u32 = WM_APP + 4;
pub(crate) const WM_APP_QUIT: u32 = WM_APP + 5;
const TRAY_UID: u32 = 1;

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static TRAY_ICON: AtomicIsize = AtomicIsize::new(0);
static UPDATE_HWND: AtomicIsize = AtomicIsize::new(0);
// исходные оконные процедуры полей ввода (нужны, чтобы пробрасывать колесо мыши родителю)
static EDIT_PROCS: Mutex<Vec<(usize, isize)>> = Mutex::new(Vec::new());

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

const BG: COLORREF = COLORREF(0x141212);
const CARD: COLORREF = COLORREF(0x1b1818);
const INPUT: COLORREF = COLORREF(0x252020);
const BORDER: COLORREF = COLORREF(0x33302c);
const FG: COLORREF = COLORREF(0xf1ecec);
const MUTED: COLORREF = COLORREF(0x8f8585);
const SOFT: COLORREF = COLORREF(0xbebec8);
const ACCENT: COLORREF = COLORREF(0x2d2dff);
const WHITE: COLORREF = COLORREF(0xffffff);
const GREEN: COLORREF = COLORREF(0x84dc3d);

// состояния наведения/нажатия и тёмное выпадающее меню
const HOVER: COLORREF = COLORREF(0x2e2626);
const PRESSED_BG: COLORREF = COLORREF(0x423636);
const ACCENT_HOVER: COLORREF = COLORREF(0x4646ff);
const ACCENT_PRESSED: COLORREF = COLORREF(0x1919c8);
const MENU_BG: COLORREF = COLORREF(0x211a1a);
const MENU_BORDER: COLORREF = COLORREF(0x544646);
const MENU_HOVER: COLORREF = COLORREF(0x3e3030);
const MENU_PRESSED: COLORREF = COLORREF(0x4d3c3c);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn wz(text: &str) -> Vec<u16> {
    let mut out = wide(text);
    out.push(0);
    out
}

fn rc(left: i32, top: i32, width: i32, height: i32) -> RECT {
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

const RECT_CONNECT: RECT = RECT { left: 196, top: 10, right: 300, bottom: 36 };
const RECT_CHECK: RECT = RECT { left: 126, top: 10, right: 192, bottom: 36 };
const RECT_PLAYER: RECT = RECT { left: 52, top: 66, right: 212, bottom: 92 };
const RECT_METHOD: RECT = RECT { left: 52, top: 100, right: 242, bottom: 126 };
const RECT_ENABLED: RECT = RECT { left: 254, top: 62, right: 346, bottom: 92 };
const RECT_AUTOSTART: RECT = RECT { left: 10, top: 504, right: 310, bottom: 532 };
const RECT_LIST: RECT = RECT { left: 20, top: LIST_TOP, right: 330, bottom: LIST_TOP + 120 };
const RECT_EDIT_POLL: RECT = RECT { left: 284, top: 398, right: 322, bottom: 422 };
const RECT_EDIT_PAUSE: RECT = RECT { left: 284, top: 426, right: 322, bottom: 450 };
const RECT_EDIT_RESUME: RECT = RECT { left: 284, top: 454, right: 322, bottom: 478 };
const RECT_SETTINGS: RECT = RECT { left: 316, top: 10, right: 346, bottom: 36 };
const RECT_BACK: RECT = RECT { left: 242, top: 10, right: 346, bottom: 36 };
const RECT_APP_LINK: RECT = RECT { left: 14, top: 526, right: 190, bottom: 556 };
const RECT_IDEA_LINK: RECT = RECT { left: 198, top: 526, right: 346, bottom: 556 };
const RECT_LANG_RU: RECT = RECT { left: 274, top: 502, right: 306, bottom: 524 };
const RECT_LANG_EN: RECT = RECT { left: 312, top: 502, right: 346, bottom: 524 };

// поля задержек: стрелки-степперы шагают на 0.5 с, колесо — на 0.1 с
const STEP_TOP: i32 = 398;
const STEP_PITCH: i32 = 28;
const STEP_X: i32 = 324;
const STEP_W: i32 = 22;
const STEP_H: i32 = 24;

fn step_column_rect(field: usize) -> RECT {
    rc(STEP_X, STEP_TOP + field as i32 * STEP_PITCH, STEP_W, STEP_H)
}

fn step_up_rect(field: usize) -> RECT {
    rc(STEP_X, STEP_TOP + field as i32 * STEP_PITCH, STEP_W, STEP_H / 2)
}

fn step_down_rect(field: usize) -> RECT {
    rc(
        STEP_X,
        STEP_TOP + field as i32 * STEP_PITCH + STEP_H / 2,
        STEP_W,
        STEP_H / 2,
    )
}

// На странице настроек сверху карточка аудио-фокуса, ниже — список плееров.
const CARD_TOP: i32 = 178;
const CARD_HEIGHT: i32 = 76;
const CARD_PITCH: i32 = 80;
const CARDS_VISIBLE: usize = 4;
const CARD_VIEW_H: i32 = CARD_PITCH * CARDS_VISIBLE as i32;

fn card_rect(index: usize) -> RECT {
    rc(14, CARD_TOP + index as i32 * CARD_PITCH, 332, CARD_HEIGHT)
}

fn lang_rect(lang: Lang) -> RECT {
    match lang {
        Lang::Ru => RECT_LANG_RU,
        Lang::En => RECT_LANG_EN,
    }
}

fn card_link_rect(index: usize) -> RECT {
    rc(282, CARD_TOP + index as i32 * CARD_PITCH + 5, 54, 22)
}

const DT_FLAGS: u32 = 0x0000; // DT_LEFT
const DT_NOPREFIX: u32 = 0x0800;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const DT_WORDBREAK: u32 = 0x0010;
const DT_END_ELLIPSIS: u32 = 0x8000;
const DT_CENTER: u32 = 0x0001;
const DT_RIGHT: u32 = 0x0002;

struct Fonts {
    title: HFONT,
    bold: HFONT,
    normal: HFONT,
    small: HFONT,
    small_bold: HFONT,
}

unsafe fn make_font(height: i32, weight: i32) -> HFONT {
    CreateFontW(
        height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        0,
        0,
        0,
        0,
        w!("Segoe UI"),
    )
}

unsafe fn fill(hdc: HDC, rect: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, rect, brush);
    let _ = DeleteObject(HGDIOBJ(brush.0));
}

unsafe fn text(
    hdc: HDC,
    value: &str,
    rect: &RECT,
    color: COLORREF,
    font: HFONT,
    flags: u32,
) {
    if value.is_empty() {
        return;
    }
    let mut data = wide(value);
    let old = SelectObject(hdc, HGDIOBJ(font.0));
    SetTextColor(hdc, color);
    SetBkMode(hdc, TRANSPARENT);
    let mut r = *rect;
    DrawTextW(hdc, &mut data, &mut r, DRAW_TEXT_FORMAT(flags));
    SelectObject(hdc, old);
}

unsafe fn round_rect(hdc: HDC, rect: &RECT, color: COLORREF, radius: i32) {
    let brush = CreateSolidBrush(color);
    let pen = CreatePen(PS_SOLID, 1, color);
    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, radius, radius);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn frame_rect(hdc: HDC, rect: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FrameRect(hdc, rect, brush);
    let _ = DeleteObject(HGDIOBJ(brush.0));
}

unsafe fn button(
    hdc: HDC,
    rect: &RECT,
    label: &str,
    bg: COLORREF,
    fg: COLORREF,
    font: HFONT,
) {
    round_rect(hdc, rect, bg, 5);
    text(hdc, label, rect, fg, font, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
}

unsafe fn triangle_down(hdc: HDC, rect: &RECT, color: COLORREF) {
    let cx = rect.right - 15;
    let cy = (rect.top + rect.bottom) / 2;
    let pts = [
        POINT { x: cx - 5, y: cy - 3 },
        POINT { x: cx + 5, y: cy - 3 },
        POINT { x: cx, y: cy + 4 },
    ];
    let brush = CreateSolidBrush(color);
    let pen = CreatePen(PS_SOLID, 1, color);
    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = Polygon(hdc, &pts);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn tiny_dot(hdc: HDC, rect: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    let pen = CreatePen(PS_SOLID, 1, color);
    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = Ellipse(hdc, rect.left, rect.top, rect.right, rect.bottom);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn spinner_arrow(hdc: HDC, rect: &RECT, up: bool, hovered: bool, pressed: bool) {
    let bg = if pressed {
        PRESSED_BG
    } else if hovered {
        HOVER
    } else {
        INPUT
    };
    fill(hdc, rect, bg);
    let cx = (rect.left + rect.right) / 2;
    let cy = (rect.top + rect.bottom) / 2;
    let pts = if up {
        [
            POINT { x: cx - 3, y: cy + 2 },
            POINT { x: cx + 3, y: cy + 2 },
            POINT { x: cx, y: cy - 3 },
        ]
    } else {
        [
            POINT { x: cx - 3, y: cy - 2 },
            POINT { x: cx + 3, y: cy - 2 },
            POINT { x: cx, y: cy + 3 },
        ]
    };
    let color = if hovered || pressed { WHITE } else { SOFT };
    let brush = CreateSolidBrush(color);
    let pen = CreatePen(PS_SOLID, 1, color);
    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = Polygon(hdc, &pts);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn dropdown(
    hdc: HDC,
    rect: &RECT,
    label: &str,
    font: HFONT,
    hovered: bool,
    pressed: bool,
    open: bool,
) {
    let bg = if pressed {
        PRESSED_BG
    } else if hovered || open {
        HOVER
    } else {
        INPUT
    };
    round_rect(hdc, rect, bg, 5);
    let inner = RECT {
        left: rect.left + 10,
        top: rect.top,
        right: rect.right - 24,
        bottom: rect.bottom,
    };
    text(hdc, label, &inner, FG, font, DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
    triangle_down(hdc, rect, if open || hovered { FG } else { MUTED });
}

/// Галочка рисуется линиями, а не символом «✓»: так она ровно по центру
/// квадратика и не зависит от шрифтовых подстановок.
unsafe fn check_mark(hdc: HDC, box_rect: &RECT) {
    let w = box_rect.right - box_rect.left;
    let h = box_rect.bottom - box_rect.top;
    let x = box_rect.left;
    let y = box_rect.top;
    let pts = [
        POINT { x: x + (w as f32 * 0.22) as i32, y: y + (h as f32 * 0.52) as i32 },
        POINT { x: x + (w as f32 * 0.42) as i32, y: y + (h as f32 * 0.72) as i32 },
        POINT { x: x + (w as f32 * 0.78) as i32, y: y + (h as f32 * 0.30) as i32 },
    ];
    let pen = CreatePen(PS_SOLID, 2, WHITE);
    let old = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = Polyline(hdc, &pts);
    SelectObject(hdc, old);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn checkbox(
    hdc: HDC,
    box_rect: RECT,
    checked: bool,
    label_rect: &RECT,
    label: &str,
    fonts: &Fonts,
    hovered: bool,
    pressed: bool,
) {
    let (bg, border) = if checked {
        if pressed {
            (ACCENT_PRESSED, ACCENT_PRESSED)
        } else if hovered {
            (ACCENT_HOVER, ACCENT_HOVER)
        } else {
            (ACCENT, ACCENT)
        }
    } else if pressed {
        (PRESSED_BG, MUTED)
    } else if hovered {
        (HOVER, MUTED)
    } else {
        (INPUT, BORDER)
    };
    fill(hdc, &box_rect, bg);
    frame_rect(hdc, &box_rect, border);
    if checked {
        check_mark(hdc, &box_rect);
    }
    text(
        hdc,
        label,
        label_rect,
        if hovered || pressed { WHITE } else { FG },
        fonts.normal,
        DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
}

fn fmt_num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s.is_empty() { "0".to_string() } else { s }
}

fn method_label(cfg: &Config, lang: Lang) -> &'static str {
    let key = cfg
        .players
        .smtc_cfg(&cfg.player)
        .map(|c| c.method.as_str())
        .unwrap_or("auto");
    match key {
        "pause" => pick(lang, "Пауза (медиа Windows)", "Pause (Windows media)"),
        "mute" => pick(lang, "Приглушение звука", "Mute audio"),
        _ => pick(lang, "Авто", "Auto"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Connect,
    Check,
    Player,
    Method,
    Enabled,
    Autostart,
    Row(usize),
    MenuItem(usize),
    Settings,
    Back,
    AppLink,
    IdeaLink,
    Language(Lang),
    PlayerLink(usize),
    Step(usize, bool),
    Browser,
    BrowserOpen(usize),
    DirectResume,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    Settings,
    Browser,
}

/// Текст-кнопка со сменой фона при наведении и нажатии.
unsafe fn text_button(
    hdc: HDC,
    rect: &RECT,
    label: &str,
    font: HFONT,
    hovered: bool,
    pressed: bool,
    accent_text: bool,
) {
    let bg = if pressed {
        PRESSED_BG
    } else if hovered {
        HOVER
    } else {
        INPUT
    };
    round_rect(hdc, rect, bg, 5);
    let fg = if accent_text {
        if hovered || pressed { ACCENT_HOVER } else { ACCENT }
    } else if hovered || pressed {
        WHITE
    } else {
        FG
    };
    text(hdc, label, rect, fg, font, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
}

unsafe fn open_url(hwnd: HWND, url: &str) {
    let file = wz(url);
    let _ = ShellExecuteW(
        hwnd,
        w!("open"),
        PCWSTR(file.as_ptr()),
        PCWSTR::null(),
        PCWSTR::null(),
        SW_SHOWNORMAL,
    );
}

unsafe fn gear_icon(hdc: HDC, rect: &RECT, bg: COLORREF, color: COLORREF) {
    let cx = (rect.left + rect.right) / 2;
    let cy = (rect.top + rect.bottom) / 2;
    let brush = CreateSolidBrush(bg);
    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
    // зубцы
    let tooth_pen = CreatePen(PS_SOLID, 3, color);
    let old_tooth = SelectObject(hdc, HGDIOBJ(tooth_pen.0));
    for i in 0..8 {
        let angle = i as f64 * std::f64::consts::FRAC_PI_4;
        let (s, c) = angle.sin_cos();
        let x1 = cx + (c * 5.5).round() as i32;
        let y1 = cy + (s * 5.5).round() as i32;
        let x2 = cx + (c * 9.0).round() as i32;
        let y2 = cy + (s * 9.0).round() as i32;
        let _ = MoveToEx(hdc, x1, y1, None);
        let _ = LineTo(hdc, x2, y2);
    }
    SelectObject(hdc, old_tooth);
    let _ = DeleteObject(HGDIOBJ(tooth_pen.0));
    // кольцо
    let ring_pen = CreatePen(PS_SOLID, 3, color);
    let old_pen = SelectObject(hdc, HGDIOBJ(ring_pen.0));
    let _ = Ellipse(hdc, cx - 6, cy - 6, cx + 6, cy + 6);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(HGDIOBJ(ring_pen.0));
    // ось
    let dot_brush = CreateSolidBrush(color);
    let old_dot = SelectObject(hdc, HGDIOBJ(dot_brush.0));
    let _ = Ellipse(hdc, cx - 2, cy - 2, cx + 2, cy + 2);
    SelectObject(hdc, old_dot);
    let _ = DeleteObject(HGDIOBJ(dot_brush.0));
    SelectObject(hdc, old_brush);
    let _ = DeleteObject(HGDIOBJ(brush.0));
}

const BROWSER_TOP: i32 = 184;
const BROWSER_ROW_H: i32 = 46;
const SETTINGS_BROWSER_CARD: RECT = RECT { left: 14, top: 104, right: 346, bottom: 154 };

fn browser_button_rect(index: usize) -> RECT {
    rc(250, BROWSER_TOP + index as i32 * BROWSER_ROW_H + 8, 92, 30)
}

fn direct_resume_rect(browser_count: usize) -> RECT {
    let top = (BROWSER_TOP + browser_count as i32 * BROWSER_ROW_H + 18).max(338);
    rc(14, top, 332, 64)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    Player,
    Method,
}

fn menu_len(kind: MenuKind) -> usize {
    match kind {
        MenuKind::Player => catalog::PLAYERS.len(),
        MenuKind::Method => 3,
    }
}

fn menu_items(kind: MenuKind, lang: Lang) -> Vec<(&'static str, &'static str)> {
    match kind {
        MenuKind::Player => catalog::PLAYERS
            .iter()
            .map(|def| (def.key, def.label(lang)))
            .collect(),
        MenuKind::Method => [
            ("auto", pick(lang, "Авто", "Auto")),
            ("pause", pick(lang, "Пауза (медиа Windows)", "Pause (Windows media)")),
            ("mute", pick(lang, "Приглушение звука", "Mute audio")),
        ]
        .to_vec(),
    }
}

fn menu_item_key(kind: MenuKind, index: usize) -> Option<&'static str> {
    match kind {
        MenuKind::Player => catalog::PLAYERS.get(index).map(|def| def.key),
        MenuKind::Method => ["auto", "pause", "mute"].get(index).copied(),
    }
}

const MENU_W: i32 = 220;
const MENU_ITEM_H: i32 = 26;
const MENU_PAD: i32 = 4;

fn menu_rect(kind: MenuKind) -> RECT {
    let (left, top) = match kind {
        MenuKind::Player => (RECT_PLAYER.left, RECT_PLAYER.bottom + 2),
        MenuKind::Method => (RECT_METHOD.left, RECT_METHOD.bottom + 2),
    };
    let height = MENU_PAD * 2 + MENU_ITEM_H * menu_len(kind) as i32;
    rc(left, top, MENU_W, height)
}

fn menu_item_rect(kind: MenuKind, index: usize) -> RECT {
    let menu = menu_rect(kind);
    let top = menu.top + MENU_PAD + index as i32 * MENU_ITEM_H;
    RECT {
        left: menu.left + MENU_PAD,
        top,
        right: menu.right - MENU_PAD,
        bottom: top + MENU_ITEM_H,
    }
}

struct Ui {
    shared: Arc<Shared>,
    hwnd: HWND,
    fonts: Fonts,
    brush_input: HBRUSH,
    edits: [HWND; 3],
    programs: BTreeSet<String>,
    peaks: HashMap<String, f32>,
    scroll: usize,
    cards_scroll: usize,
    cfg: Config,
    status: String,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    menu: Option<MenuKind>,
    tracking: bool,
    page: Page,
    browsers: Vec<InstalledBrowser>,
}

impl Ui {
    unsafe fn new(shared: Arc<Shared>, cfg: Config) -> Self {
        let brush_input = CreateSolidBrush(INPUT);
        let mut programs = BTreeSet::new();
        for name in &cfg.monitored {
            programs.insert(name.clone());
        }
        Self {
            shared,
            hwnd: HWND(std::ptr::null_mut()),
            fonts: Fonts {
                title: make_font(-16, 700),
                bold: make_font(-14, 700),
                normal: make_font(-13, 400),
                small: make_font(-12, 400),
                small_bold: make_font(-12, 700),
            },
            brush_input,
            edits: [HWND(std::ptr::null_mut()); 3],
            programs,
            peaks: HashMap::new(),
            scroll: 0,
            cards_scroll: 0,
            cfg,
            status: String::new(),
            hover: None,
            pressed: None,
            menu: None,
            tracking: false,
            page: Page::Main,
            browsers: browser::detect_browsers(),
        }
    }

    unsafe fn setup(&mut self, hwnd: HWND) {
        self.hwnd = hwnd;
        let values = [self.cfg.poll, self.cfg.pause_delay, self.cfg.resume_delay];
        let rects = [RECT_EDIT_POLL, RECT_EDIT_PAUSE, RECT_EDIT_RESUME];
        let module = GetModuleHandleW(None).unwrap_or_default();
        let instance = HINSTANCE(module.0);
        for i in 0..3 {
            let text = wz(&fmt_num(values[i]));
            // поля задержек живут на главном экране; на странице плеера скрываются
            let style = WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | 0x0080 | 0x0001);
            if let Ok(edit) = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                PCWSTR(text.as_ptr()),
                style,
                rects[i].left,
                rects[i].top,
                rects[i].right - rects[i].left,
                rects[i].bottom - rects[i].top,
                hwnd,
                HMENU(std::ptr::null_mut()),
                instance,
                None,
            ) {
                SendMessageW(
                    edit,
                    WM_SETFONT,
                    WPARAM(self.fonts.normal.0 as usize),
                    LPARAM(1),
                );
                // колесо над полем тоже должно менять значение, а не теряться в EDIT
                let old = GetWindowLongPtrW(edit, GWLP_WNDPROC);
                if let Ok(mut procs) = EDIT_PROCS.lock() {
                    procs.push((edit.0 as usize, old));
                }
                let new_proc = edit_wndproc as unsafe extern "system" fn(
                    HWND,
                    u32,
                    WPARAM,
                    LPARAM,
                ) -> LRESULT as usize as isize;
                let _ = SetWindowLongPtrW(edit, GWLP_WNDPROC, new_proc);
                self.edits[i] = edit;
            }
        }
        SetTimer(hwnd, 1, 700, None);
        // тёмная рамка окна (Windows 10 2004+ / 11)
        let value: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &value as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }

    unsafe fn tick(&mut self) {
        let scans = audio::scan_sessions(None, IGNORE);
        for name in scans.keys() {
            self.programs.insert(name.clone());
        }
        self.peaks = scans;
        self.cfg = self.shared.config.lock().unwrap().clone();
        self.status = self.shared.status.lock().unwrap().clone();
        let _ = InvalidateRect(self.hwnd, None, false);
    }

    unsafe fn on_paint(&mut self, hwnd: HWND) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, client.right.max(1), client.bottom.max(1));
        let old = SelectObject(mem, HGDIOBJ(bmp.0));
        self.paint(mem, client.right, client.bottom);
        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem);
        let _ = EndPaint(hwnd, &ps);
    }

    unsafe fn paint(&mut self, hdc: HDC, width: i32, height: i32) {
        fill(hdc, &rc(0, 0, width, height), BG);

        let lang = Lang::from_code(&self.cfg.language);
        let player = Player::new(&self.cfg);
        let connected = player.connected();
        let hover = self.hover;
        let pressed = self.pressed;
        let is_hover = |h: Hit| hover == Some(h);
        let is_press = |h: Hit| pressed == Some(h) && hover == Some(h);

        // ----- шапка -----
        fill(hdc, &rc(14, 14, 3, 18), ACCENT);
        text(hdc, "AutoPause", &rc(24, 6, 150, 30), FG, self.fonts.title, DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        if self.page == Page::Main {
            let check_bg = if is_press(Hit::Check) {
                PRESSED_BG
            } else if is_hover(Hit::Check) {
                HOVER
            } else {
                INPUT
            };
            button(hdc, &RECT_CHECK, pick(lang, "Связь", "Check"), check_bg, FG, self.fonts.normal);
            let connect_bg = if is_press(Hit::Connect) {
                ACCENT_PRESSED
            } else if is_hover(Hit::Connect) {
                ACCENT_HOVER
            } else {
                ACCENT
            };
            button(hdc, &RECT_CONNECT, pick(lang, "Подключить", "Connect"), connect_bg, WHITE, self.fonts.normal);
            let gear_hot = is_hover(Hit::Settings) || is_press(Hit::Settings);
            let gear_bg = if is_press(Hit::Settings) {
                PRESSED_BG
            } else if is_hover(Hit::Settings) {
                HOVER
            } else {
                BG
            };
            if gear_hot {
                round_rect(hdc, &RECT_SETTINGS, gear_bg, 5);
            }
            gear_icon(hdc, &RECT_SETTINGS, gear_bg, if gear_hot { WHITE } else { MUTED });
        } else {
            text_button(
                hdc,
                &RECT_BACK,
                pick(lang, "Назад", "Back"),
                self.fonts.normal,
                is_hover(Hit::Back),
                is_press(Hit::Back),
                false,
            );
        }

        let conn_text = if connected {
            match player.detail(lang) {
                Some(detail) => format!(
                    "{}: {} ({})",
                    pick(lang, "● Подключено", "● Connected"),
                    player.label(lang),
                    detail
                ),
                None => format!(
                    "{}: {}",
                    pick(lang, "● Подключено", "● Connected"),
                    player.label(lang)
                ),
            }
        } else {
            pick(lang, "● Не подключено", "● Not connected").to_string()
        };
        text(
            hdc,
            &conn_text,
            &rc(14, 42, 332, 18),
            if connected { GREEN } else { ACCENT },
            self.fonts.small_bold,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        if self.page == Page::Main {
            // ----- плеер -----
            text(hdc, pick(lang, "Плеер", "Player"), &rc(14, 66, 38, 26), MUTED, self.fonts.small, DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            dropdown(
                hdc,
                &RECT_PLAYER,
                player.label(lang),
                self.fonts.normal,
                is_hover(Hit::Player),
                is_press(Hit::Player),
                self.menu == Some(MenuKind::Player),
            );
            checkbox(
                hdc,
                rc(258, 70, 14, 14),
                self.cfg.enabled,
                &rc(276, 66, 70, 26),
                pick(lang, "Слежение", "Monitoring"),
                &self.fonts,
                is_hover(Hit::Enabled),
                is_press(Hit::Enabled),
            );

            if catalog::by_key(&self.cfg.player).map(|d| d.is_smtc()).unwrap_or(false) {
                text(hdc, pick(lang, "Метод", "Method"), &rc(14, 100, 38, 26), MUTED, self.fonts.small, DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                dropdown(
                    hdc,
                    &RECT_METHOD,
                    method_label(&self.cfg, lang),
                    self.fonts.normal,
                    is_hover(Hit::Method),
                    is_press(Hit::Method),
                    self.menu == Some(MenuKind::Method),
                );
            }

            if !connected {
                text(
                    hdc,
                    &player.hint(lang),
                    &rc(14, 134, 332, 60),
                    MUTED,
                    self.fonts.small,
                    DT_WORDBREAK | DT_NOPREFIX,
                );
            } else if self.cfg.enabled {
                text(
                    hdc,
                    pick(lang, "● Слежение активно", "● Monitoring is active"),
                    &rc(14, 138, 332, 26),
                    GREEN,
                    self.fonts.title,
                    DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                text(
                    hdc,
                    pick(lang, "Пауза при звуке в отмеченных программах", "Pauses when checked programs make sound"),
                    &rc(14, 166, 332, 22),
                    SOFT,
                    self.fonts.normal,
                    DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            } else {
                text(
                    hdc,
                    pick(lang, "● Слежение выключено", "● Monitoring is off"),
                    &rc(14, 138, 332, 26),
                    MUTED,
                    self.fonts.title,
                    DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                text(
                    hdc,
                    pick(lang, "Включите слежение, чтобы пауза работала.", "Turn monitoring on to enable pausing."),
                    &rc(14, 166, 332, 22),
                    MUTED,
                    self.fonts.normal,
                    DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }

            // ----- программы -----
            text(hdc, pick(lang, "ПРОГРАММЫ", "PROGRAMS"), &rc(14, 200, 200, 16), MUTED, self.fonts.small_bold, DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            fill(hdc, &rc(14, 220, 332, 130), CARD);
            frame_rect(hdc, &rc(14, 220, 332, 130), BORDER);

            let total = self.programs.len();
            let names: Vec<&String> = self.programs.iter().skip(self.scroll).take(ROWS_VISIBLE).collect();
            for (i, name) in names.iter().enumerate() {
                let y = LIST_TOP + i as i32 * ROW_H;
                let index = self.scroll + i;
                let row_hover = is_hover(Hit::Row(index));
                let row_press = is_press(Hit::Row(index));
                if row_hover || row_press {
                    fill(hdc, &rc(17, y, 310, ROW_H), if row_press { PRESSED_BG } else { HOVER });
                }
                let checked = self.cfg.monitored.iter().any(|m| m == *name);
                let box_rect = rc(20, y + 4, 12, 12);
                let (bg, border) = if checked {
                    if row_press {
                        (ACCENT_PRESSED, ACCENT_PRESSED)
                    } else if row_hover {
                        (ACCENT_HOVER, ACCENT_HOVER)
                    } else {
                        (ACCENT, ACCENT)
                    }
                } else if row_press {
                    (PRESSED_BG, MUTED)
                } else if row_hover {
                    (HOVER, MUTED)
                } else {
                    (INPUT, BORDER)
                };
                fill(hdc, &box_rect, bg);
                frame_rect(hdc, &box_rect, border);
                if checked {
                    check_mark(hdc, &box_rect);
                }
                text(
                    hdc,
                    name,
                    &rc(38, y, 232, 20),
                    FG,
                    self.fonts.normal,
                    DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
                let peak = self.peaks.get(*name).copied().unwrap_or(0.0);
                if peak > THRESHOLD {
                    text(
                        hdc,
                        pick(lang, "● звук", "● sound"),
                        &rc(272, y, 54, 20),
                        GREEN,
                        self.fonts.small_bold,
                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                }
            }
            if total > ROWS_VISIBLE {
                fill(hdc, &rc(330, LIST_TOP, 4, 120), INPUT);
                let track = 120.0f64;
                let thumb = (track * ROWS_VISIBLE as f64 / total as f64).max(18.0);
                let max_scroll = total - ROWS_VISIBLE;
                let pos = if max_scroll > 0 {
                    (track - thumb) * (self.scroll as f64 / max_scroll as f64)
                } else {
                    0.0
                };
                fill(hdc, &rc(330, LIST_TOP + pos as i32, 4, thumb as i32), MUTED);
            }
            text(
                hdc,
                pick(lang, "Программа появляется в списке после первого звука в ней.", "Programs appear in the list after they first make a sound."),
                &rc(14, 352, 332, 16),
                MUTED,
                self.fonts.small,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            // ----- настройки -----
            text(hdc, pick(lang, "НАСТРОЙКИ", "SETTINGS"), &rc(14, 376, 200, 16), MUTED, self.fonts.small_bold, DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            let labels = [
                pick(lang, "Проверять каждые, сек", "Check every, sec"),
                pick(lang, "Пауза через, сек", "Pause after, sec"),
                pick(lang, "Продолжить через, сек", "Resume after, sec"),
            ];
            for (i, label) in labels.iter().enumerate() {
                let top = STEP_TOP + i as i32 * STEP_PITCH;
                text(
                    hdc,
                    label,
                    &rc(14, top, 250, 24),
                    FG,
                    self.fonts.normal,
                    DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }
            for i in 0..3 {
                spinner_arrow(
                    hdc,
                    &step_up_rect(i),
                    true,
                    is_hover(Hit::Step(i, true)),
                    is_press(Hit::Step(i, true)),
                );
                spinner_arrow(
                    hdc,
                    &step_down_rect(i),
                    false,
                    is_hover(Hit::Step(i, false)),
                    is_press(Hit::Step(i, false)),
                );
                frame_rect(hdc, &step_column_rect(i), BORDER);
            }
            text(
                hdc,
                pick(lang, "Чем реже проверка, тем меньше нагрузка.", "The less often we check, the lower the load."),
                &rc(14, 486, 332, 16),
                MUTED,
                self.fonts.small,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            checkbox(
                hdc,
                rc(14, 512, 14, 14),
                self.cfg.autostart,
                &rc(32, 508, 280, 24),
                pick(lang, "Запускать вместе с Windows", "Launch with Windows"),
                &self.fonts,
                is_hover(Hit::Autostart),
                is_press(Hit::Autostart),
            );
            text(
                hdc,
                &self.status,
                &rc(14, 542, 332, 32),
                MUTED,
                self.fonts.small,
                DT_WORDBREAK | DT_NOPREFIX,
            );
        } else if self.page == Page::Settings {
            // ----- страница «Плееры»: только справка; список прокручивается колесом -----
            fill(hdc, &rc(14, 78, 3, 18), ACCENT);
            text(
                hdc,
                pick(lang, "Настройки", "Settings"),
                &rc(24, 70, 220, 30),
                FG,
                self.fonts.title,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            // ----- аудио-фокус в браузере (вход в страницу «Браузер») -----
            let browser_hover = is_hover(Hit::Browser);
            let browser_press = is_press(Hit::Browser);
            let browser_card_bg = if browser_press {
                PRESSED_BG
            } else if browser_hover {
                HOVER
            } else {
                CARD
            };
            fill(hdc, &SETTINGS_BROWSER_CARD, browser_card_bg);
            frame_rect(
                hdc,
                &SETTINGS_BROWSER_CARD,
                if browser_hover { ACCENT } else { BORDER },
            );
            text(
                hdc,
                pick(lang, "Аудио-фокус в браузере", "Browser audio focus"),
                &rc(24, 108, 238, 22),
                if browser_hover { WHITE } else { FG },
                self.fonts.bold,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            text(
                hdc,
                pick(
                    lang,
                    "Вкладки уступают звук друг другу и музыке",
                    "Tabs yield audio to each other and to music",
                ),
                &rc(24, 130, 242, 18),
                SOFT,
                self.fonts.small,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            let open_hover = is_hover(Hit::Browser) || is_press(Hit::Browser);
            let open_bg = if browser_press {
                ACCENT_PRESSED
            } else if open_hover {
                ACCENT_HOVER
            } else {
                ACCENT
            };
            button(
                hdc,
                &rc(270, 114, 64, 30),
                pick(lang, "Открыть", "Open"),
                open_bg,
                WHITE,
                self.fonts.small_bold,
            );
            text(
                hdc,
                pick(lang, "ПЛЕЕРЫ", "PLAYERS"),
                &rc(14, 160, 200, 16),
                MUTED,
                self.fonts.small_bold,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            let total_players = catalog::PLAYERS.len();
            let max_scroll = total_players.saturating_sub(CARDS_VISIBLE);
            let first_card = self.cards_scroll.min(max_scroll);
            let visible_cards = CARDS_VISIBLE.min(total_players.saturating_sub(first_card));
            for pos in 0..visible_cards {
                let index = first_card + pos;
                let def = &catalog::PLAYERS[index];
                let card = card_rect(pos);
                let selected = self.cfg.player == def.key;
                fill(hdc, &card, CARD);
                frame_rect(hdc, &card, BORDER);
                tiny_dot(
                    hdc,
                    &rc(24, card.top + 12, 6, 6),
                    if selected { ACCENT } else { MUTED },
                );
                text(
                    hdc,
                    def.label(lang),
                    &rc(36, card.top + 5, 228, 22),
                    if selected { WHITE } else { FG },
                    self.fonts.bold,
                    DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
                text(
                    hdc,
                    def.info(lang),
                    &rc(24, card.top + 28, 288, 30),
                    SOFT,
                    self.fonts.small,
                    DT_WORDBREAK | DT_NOPREFIX,
                );
                text(
                    hdc,
                    def.phone_text(lang),
                    &rc(24, card.top + 58, 288, 16),
                    if def.phone { GREEN } else { MUTED },
                    if def.phone { self.fonts.small_bold } else { self.fonts.small },
                    DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                let link = card_link_rect(pos);
                let link_bg = if is_press(Hit::PlayerLink(index)) {
                    PRESSED_BG
                } else if is_hover(Hit::PlayerLink(index)) {
                    HOVER
                } else {
                    INPUT
                };
                button(
                    hdc,
                    &link,
                    if def.url.contains("github.com") {
                        "GitHub"
                    } else {
                        pick(lang, "Сайт", "Site")
                    },
                    link_bg,
                    if is_hover(Hit::PlayerLink(index)) { WHITE } else { FG },
                    self.fonts.small_bold,
                );
            }
            if max_scroll > 0 {
                fill(hdc, &rc(350, CARD_TOP, 4, CARD_VIEW_H), INPUT);
                let track_h = CARD_VIEW_H as f64;
                let thumb = (track_h * CARDS_VISIBLE as f64 / total_players as f64).max(24.0);
                let pos = (track_h - thumb) * (first_card as f64 / max_scroll as f64);
                fill(hdc, &rc(350, CARD_TOP + pos as i32, 4, thumb as i32), MUTED);
            }

            let version_text = if lang == Lang::En {
                format!("Version {}", APP_VERSION)
            } else {
                format!("Версия {}", APP_VERSION)
            };
            text(
                hdc,
                &version_text,
                &rc(14, 504, 150, 20),
                MUTED,
                self.fonts.small,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            text(
                hdc,
                pick(lang, "Язык", "Language"),
                &rc(166, 504, 100, 20),
                MUTED,
                self.fonts.small,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            for language in [Lang::Ru, Lang::En] {
                let rect = lang_rect(language);
                let selected = lang == language;
                let hovered = is_hover(Hit::Language(language));
                let pressed = is_press(Hit::Language(language));
                let bg = if selected {
                    if pressed {
                        ACCENT_PRESSED
                    } else if hovered {
                        ACCENT_HOVER
                    } else {
                        ACCENT
                    }
                } else if pressed {
                    PRESSED_BG
                } else if hovered {
                    HOVER
                } else {
                    INPUT
                };
                round_rect(hdc, &rect, bg, 4);
                text(
                    hdc,
                    if language == Lang::En { "EN" } else { "RU" },
                    &rect,
                    if selected || hovered { WHITE } else { FG },
                    self.fonts.small_bold,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }

            let app_bg = if is_press(Hit::AppLink) {
                PRESSED_BG
            } else if is_hover(Hit::AppLink) {
                HOVER
            } else {
                INPUT
            };
            button(
                hdc,
                &RECT_APP_LINK,
                pick(lang, "Проект на GitHub", "Project on GitHub"),
                app_bg,
                if is_hover(Hit::AppLink) { WHITE } else { FG },
                self.fonts.normal,
            );
            let idea_bg = if is_press(Hit::IdeaLink) {
                ACCENT_PRESSED
            } else if is_hover(Hit::IdeaLink) {
                ACCENT_HOVER
            } else {
                ACCENT
            };
            button(
                hdc,
                &RECT_IDEA_LINK,
                pick(lang, "Предложить идею", "Suggest an idea"),
                idea_bg,
                WHITE,
                self.fonts.normal,
            );

        } else {
            self.paint_browser_page(hdc, lang, hover, pressed);
        }

        // ----- выпадающее меню поверх всего -----
        if let Some(kind) = self.menu {
            let menu = menu_rect(kind);
            fill(hdc, &menu, MENU_BG);
            frame_rect(hdc, &menu, MENU_BORDER);
            let current = match kind {
                MenuKind::Player => self.cfg.player.clone(),
                MenuKind::Method => self
                    .cfg
                    .players
                    .smtc_cfg(&self.cfg.player)
                    .map(|cfg| cfg.method.clone())
                    .unwrap_or_default(),
            };
            let items = menu_items(kind, lang);
            for (i, (key, label)) in items.iter().enumerate() {
                let item = menu_item_rect(kind, i);
                if is_press(Hit::MenuItem(i)) {
                    fill(hdc, &item, MENU_PRESSED);
                } else if is_hover(Hit::MenuItem(i)) {
                    fill(hdc, &item, MENU_HOVER);
                }
                let selected = *key == current;
                let text_rect = RECT {
                    left: item.left + 10,
                    top: item.top,
                    right: item.right - 26,
                    bottom: item.bottom,
                };
                text(
                    hdc,
                    label,
                    &text_rect,
                    if selected { WHITE } else { FG },
                    self.fonts.normal,
                    DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                if selected {
                    let dot = rc(item.right - 18, item.top + 10, 6, 6);
                    let brush = CreateSolidBrush(ACCENT);
                    let pen = CreatePen(PS_SOLID, 1, ACCENT);
                    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
                    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
                    let _ = Ellipse(hdc, dot.left, dot.top, dot.right, dot.bottom);
                    SelectObject(hdc, old_brush);
                    SelectObject(hdc, old_pen);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                    let _ = DeleteObject(HGDIOBJ(pen.0));
                }
            }
        }
    }

    unsafe fn paint_browser_page(
        &self,
        hdc: HDC,
        lang: Lang,
        hover: Option<Hit>,
        pressed: Option<Hit>,
    ) {
        fill(hdc, &rc(14, 78, 3, 18), ACCENT);
        text(
            hdc,
            pick(lang, "Браузер", "Browser"),
            &rc(24, 70, 240, 30),
            FG,
            self.fonts.title,
            DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        text(
            hdc,
            pick(
                lang,
                "Выберите браузер — откроется инструкция по расширению. Оно научит вкладки уступать звук друг другу и музыке.",
                "Choose a browser — its extension instructions will open. The extension makes tabs yield audio to each other and to your music.",
            ),
            &rc(14, 104, 332, 54),
            SOFT,
            self.fonts.small,
            DT_WORDBREAK | DT_NOPREFIX,
        );
        text(
            hdc,
            pick(lang, "УСТАНОВЛЕННЫЕ БРАУЗЕРЫ", "INSTALLED BROWSERS"),
            &rc(14, 162, 332, 16),
            MUTED,
            self.fonts.small_bold,
            DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        if self.browsers.is_empty() {
            fill(hdc, &rc(14, BROWSER_TOP, 332, 54), CARD);
            frame_rect(hdc, &rc(14, BROWSER_TOP, 332, 54), BORDER);
            text(
                hdc,
                pick(
                    lang,
                    "Установленные браузеры не найдены.",
                    "No installed browsers found.",
                ),
                &rc(24, BROWSER_TOP, 312, 54),
                SOFT,
                self.fonts.normal,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
        for (index, item) in self.browsers.iter().enumerate() {
            let top = BROWSER_TOP + index as i32 * BROWSER_ROW_H;
            let card = rc(14, top, 332, 42);
            fill(hdc, &card, CARD);
            frame_rect(hdc, &card, BORDER);
            let connected = item.is_connected();
            tiny_dot(hdc, &rc(24, top + 13, 7, 7), if connected { GREEN } else { MUTED });
            text(
                hdc,
                item.label(lang),
                &rc(38, top + 4, 208, 22),
                FG,
                self.fonts.bold,
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            text(
                hdc,
                if connected {
                    pick(lang, "Расширение подключено", "Extension connected")
                } else {
                    pick(lang, "Расширение не подключено", "Extension not connected")
                },
                &rc(38, top + 23, 208, 16),
                if connected { GREEN } else { MUTED },
                if connected { self.fonts.small_bold } else { self.fonts.small },
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            let hit = Hit::BrowserOpen(index);
            let hovered = hover == Some(hit);
            let press = pressed == Some(hit) && hovered;
            let bg = if press {
                ACCENT_PRESSED
            } else if hovered {
                ACCENT_HOVER
            } else {
                ACCENT
            };
            button(
                hdc,
                &browser_button_rect(index),
                pick(lang, "Открыть", "Open"),
                bg,
                WHITE,
                self.fonts.small_bold,
            );
        }
        let toggle = direct_resume_rect(self.browsers.len());
        fill(hdc, &rc(toggle.left, toggle.top - 10, 332, 1), BORDER);
        checkbox(
            hdc,
            rc(toggle.left, toggle.top + 2, 14, 14),
            self.cfg.browser_direct_resume,
            &rc(toggle.left + 18, toggle.top - 2, 302, 24),
            pick(
                lang,
                "После вкладки сразу музыка",
                "Music after a tab ends",
            ),
            &self.fonts,
            hover == Some(Hit::DirectResume),
            pressed == Some(Hit::DirectResume),
        );
        text(
            hdc,
            pick(
                lang,
                "Не возвращаться к прошлой вкладке: TikTok закончился — включается музыка.",
                "Don't return to the previous tab: when TikTok ends, music starts again.",
            ),
            &rc(toggle.left + 18, toggle.top + 26, 302, 36),
            MUTED,
            self.fonts.small,
            DT_WORDBREAK | DT_NOPREFIX,
        );
        let note_top = (toggle.top + 70).max(500);
        text(
            hdc,
            pick(
                lang,
                "После установки расширение подключится само. Оно нужно, чтобы вкладки уступали звук друг другу. Без него пауза музыки работает по списку «Программы».",
                "After installation the extension connects by itself. It lets tabs yield audio to each other. Without it, music pausing still works via the “Programs” list.",
            ),
            &rc(14, note_top, 332, 62),
            MUTED,
            self.fonts.small,
            DT_WORDBREAK | DT_NOPREFIX,
        );
    }

    unsafe fn hit(&self, rect: &RECT, x: i32, y: i32) -> bool {
        x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
    }

    unsafe fn hit_at(&self, x: i32, y: i32) -> Option<Hit> {
        if let Some(kind) = self.menu {
            for i in 0..menu_len(kind) {
                if self.hit(&menu_item_rect(kind, i), x, y) {
                    return Some(Hit::MenuItem(i));
                }
            }
            return None;
        }
        if self.page == Page::Settings {
            if self.hit(&RECT_BACK, x, y) {
                return Some(Hit::Back);
            }
            let total_players = catalog::PLAYERS.len();
            let max_scroll = total_players.saturating_sub(CARDS_VISIBLE);
            let first_card = self.cards_scroll.min(max_scroll);
            let visible_cards = CARDS_VISIBLE.min(total_players.saturating_sub(first_card));
            for pos in 0..visible_cards {
                if self.hit(&card_link_rect(pos), x, y) {
                    return Some(Hit::PlayerLink(first_card + pos));
                }
            }
            if self.hit(&RECT_APP_LINK, x, y) {
                return Some(Hit::AppLink);
            }
            if self.hit(&RECT_IDEA_LINK, x, y) {
                return Some(Hit::IdeaLink);
            }
            for language in [Lang::Ru, Lang::En] {
                if self.hit(&lang_rect(language), x, y) {
                    return Some(Hit::Language(language));
                }
            }
            if self.hit(&SETTINGS_BROWSER_CARD, x, y) {
                return Some(Hit::Browser);
            }
            return None;
        }
        if self.page == Page::Browser {
            if self.hit(&RECT_BACK, x, y) {
                return Some(Hit::Back);
            }
            for index in 0..self.browsers.len() {
                if self.hit(&browser_button_rect(index), x, y) {
                    return Some(Hit::BrowserOpen(index));
                }
            }
            if self.hit(&direct_resume_rect(self.browsers.len()), x, y) {
                return Some(Hit::DirectResume);
            }
            return None;
        }
        if self.hit(&RECT_SETTINGS, x, y) {
            return Some(Hit::Settings);
        }
        if self.hit(&RECT_CHECK, x, y) {
            return Some(Hit::Check);
        }
        if self.hit(&RECT_CONNECT, x, y) {
            return Some(Hit::Connect);
        }
        if self.hit(&RECT_PLAYER, x, y) {
            return Some(Hit::Player);
        }
        if catalog::by_key(&self.cfg.player).map(|d| d.is_smtc()).unwrap_or(false)
            && self.hit(&RECT_METHOD, x, y)
        {
            return Some(Hit::Method);
        }
        if self.hit(&RECT_ENABLED, x, y) {
            return Some(Hit::Enabled);
        }
        if self.hit(&RECT_AUTOSTART, x, y) {
            return Some(Hit::Autostart);
        }
        for field in 0..3 {
            if self.hit(&step_up_rect(field), x, y) {
                return Some(Hit::Step(field, true));
            }
            if self.hit(&step_down_rect(field), x, y) {
                return Some(Hit::Step(field, false));
            }
        }
        if self.hit(&RECT_LIST, x, y) {
            let row = ((y - LIST_TOP) / ROW_H) as usize;
            let index = self.scroll + row;
            if index < self.programs.len() {
                return Some(Hit::Row(index));
            }
        }
        None
    }

    unsafe fn set_page(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        // сохраняем введённые значения при уходе с любой страницы
        for i in 0..3 {
            let edit = self.edits[i];
            if !edit.0.is_null() {
                self.on_edit_commit(edit);
            }
        }
        if page == Page::Settings {
            self.cards_scroll = 0;
        }
        if page == Page::Browser {
            self.browsers = browser::detect_browsers();
        }
        self.page = page;
        let values = [self.cfg.poll, self.cfg.pause_delay, self.cfg.resume_delay];
        let rects = [RECT_EDIT_POLL, RECT_EDIT_PAUSE, RECT_EDIT_RESUME];
        for i in 0..3 {
            let edit = self.edits[i];
            if edit.0.is_null() {
                continue;
            }
            if page == Page::Main {
                let text = wz(&fmt_num(values[i]));
                let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
                let r = rects[i];
                let _ = MoveWindow(edit, r.left, r.top, r.right - r.left, r.bottom - r.top, true);
                let _ = ShowWindow(edit, SW_SHOW);
            } else {
                let _ = ShowWindow(edit, SW_HIDE);
            }
        }
        self.hover = None;
        self.pressed = None;
        self.close_menu();
        self.redraw();
    }

    unsafe fn on_mouse_move(&mut self, lparam: LPARAM) {
        if !self.tracking {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);
            self.tracking = true;
        }
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        let new_hover = self.hit_at(x, y);
        if new_hover != self.hover {
            self.hover = new_hover;
            self.redraw();
        }
    }

    unsafe fn on_mouse_leave(&mut self) {
        self.tracking = false;
        if self.hover.is_some() {
            self.hover = None;
            self.redraw();
        }
    }

    unsafe fn on_lbutton_down(&mut self, lparam: LPARAM) {
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        let hit = self.hit_at(x, y);
        if self.menu.is_some() {
            if let Some(h @ Hit::MenuItem(_)) = hit {
                self.pressed = Some(h);
            } else {
                // клик мимо меню (в том числе по самой кнопке) — закрываем
                self.close_menu();
            }
            self.redraw();
            return;
        }
        self.pressed = hit;
        self.redraw();
    }

    unsafe fn on_lbutton_up(&mut self, lparam: LPARAM) {
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        let hit = self.hit_at(x, y);
        let pressed = self.pressed.take();
        if self.menu.is_some() {
            if let (Some(Hit::MenuItem(i)), Some(Hit::MenuItem(j))) = (pressed, hit) {
                if i == j {
                    self.apply_menu_item(i);
                }
            }
            self.close_menu();
            self.redraw();
            return;
        }
        if let (Some(p), Some(h)) = (pressed, hit) {
            if p == h {
                self.activate(h);
            }
        }
        self.redraw();
    }

    unsafe fn activate(&mut self, hit: Hit) {
        match hit {
            Hit::Connect => self.start_connect(),
            Hit::Check => self.start_check(),
            Hit::Player => self.open_menu(MenuKind::Player),
            Hit::Method => self.open_menu(MenuKind::Method),
            Hit::Step(field, up) => self.change_delay(field, if up { 0.5 } else { -0.5 }),
            Hit::Enabled => {
                let mut cfg = self.shared.config.lock().unwrap();
                cfg.enabled = !cfg.enabled;
                let _ = config::save(&cfg);
                self.cfg = cfg.clone();
            }
            Hit::Autostart => {
                let mut cfg = self.shared.config.lock().unwrap();
                cfg.autostart = !cfg.autostart;
                let _ = crate::autostart::set(cfg.autostart);
                let _ = config::save(&cfg);
                self.cfg = cfg.clone();
            }
            Hit::Row(index) => {
                if let Some(name) = self.programs.iter().nth(index).cloned() {
                    let mut cfg = self.shared.config.lock().unwrap();
                    if let Some(pos) = cfg.monitored.iter().position(|n| *n == name) {
                        cfg.monitored.remove(pos);
                    } else {
                        cfg.monitored.push(name);
                    }
                    let _ = config::save(&cfg);
                    self.cfg = cfg.clone();
                }
            }
            Hit::Settings => self.set_page(Page::Settings),
            Hit::Browser => self.set_page(Page::Browser),
            Hit::DirectResume => {
                let mut cfg = self.shared.config.lock().unwrap();
                cfg.browser_direct_resume = !cfg.browser_direct_resume;
                browser::set_direct_resume(cfg.browser_direct_resume);
                let _ = config::save(&cfg);
                self.cfg = cfg.clone();
            }
            Hit::BrowserOpen(index) => {
                if let Some(item) = self.browsers.get(index) {
                    let url = item.help_url(Lang::from_code(&self.cfg.language));
                    if browser::open_in_browser(item, &url).is_err() {
                        open_url(self.hwnd, &url);
                    }
                }
            }
            Hit::Back => {
                if self.page == Page::Browser {
                    self.set_page(Page::Settings);
                } else {
                    self.set_page(Page::Main);
                }
            }
            Hit::AppLink => open_url(self.hwnd, APP_REPO_URL),
            Hit::IdeaLink => open_url(self.hwnd, APP_IDEA_URL),
            Hit::PlayerLink(index) => {
                if let Some(def) = catalog::PLAYERS.get(index) {
                    open_url(self.hwnd, def.url);
                }
            }
            Hit::Language(language) => {
                if Lang::from_code(&self.cfg.language) != language {
                    let mut cfg = self.shared.config.lock().unwrap();
                    cfg.language = language.code().to_string();
                    let _ = config::save(&cfg);
                    self.cfg = cfg.clone();
                    drop(cfg);
                    self.shared.status.lock().unwrap().clear();
                }
            }
            Hit::MenuItem(_) => {}
        }
    }

    unsafe fn open_menu(&mut self, kind: MenuKind) {
        if self.menu == Some(kind) {
            self.close_menu();
            return;
        }
        self.menu = Some(kind);
        self.pressed = None;
        self.hover = None;
        let _ = SetCapture(self.hwnd);
        self.redraw();
    }

    unsafe fn close_menu(&mut self) {
        if self.menu.take().is_some() {
            let _ = ReleaseCapture();
            self.pressed = None;
            self.hover = None;
        }
    }

    unsafe fn apply_menu_item(&mut self, index: usize) {
        let Some(kind) = self.menu else {
            return;
        };
        let Some(key) = menu_item_key(kind, index) else {
            return;
        };
        let mut cfg = self.shared.config.lock().unwrap();
        match kind {
            MenuKind::Player => {
                cfg.player = key.to_string();
                self.shared.status.lock().unwrap().clear();
            }
            MenuKind::Method => {
                let player_key = cfg.player.clone();
                if let Some(player_cfg) = cfg.players.smtc_cfg_mut(&player_key) {
                    player_cfg.method = key.to_string();
                }
            }
        }
        let _ = config::save(&cfg);
        self.cfg = cfg.clone();
    }

    unsafe fn change_delay(&mut self, field: usize, delta: f64) {
        // сначала фиксируем то, что пользователь мог напечатать в полях
        for i in 0..3 {
            let edit = self.edits[i];
            if !edit.0.is_null() {
                self.on_edit_commit(edit);
            }
        }
        let mut cfg = self.shared.config.lock().unwrap();
        let (current, lo, hi) = match field {
            0 => (cfg.poll, 0.2, 5.0),
            1 => (cfg.pause_delay, 0.0, 10.0),
            _ => (cfg.resume_delay, 0.0, 30.0),
        };
        let value = (((current + delta) * 100.0).round() / 100.0).clamp(lo, hi);
        match field {
            0 => cfg.poll = value,
            1 => cfg.pause_delay = value,
            _ => cfg.resume_delay = value,
        }
        let _ = config::save(&cfg);
        self.cfg = cfg.clone();
        drop(cfg);
        if let Some(&edit) = self.edits.get(field) {
            if !edit.0.is_null() {
                let text = wz(&fmt_num(value));
                let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
            }
        }
    }

    unsafe fn redraw(&self) {
        let _ = InvalidateRect(self.hwnd, None, false);
        let _ = UpdateWindow(self.hwnd);
    }

    unsafe fn on_wheel(&mut self, wparam: WPARAM, lparam: LPARAM) {
        // координаты экрана -> клиентские
        let mut pt = POINT {
            x: (lparam.0 & 0xFFFF) as i16 as i32,
            y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
        };
        let _ = ScreenToClient(self.hwnd, &mut pt);
        let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
        if delta == 0 {
            return;
        }
        if self.page == Page::Settings {
            let total = catalog::PLAYERS.len();
            if total <= CARDS_VISIBLE
                || pt.x < 14
                || pt.x >= 346
                || pt.y < CARD_TOP
                || pt.y >= CARD_TOP + CARD_VIEW_H
            {
                return;
            }
            if delta > 0 {
                self.cards_scroll = self.cards_scroll.saturating_sub(1);
            } else {
                self.cards_scroll = (self.cards_scroll + 1).min(total - CARDS_VISIBLE);
            }
            self.hover = None;
            self.pressed = None;
            self.redraw();
            return;
        }
        // колесо над строкой задержки меняет значение на 0.1 секунды
        if self.page == Page::Browser {
            return;
        }
        let step = if delta > 0 { 0.1 } else { -0.1 };
        for field in 0..3 {
            let top = STEP_TOP + field as i32 * STEP_PITCH;
            if pt.y >= top && pt.y < top + STEP_H && pt.x >= 14 && pt.x < 346 {
                self.change_delay(field, step);
                self.redraw();
                return;
            }
        }
        // прокрутка списка программ
        let total = self.programs.len();
        if total <= ROWS_VISIBLE {
            return;
        }
        if !self.hit(&RECT_LIST, pt.x, pt.y) {
            return;
        }
        if delta > 0 {
            self.scroll = self.scroll.saturating_sub(2);
        } else {
            self.scroll = (self.scroll + 2).min(total - ROWS_VISIBLE);
        }
        self.redraw();
    }

    unsafe fn on_edit_commit(&mut self, child: HWND) {
        let mut buf = [0u16; 64];
        let n = GetWindowTextW(child, &mut buf);
        let text = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let (field, default, lo, hi) = if child.0 == self.edits[0].0 {
            (0, 0.5, 0.2, 5.0)
        } else if child.0 == self.edits[1].0 {
            (1, 1.0, 0.0, 10.0)
        } else {
            (2, 2.5, 0.0, 30.0)
        };
        let value = config::parse_num(&text, default, lo, hi);
        {
            let mut cfg = self.shared.config.lock().unwrap();
            match field {
                0 => cfg.poll = value,
                1 => cfg.pause_delay = value,
                _ => cfg.resume_delay = value,
            }
            let _ = config::save(&cfg);
            self.cfg = cfg.clone();
        }
        let norm = wz(&fmt_num(value));
        let _ = SetWindowTextW(child, PCWSTR(norm.as_ptr()));
    }

    fn start_connect(&self) {
        let shared = self.shared.clone();
        shared.status.lock().unwrap().clear();
        std::thread::spawn(move || {
            smtc::init_thread();
            let cfg = shared.config.lock().unwrap().clone();
            let lang = Lang::from_code(&cfg.language);
            let mut player = Player::new(&cfg);
            let say_shared = shared.clone();
            let say = move |text: &str| {
                *say_shared.status.lock().unwrap() = text.to_string();
            };
            match player.connect(&say, lang) {
                Ok(()) => {
                    let mut cfg = shared.config.lock().unwrap();
                    player.apply(&mut cfg);
                    let _ = config::save(&cfg);
                    drop(cfg);
                    shared.status.lock().unwrap().clear();
                }
                Err(message) => {
                    *shared.status.lock().unwrap() = message;
                }
            }
        });
    }

    fn start_check(&self) {
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            smtc::init_thread();
            let cfg = shared.config.lock().unwrap().clone();
            let lang = Lang::from_code(&cfg.language);
            let player = Player::new(&cfg);
            let text = if !player.connected() {
                pick(lang, "Сначала нажмите «Подключить».", "Click “Connect” first.").to_string()
            } else {
                player.check(lang)
            };
            *shared.status.lock().unwrap() = text;
        });
    }

}

impl Drop for Ui {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.fonts.title.0));
            let _ = DeleteObject(HGDIOBJ(self.fonts.bold.0));
            let _ = DeleteObject(HGDIOBJ(self.fonts.normal.0));
            let _ = DeleteObject(HGDIOBJ(self.fonts.small.0));
            let _ = DeleteObject(HGDIOBJ(self.fonts.small_bold.0));
            let _ = DeleteObject(HGDIOBJ(self.brush_input.0));
        }
    }
}

unsafe extern "system" fn edit_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_MOUSEWHEEL {
        if let Ok(parent) = GetParent(hwnd) {
            let _ = SendMessageW(parent, WM_MOUSEWHEEL, wparam, lparam);
            return LRESULT(0);
        }
    }
    let old = EDIT_PROCS
        .lock()
        .ok()
        .and_then(|procs| procs.iter().find(|(h, _)| *h == hwnd.0 as usize).map(|(_, p)| *p))
        .unwrap_or(0);
    if old != 0 {
        let func: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT =
            std::mem::transmute(old);
        CallWindowProcW(Some(func), hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe fn make_icon() -> HICON {
    // иконка встроена в exe как ресурс (app.rc + build.rs) — её же видно в проводнике
    let module = GetModuleHandleW(None).unwrap_or_default();
    LoadIconW(HINSTANCE(module.0), PCWSTR(1 as *const u16))
        .unwrap_or_else(|_| HICON(std::ptr::null_mut()))
}

unsafe extern "system" fn main_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = lparam.0 as *const CREATESTRUCTW;
        let ptr = (*create).lpCreateParams;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Ui;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ui = &mut *ptr;
    match msg {
        WM_CREATE => {
            ui.setup(hwnd);
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
            SetBkColor(hdc, INPUT);
            SetTextColor(hdc, FG);
            LRESULT(ui.brush_input.0 as isize)
        }
        WM_TIMER if wparam.0 == 1 => {
            ui.tick();
            LRESULT(0)
        }
        WM_APP_REFRESH => {
            ui.tick();
            LRESULT(0)
        }
        WM_PAINT => {
            ui.on_paint(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            ui.on_lbutton_down(lparam);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            ui.on_lbutton_up(lparam);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            ui.on_mouse_move(lparam);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            ui.on_mouse_leave();
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 as u16 == VK_ESCAPE.0 {
                ui.close_menu();
                ui.redraw();
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            ui.on_wheel(wparam, lparam);
            LRESULT(0)
        }
        WM_COMMAND => {
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            let child = HWND(lparam.0 as *mut core::ffi::c_void);
            if code == 0x0200 && ui.edits.iter().any(|e| e.0 == child.0) {
                // EN_KILLFOCUS: поле потеряло фокус — сохранить значение
                ui.on_edit_commit(child);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            ui.close_menu();
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            ui.close_menu();
            let _ = KillTimer(hwnd, 1);
            ui.shared.window_open.store(false, Ordering::Relaxed);
            MAIN_HWND.store(0, Ordering::Relaxed);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let result = DefWindowProcW(hwnd, msg, wparam, lparam);
            let boxed = Box::from_raw(ptr);
            drop(boxed);
            result
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Вызывается из потока проверки обновлений: показать окошко «Обновить плеер».
pub fn notify_update_ready() {
    unsafe {
        if let Ok(hwnd) = FindWindowW(w!("AutoPauseTrayWnd"), None) {
            if !hwnd.0.is_null() {
                let _ = PostMessageW(hwnd, WM_APP_UPDATE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Закрывает приложение после запуска скачанного updater-процесса.
pub fn request_quit_for_update() {
    if let Some(shared) = SHARED.get() {
        shared.stop.store(true, Ordering::Relaxed);
    }
    unsafe {
        if let Ok(hwnd) = FindWindowW(w!("AutoPauseTrayWnd"), None) {
            if !hwnd.0.is_null() {
                let _ = PostMessageW(hwnd, WM_APP_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

const UPDATE_W: i32 = 360;
const UPDATE_H: i32 = 152;
const UPDATE_MAIN: RECT = RECT { left: 18, top: 104, right: 226, bottom: 138 };
const UPDATE_LATER: RECT = RECT { left: 236, top: 104, right: 342, bottom: 138 };
const UPDATE_CLOSE: RECT = RECT { left: 326, top: 8, right: 350, bottom: 32 };

#[derive(Clone, Copy, PartialEq, Eq)]
enum UpdateHit {
    Main,
    Later,
    Close,
}

struct UpdateUi {
    hwnd: HWND,
    fonts: Fonts,
    hover: Option<UpdateHit>,
    pressed: Option<UpdateHit>,
}

impl Drop for UpdateUi {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.fonts.title.0));
            let _ = DeleteObject(HGDIOBJ(self.fonts.bold.0));
            let _ = DeleteObject(HGDIOBJ(self.fonts.normal.0));
            let _ = DeleteObject(HGDIOBJ(self.fonts.small.0));
            let _ = DeleteObject(HGDIOBJ(self.fonts.small_bold.0));
        }
    }
}

impl UpdateUi {
    unsafe fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            fonts: Fonts {
                title: make_font(-16, 700),
                bold: make_font(-14, 700),
                normal: make_font(-13, 400),
                small: make_font(-12, 400),
                small_bold: make_font(-12, 700),
            },
            hover: None,
            pressed: None,
        }
    }

    unsafe fn hit_at(&self, x: i32, y: i32) -> Option<UpdateHit> {
        let snap = update::snapshot();
        if snap.phase == update::Phase::Downloading {
            return None;
        }
        for (hit, rect) in [
            (UpdateHit::Main, UPDATE_MAIN),
            (UpdateHit::Later, UPDATE_LATER),
            (UpdateHit::Close, UPDATE_CLOSE),
        ] {
            if x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom {
                return Some(hit);
            }
        }
        None
    }

    unsafe fn on_paint(&mut self) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(self.hwnd, &mut ps);
        let lang = SHARED
            .get()
            .map(|s| Lang::from_code(&s.config.lock().unwrap().language))
            .unwrap_or(Lang::Ru);
        let snap = update::snapshot();
        fill(hdc, &rc(0, 0, UPDATE_W, UPDATE_H), BG);
        frame_rect(hdc, &rc(0, 0, UPDATE_W, UPDATE_H), BORDER);
        fill(hdc, &rc(16, 14, 3, 20), ACCENT);
        text(
            hdc,
            pick(lang, "Доступно обновление", "Update available"),
            &rc(26, 8, 290, 32),
            FG,
            self.fonts.title,
            DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        let latest = snap.latest.clone().unwrap_or_default();
        let subtitle = match snap.phase {
            update::Phase::Downloading => pick(
                lang,
                "Скачиваю обновление… Приложение закроется и откроется уже с новой версией.",
                "Downloading the update… The app will close and reopen with the new version.",
            )
            .to_string(),
            update::Phase::Error => format!(
                "{}: {}",
                pick(lang, "Не удалось обновить", "Update failed"),
                snap.error.clone().unwrap_or_default()
            ),
            _ => format!(
                "{} {} {}",
                pick(lang, "Вышла версия", "Version"),
                latest,
                pick(
                    lang,
                    &format!("(у вас {}). Установится за несколько секунд.", APP_VERSION),
                    &format!("is available (you have {}). It takes a few seconds.", APP_VERSION),
                )
            ),
        };
        text(
            hdc,
            &subtitle,
            &rc(26, 46, 316, 50),
            if snap.phase == update::Phase::Error { ACCENT } else { SOFT },
            self.fonts.normal,
            DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        if snap.phase == update::Phase::Downloading {
            button(
                hdc,
                &UPDATE_MAIN,
                pick(lang, "Загрузка…", "Downloading…"),
                INPUT,
                MUTED,
                self.fonts.bold,
            );
        } else {
            let main_label = if snap.phase == update::Phase::Error {
                pick(lang, "Повторить", "Retry")
            } else {
                pick(lang, "Обновить плеер", "Update player")
            };
            let main_hover = self.hover == Some(UpdateHit::Main);
            let main_press = self.pressed == Some(UpdateHit::Main) && main_hover;
            let main_bg = if main_press {
                ACCENT_PRESSED
            } else if main_hover {
                ACCENT_HOVER
            } else {
                ACCENT
            };
            button(hdc, &UPDATE_MAIN, main_label, main_bg, WHITE, self.fonts.bold);
            let later_hover = self.hover == Some(UpdateHit::Later);
            let later_press = self.pressed == Some(UpdateHit::Later) && later_hover;
            let later_bg = if later_press {
                PRESSED_BG
            } else if later_hover {
                HOVER
            } else {
                INPUT
            };
            button(
                hdc,
                &UPDATE_LATER,
                pick(lang, "Позже", "Later"),
                later_bg,
                if later_hover { WHITE } else { FG },
                self.fonts.normal,
            );
            let close_hover = self.hover == Some(UpdateHit::Close);
            if close_hover {
                round_rect(hdc, &UPDATE_CLOSE, HOVER, 5);
            }
            text(
                hdc,
                "×",
                &UPDATE_CLOSE,
                if close_hover { WHITE } else { MUTED },
                self.fonts.bold,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
        let _ = EndPaint(self.hwnd, &ps);
    }
}

unsafe extern "system" fn update_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = lparam.0 as *const CREATESTRUCTW;
        let ptr = (*create).lpCreateParams;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut UpdateUi;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ui = &mut *ptr;
    match msg {
        WM_CREATE => {
            SetTimer(hwnd, 101, 200, None);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == 101 => {
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            ui.on_paint();
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let hit = ui.hit_at(x, y);
            if hit != ui.hover {
                ui.hover = hit;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            ui.pressed = ui.hit_at(x, y);
            ui.hover = ui.pressed;
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let pressed = ui.pressed.take();
            let hit = ui.hit_at(x, y);
            if pressed.is_some() && pressed == hit {
                match hit {
                    Some(UpdateHit::Main) => update::start_download(),
                    Some(UpdateHit::Later) | Some(UpdateHit::Close) => {
                        update::dismiss();
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    None => {}
                }
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
            if update::snapshot().phase != update::Phase::Downloading {
                update::dismiss();
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if update::snapshot().phase != update::Phase::Downloading {
                update::dismiss();
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let _ = KillTimer(hwnd, 101);
            UPDATE_HWND.store(0, Ordering::Relaxed);
            let result = DefWindowProcW(hwnd, msg, wparam, lparam);
            drop(Box::from_raw(ptr));
            result
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_update_window() {
    let snap = update::snapshot();
    if snap.latest.is_none() || snap.dismissed {
        return;
    }
    let existing = UPDATE_HWND.load(Ordering::Relaxed);
    if existing != 0 {
        let hwnd = HWND(existing as *mut core::ffi::c_void);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        let _ = InvalidateRect(hwnd, None, false);
        return;
    }
    let module = GetModuleHandleW(None).unwrap_or_default();
    let instance = HINSTANCE(module.0);
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    let screen_h = GetSystemMetrics(SM_CYSCREEN);
    let x = (screen_w - UPDATE_W) / 2;
    let y = (screen_h - UPDATE_H) / 2;
    let hwnd = HWND(std::ptr::null_mut());
    let ui = Box::into_raw(Box::new(UpdateUi::new(hwnd)));
    match CreateWindowExW(
        WS_EX_TOPMOST,
        w!("AutoPauseUpdateWnd"),
        w!("AutoPause update"),
        WS_POPUP | WS_BORDER,
        x,
        y,
        UPDATE_W,
        UPDATE_H,
        HWND(std::ptr::null_mut()),
        HMENU(std::ptr::null_mut()),
        instance,
        Some(ui as *const core::ffi::c_void),
    ) {
        Ok(hwnd) => {
            (*ui).hwnd = hwnd;
            UPDATE_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = UpdateWindow(hwnd);
        }
        Err(_) => {
            let _ = Box::from_raw(ui);
        }
    }
}

unsafe fn open_window() {
    let Some(shared) = SHARED.get() else {
        return;
    };
    let existing = MAIN_HWND.load(Ordering::Relaxed);
    if existing != 0 {
        let hwnd = HWND(existing as *mut core::ffi::c_void);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);
        return;
    }

    let cfg = shared.config.lock().unwrap().clone();
    let ui = Box::new(Ui::new(shared.clone(), cfg));
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: WW,
        bottom: WH,
    };
    let _ = AdjustWindowRectEx(&mut rect, style, false, WINDOW_EX_STYLE(0));
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    let screen_h = GetSystemMetrics(SM_CYSCREEN);
    let x = (screen_w - width) / 2;
    let y = (screen_h - height) / 2;
    let module = GetModuleHandleW(None).unwrap_or_default();
    let instance = HINSTANCE(module.0);
    let ptr = Box::into_raw(ui) as *const core::ffi::c_void;
    match CreateWindowExW(
        WINDOW_EX_STYLE(0),
        w!("AutoPauseMainWnd"),
        w!("YTMD AutoPause"),
        style,
        x,
        y,
        width,
        height,
        HWND(std::ptr::null_mut()),
        HMENU(std::ptr::null_mut()),
        instance,
        Some(ptr),
    ) {
        Ok(hwnd) => {
            MAIN_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
            shared.window_open.store(true, Ordering::Relaxed);
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            // тёмная рамка окна: атрибут 20, на старых сборках Windows 10 — 19
            let dark: u32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWINDOWATTRIBUTE(20),
                &dark as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWINDOWATTRIBUTE(19),
                &dark as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = UpdateWindow(hwnd);
        }
        Err(_) => {
            let _ = Box::from_raw(ptr as *mut Ui);
        }
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let Some(shared) = SHARED.get() else {
        return;
    };
    let (enabled, lang) = {
        let cfg = shared.config.lock().unwrap();
        (cfg.enabled, Lang::from_code(&cfg.language))
    };
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let open = wz(pick(lang, "Открыть окно", "Open window"));
    let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(open.as_ptr()));
    let toggle_text = if enabled {
        pick(lang, "Слежение: включено", "Monitoring: on")
    } else {
        pick(lang, "Слежение: выключено", "Monitoring: off")
    };
    let toggle = wz(toggle_text);
    let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(toggle.as_ptr()));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let quit = wz(pick(lang, "Выход", "Quit"));
    let _ = AppendMenuW(menu, MF_STRING, 3, PCWSTR(quit.as_ptr()));

    let mut pt = POINT { x: 0, y: 0 };
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        None,
    )
    .0 as usize;
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);

    match command {
        1 => open_window(),
        2 => {
            let mut cfg = shared.config.lock().unwrap();
            cfg.enabled = !cfg.enabled;
            let _ = config::save(&cfg);
            drop(cfg);
            let main = MAIN_HWND.load(Ordering::Relaxed);
            if main != 0 {
                let _ = PostMessageW(
                    HWND(main as *mut core::ffi::c_void),
                    WM_APP_REFRESH,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
        3 => {
            shared.stop.store(true, Ordering::Relaxed);
            PostQuitMessage(0);
        }
        _ => {}
    }
}

unsafe extern "system" fn tray_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APP_TRAY => {
            let event = (lparam.0 as u32) & 0xFFFF;
            if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                open_window();
            } else if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                show_tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_APP_SHOW => {
            open_window();
            LRESULT(0)
        }
        WM_APP_UPDATE => {
            if !update::snapshot().dismissed {
                show_update_window();
            }
            LRESULT(0)
        }
        WM_APP_QUIT => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_CLOSE => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn add_tray_icon(hwnd: HWND) {
    let icon = make_icon();
    TRAY_ICON.store(icon.0 as isize, Ordering::Relaxed);
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY,
        hIcon: icon,
        ..Default::default()
    };
    for (i, ch) in APP_NAME.encode_utf16().take(127).enumerate() {
        data.szTip[i] = ch;
    }
    let _ = Shell_NotifyIconW(NIM_ADD, &data);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &data);
}

/// Запуск: регистрирует классы, создаёт трей, поднимает рабочий поток и крутит цикл сообщений.
pub fn run(shared: Arc<Shared>, show_window: bool) -> i32 {
    let _ = SHARED.set(shared.clone());
    crate::sysutil::lower_priority();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let module = GetModuleHandleW(None).unwrap_or_default();
        let instance = HINSTANCE(module.0);
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let window_icon = make_icon();

        let tray_class = WNDCLASSW {
            style: WNDCLASS_STYLES(0),
            lpfnWndProc: Some(tray_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: HICON(std::ptr::null_mut()),
            hCursor: cursor,
            hbrBackground: HBRUSH(std::ptr::null_mut()),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: w!("AutoPauseTrayWnd"),
        };
        RegisterClassW(&tray_class);

        let main_class = WNDCLASSW {
            style: WNDCLASS_STYLES(0),
            lpfnWndProc: Some(main_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: window_icon,
            hCursor: cursor,
            hbrBackground: HBRUSH(std::ptr::null_mut()),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: w!("AutoPauseMainWnd"),
        };
        RegisterClassW(&main_class);

        let update_class = WNDCLASSW {
            style: WNDCLASS_STYLES(0),
            lpfnWndProc: Some(update_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: window_icon,
            hCursor: cursor,
            hbrBackground: HBRUSH(std::ptr::null_mut()),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: w!("AutoPauseUpdateWnd"),
        };
        RegisterClassW(&update_class);

        let tray = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("AutoPauseTrayWnd"),
            w!("AutoPause Tray"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            HWND(std::ptr::null_mut()),
            HMENU(std::ptr::null_mut()),
            instance,
            None,
        ) {
            Ok(hwnd) => hwnd,
            Err(_) => HWND(std::ptr::null_mut()),
        };
        if !tray.0.is_null() {
            add_tray_icon(tray);
        }

        let worker_shared = shared.clone();
        let worker = std::thread::spawn(move || crate::worker::run(worker_shared));
        crate::browser::start();
        crate::update::start_background_check();

        if show_window {
            open_window();
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND(std::ptr::null_mut()), 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !tray.0.is_null() {
            remove_tray_icon(tray);
            let _ = DestroyWindow(tray);
        }
        let _ = worker.join();
        0
    }
}
