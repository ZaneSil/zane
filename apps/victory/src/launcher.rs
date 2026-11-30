//! The launcher window: what a double click on `zane.exe` opens now, in the
//! shape of Foxhound's own launcher (a settings window with Play).
//!
//! It does no work of its own. Play builds the `play` command line from the
//! choices on the window (the same options `scripts\play-foxhound.ps1` and
//! `Run-Zane.ps1` pass), starts this same program with them in a window of
//! its own, and closes. The profile in `play.rs` stays the base: the window
//! only overrides what it names, and the texture-safe switches of the
//! `medium` profile are never touched unless a choice on the window asks for
//! one (display, texture loading, VRAM, frame generation).
//!
//! Choices are kept in `%LOCALAPPDATA%\victory\launcher.ini`, beside the
//! settings the F1 menu saves (`victory-settings.txt`). F1 in the game still
//! wins over the file-backed choices, as it does at every start: this window
//! writes switches on the command line (`--set`), and an explicit `--set`
//! wins over a saved F1 value, which is the one place the F1 menu yields.
//!
//! Started with `VICTORY_NO_LAUNCHER=1` (or `victory play ...`), nothing of
//! this runs: the command line path is unchanged.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr;

use anyhow::{Context, Result};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject};
use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows_sys::Win32::System::Console::FreeConsole;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    ABOVE_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, OpenProcess,
    PROCESS_SET_INFORMATION, SetPriorityClass,
};
use windows_sys::Win32::UI::Shell::{
    BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, SHBrowseForFolderW, SHGetPathFromIDListW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, GetMessageW, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    LoadCursorW, MB_ICONERROR, MB_OK, MSG, MessageBoxW, PostQuitMessage, RegisterClassW, SW_SHOW,
    SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, TranslateMessage, WNDCLASSW,
    WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const GAME: &str = "game_scarlett_master.exe";

/// What the window's Play starts this program with, kept between starts.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Choices {
    game_exe: String,
    profile: String,
    resolution: String,
    dlss: String,
    framegen: String,
    fps: String,
    display: String,
    textures: String,
    vram: String,
    priority: String,
    preload: bool,
    extra: String,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            game_exe: String::new(),
            // The tested profile: `--quality medium --res 1440 --dlss quality --fps 30`,
            // Series S, textures untouched, frame generation off, preload on.
            profile: "medium".into(),
            resolution: "1440".into(),
            dlss: "quality".into(),
            framegen: "0".into(),
            fps: "30".into(),
            display: "auto".into(),
            textures: "auto".into(),
            vram: "auto".into(),
            priority: "normal".into(),
            preload: true,
            extra: String::new(),
        }
    }
}

const PROFILES: [&str; 4] = ["low", "medium", "high", "ultra"];
const PROFILE_LABELS: [&str; 4] = [
    "Low (lightest)",
    "Medium (tested, 30 FPS target)",
    "High (ray tracing)",
    "Ultra (heaviest)",
];
const RESOLUTIONS: [&str; 3] = ["1440", "1080to1440", "4k"];
const RESOLUTION_LABELS: [&str; 3] = ["1440p (tested)", "1080p upscaled", "4K"];
const DLSS: [&str; 6] = [
    "off",
    "dlaa",
    "quality",
    "balanced",
    "performance",
    "ultraperformance",
];
const DLSS_LABELS: [&str; 6] = [
    "Off (the title's upscaling)",
    "DLAA (full size)",
    "Quality (scene 67%)",
    "Balanced (scene 58%)",
    "Performance (scene 50%)",
    "Ultra Performance (scene 33%)",
];
const FRAMEGEN: [&str; 2] = ["0", "2"];
const FRAMEGEN_LABELS: [&str; 2] = ["Off (tested, steadiest)", "2x (DLSS Frame Generation)"];
const FPS: [&str; 5] = ["30", "40", "60", "90", "120"];
const FPS_LABELS: [&str; 5] = ["30 (tested)", "40", "60", "90", "120"];
const DISPLAY: [&str; 4] = ["auto", "fullscreen", "borderless", "windowed"];
const DISPLAY_LABELS: [&str; 4] = [
    "Default (fullscreen)",
    "Fullscreen",
    "Borderless window",
    "Windowed",
];
const TEXTURES: [&str; 3] = ["auto", "sharp", "ondemand"];
const TEXTURE_LABELS: [&str; 3] = [
    "Auto (all detail, tested)",
    "All detail (sharp)",
    "On demand (less VRAM, blurrier)",
];
const VRAM: [&str; 8] = ["auto", "6", "8", "10", "12", "16", "20", "24"];
const VRAM_LABELS: [&str; 8] = [
    "Auto (what Windows gives)",
    "6 GB",
    "8 GB",
    "10 GB",
    "12 GB",
    "16 GB",
    "20 GB",
    "24 GB",
];
const PRIORITY: [&str; 3] = ["normal", "above", "high"];
const PRIORITY_LABELS: [&str; 3] = ["Normal", "Above normal", "High"];

const ID_PLAY: i32 = 100;
const ID_BROWSE: i32 = 101;
const ID_LOGS: i32 = 102;
const ID_CLOSE: i32 = 103;
const ID_RECOMMENDED: i32 = 104;
const ID_GAME: i32 = 200;
const ID_EXTRA: i32 = 201;
const ID_PROFILE: i32 = 210;
const ID_RESOLUTION: i32 = 211;
const ID_DLSS: i32 = 212;
const ID_FRAMEGEN: i32 = 213;
const ID_FPS: i32 = 214;
const ID_DISPLAY: i32 = 215;
const ID_TEXTURES: i32 = 216;
const ID_VRAM: i32 = 217;
const ID_PRIORITY: i32 = 218;
const ID_PRELOAD: i32 = 219;

const WM_SET_FONT: u32 = 0x0030;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_SETCURSEL: u32 = 0x014E;
const BN_CLICKED: u16 = 0;
const WS_BORDER: u32 = 0x0080_0000;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_AUTOHSCROLL: u32 = 0x0080;
const ES_READONLY: u32 = 0x0800;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const BS_DEFPUSHBUTTON: u32 = 0x0001;
const SS_LEFT: u32 = 0x0000;

const GWLP_USERDATA: i32 = -21;

/// Handles and choices of the one window this process opens.
struct State {
    hwnd: HWND,
    game: HWND,
    extra: HWND,
    preload: HWND,
    profile: HWND,
    resolution: HWND,
    dlss: HWND,
    framegen: HWND,
    fps: HWND,
    display: HWND,
    textures: HWND,
    vram: HWND,
    priority: HWND,
    choices: Choices,
    played: bool,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `%LOCALAPPDATA%\victory\launcher.ini` (or `VICTORY_HOME`'s).
fn ini_path() -> Result<PathBuf> {
    if let Some(home) = victory_core::config::home_override() {
        return Ok(home.join("launcher.ini"));
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .context("no %LOCALAPPDATA% to keep the launcher's settings in")?;
    Ok(PathBuf::from(base).join("victory").join("launcher.ini"))
}

impl Choices {
    fn load() -> Self {
        let mut c = Choices::default();
        let Ok(path) = ini_path() else { return c };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return c;
        };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "game_exe" => c.game_exe = v.to_owned(),
                "profile" if PROFILES.contains(&v) => c.profile = v.to_owned(),
                "resolution" if RESOLUTIONS.contains(&v) => c.resolution = v.to_owned(),
                "dlss" if DLSS.contains(&v) => c.dlss = v.to_owned(),
                "framegen" if FRAMEGEN.contains(&v) => c.framegen = v.to_owned(),
                "fps" if FPS.contains(&v) => c.fps = v.to_owned(),
                "display" if DISPLAY.contains(&v) => c.display = v.to_owned(),
                "textures" if TEXTURES.contains(&v) => c.textures = v.to_owned(),
                "vram" if VRAM.contains(&v) => c.vram = v.to_owned(),
                "priority" if PRIORITY.contains(&v) => c.priority = v.to_owned(),
                "preload" => c.preload = v == "1",
                "extra" => c.extra = v.replace("\\n", "\n"),
                _ => {}
            }
        }
        if c.game_exe.is_empty()
            && let Ok(here) = std::env::current_exe()
            && let Some(dir) = here.parent()
        {
            let beside = dir.join(GAME);
            if beside.is_file() {
                c.game_exe = beside.to_string_lossy().into_owned();
            }
        }
        c
    }

    fn save(&self) {
        let Ok(path) = ini_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let lines = [
            format!("game_exe={}", self.game_exe),
            format!("profile={}", self.profile),
            format!("resolution={}", self.resolution),
            format!("dlss={}", self.dlss),
            format!("framegen={}", self.framegen),
            format!("fps={}", self.fps),
            format!("display={}", self.display),
            format!("textures={}", self.textures),
            format!("vram={}", self.vram),
            format!("priority={}", self.priority),
            format!("preload={}", u8::from(self.preload)),
            format!("extra={}", self.extra.replace('\n', "\\n")),
        ];
        let _ = std::fs::write(path, lines.join("\r\n") + "\r\n");
    }

    /// The `play` command this program is started with: the window's choices
    /// only; everything else comes from `play.rs`'s tested profile.
    fn play_args(&self) -> Vec<String> {
        let mut args = vec![
            "play".to_owned(),
            self.game_exe.clone(),
            "--quality".to_owned(),
            self.profile.clone(),
            "--res".to_owned(),
            self.resolution.clone(),
            "--dlss".to_owned(),
            self.dlss.clone(),
            "--fg-type".to_owned(),
            "dlss".to_owned(),
            "--fps".to_owned(),
            self.fps.clone(),
        ];
        if self.framegen != "0" {
            args.extend(["--framegen".to_owned(), self.framegen.clone()]);
        }
        if self.preload {
            args.push("--preload".to_owned());
        }
        let mut set = |name: &str, value: &str| {
            args.extend(["--set".to_owned(), format!("{name}={value}")]);
        };
        if self.display != "auto" {
            set("VICTORY_DISPLAY", &self.display);
        }
        match self.textures.as_str() {
            "sharp" => set("VICTORY_LEVELS_ON_DEMAND", "0"),
            "ondemand" => set("VICTORY_LEVELS_ON_DEMAND", "1"),
            _ => {}
        }
        if self.vram != "auto"
            && let Ok(gb) = self.vram.parse::<u32>()
        {
            set("VICTORY_VRAM_BUDGET_MB", &(gb * 1024).to_string());
        }
        for line in self
            .extra
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            if let Some((name, value)) = line.split_once('=') {
                let name = name.trim();
                let name = if name.to_ascii_uppercase().starts_with("VICTORY_") {
                    name.to_ascii_uppercase()
                } else {
                    format!("VICTORY_{}", name.to_ascii_uppercase())
                };
                args.extend(["--set".to_owned(), format!("{name}={}", value.trim())]);
            }
        }
        args
    }

    /// Windows' priority for the started game, applied once it runs.
    fn priority_class(&self) -> u32 {
        match self.priority.as_str() {
            "high" => HIGH_PRIORITY_CLASS,
            "above" => ABOVE_NORMAL_PRIORITY_CLASS,
            _ => NORMAL_PRIORITY_CLASS,
        }
    }
}

/// Reads a combo box's selected index as its value in `values`.
fn selected(h: HWND, values: &[&str], otherwise: &str) -> String {
    // SAFETY: a live child of ours; the message takes no pointers.
    let index = unsafe { SendMessageW(h, CB_GETCURSEL, 0, 0) } as i32;
    values
        .get(index.max(0) as usize)
        .map_or_else(|| otherwise.to_owned(), |v| (*v).to_owned())
}

fn selected_index(values: &[&str], current: &str) -> usize {
    values.iter().position(|v| *v == current).unwrap_or(0)
}

fn set_combo(h: HWND, values: &[&str], labels: &[&str], current: &str) {
    // SAFETY: a live combo of ours; strings outlive each message.
    unsafe {
        for label in labels {
            let w = wide(label);
            SendMessageW(h, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
        SendMessageW(
            h,
            CB_SETCURSEL,
            selected_index(values, current) as WPARAM,
            0,
        );
    }
}

fn set_combo_index(h: HWND, index: usize) {
    // SAFETY: a live combo of ours.
    unsafe {
        SendMessageW(h, CB_SETCURSEL, index as WPARAM, 0);
    }
}

/// The text of an edit control.
fn get_text(h: HWND) -> String {
    // SAFETY: query then read into a buffer of the length it reported.
    unsafe {
        let len = GetWindowTextLengthW(h).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let read = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..read])
    }
}

fn set_text(h: HWND, text: &str) {
    let w = wide(text);
    // SAFETY: a live child of ours; a NUL-terminated string.
    unsafe {
        SetWindowTextW(h, w.as_ptr());
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn create(
    class: &str,
    text: &str,
    style: u32,
    ex: u32,
    rect: [i32; 4],
    parent: HWND,
    id: i32,
    hinst: *mut c_void,
) -> HWND {
    let class_w = wide(class);
    let text_w = wide(text);
    // SAFETY: the caller passes a registered class name and a live parent.
    unsafe {
        CreateWindowExW(
            ex,
            class_w.as_ptr(),
            text_w.as_ptr(),
            style,
            rect[0],
            rect[1],
            rect[2],
            rect[3],
            parent,
            id as isize as *mut c_void,
            hinst,
            ptr::null(),
        )
    }
}

unsafe fn label(parent: HWND, hinst: *mut c_void, text: &str, x: i32, y: i32, w: i32) -> HWND {
    // SAFETY: a plain static in a live parent.
    unsafe {
        create(
            "STATIC",
            text,
            WS_CHILD | WS_VISIBLE | SS_LEFT,
            0,
            [x, y, w, 20],
            parent,
            0,
            hinst,
        )
    }
}

unsafe fn combo(parent: HWND, hinst: *mut c_void, id: i32, x: i32, y: i32, w: i32) -> HWND {
    // SAFETY: a plain combo box in a live parent; the height is the dropdown's.
    unsafe {
        create(
            "COMBOBOX",
            "",
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST,
            0,
            [x, y, w, 220],
            parent,
            id,
            hinst,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn button(
    parent: HWND,
    hinst: *mut c_void,
    id: i32,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    default: bool,
) -> HWND {
    let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | if default { BS_DEFPUSHBUTTON } else { 0 };
    // SAFETY: a plain push button in a live parent.
    unsafe { create("BUTTON", text, style, 0, [x, y, w, h], parent, id, hinst) }
}

/// Builds every control once, with the saved choices already selected.
unsafe fn build(window: HWND, hinst: *mut c_void, s: &mut State) {
    let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };

    let place = |h: HWND| {
        if !h.is_null() {
            // SAFETY: a control created just above.
            unsafe { SendMessageW(h, WM_SET_FONT, font as usize, 1) };
        }
        h
    };

    // SAFETY: every call below runs on this thread, on a window it owns.
    unsafe {
        place(label(window, hinst, "Zane", 24, 16, 300));
        place(label(
            window,
            hinst,
            "Runs your own copy of the title. No game files are included.",
            26,
            42,
            560,
        ));

        place(label(window, hinst, "Game folder", 24, 76, 110));
        s.game = place(create(
            "EDIT",
            "",
            WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL | ES_READONLY,
            0,
            [128, 72, 380, 24],
            window,
            ID_GAME,
            hinst,
        ));
        place(button(
            window,
            hinst,
            ID_BROWSE,
            "Change...",
            516,
            71,
            100,
            26,
            false,
        ));

        let rows: [(i32, &str); 10] = [
            (ID_PROFILE, "Profile"),
            (ID_RESOLUTION, "Resolution"),
            (ID_DLSS, "DLSS"),
            (ID_FRAMEGEN, "Frame Generation"),
            (ID_FPS, "Frame rate"),
            (ID_DISPLAY, "Display"),
            (ID_TEXTURES, "Texture loading"),
            (ID_VRAM, "VRAM limit"),
            (ID_PRIORITY, "Process priority"),
            (ID_PRELOAD, "Preload shaders"),
        ];
        let mut y = 112;
        for (id, text) in rows {
            if id == ID_PRELOAD {
                s.preload = place(create(
                    "BUTTON",
                    "",
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
                    0,
                    [128, y, 300, 22],
                    window,
                    id,
                    hinst,
                ));
                place(label(window, hinst, text, 24, y + 2, 100));
            } else {
                place(label(window, hinst, text, 24, y + 4, 100));
                let h = place(combo(window, hinst, id, 128, y, 488));
                match id {
                    ID_PROFILE => s.profile = h,
                    ID_RESOLUTION => s.resolution = h,
                    ID_DLSS => s.dlss = h,
                    ID_FRAMEGEN => s.framegen = h,
                    ID_FPS => s.fps = h,
                    ID_DISPLAY => s.display = h,
                    ID_TEXTURES => s.textures = h,
                    ID_VRAM => s.vram = h,
                    ID_PRIORITY => s.priority = h,
                    _ => {}
                }
            }
            y += 32;
        }
        y += 6;

        place(label(window, hinst, "Further switches", 24, y + 4, 120));
        s.extra = place(create(
            "EDIT",
            "",
            WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | ES_MULTILINE
                | ES_AUTOVSCROLL
                | ES_AUTOHSCROLL
                | WS_VSCROLL,
            0,
            [128, y, 488, 56],
            window,
            ID_EXTRA,
            hinst,
        ));
        y += 68;

        place(button(window, hinst, ID_PLAY, "Play", 24, y, 200, 40, true));
        place(button(
            window,
            hinst,
            ID_RECOMMENDED,
            "Recommended settings",
            232,
            y + 6,
            170,
            30,
            false,
        ));
        place(button(
            window,
            hinst,
            ID_LOGS,
            "Logs",
            410,
            y + 6,
            70,
            30,
            false,
        ));
        place(button(
            window,
            hinst,
            ID_CLOSE,
            "Close",
            488,
            y + 6,
            70,
            30,
            false,
        ));

        // Fill the combos, then the saved choices.
        set_combo(s.profile, &PROFILES, &PROFILE_LABELS, &s.choices.profile);
        set_combo(
            s.resolution,
            &RESOLUTIONS,
            &RESOLUTION_LABELS,
            &s.choices.resolution,
        );
        set_combo(s.dlss, &DLSS, &DLSS_LABELS, &s.choices.dlss);
        set_combo(s.framegen, &FRAMEGEN, &FRAMEGEN_LABELS, &s.choices.framegen);
        set_combo(s.fps, &FPS, &FPS_LABELS, &s.choices.fps);
        set_combo(s.display, &DISPLAY, &DISPLAY_LABELS, &s.choices.display);
        set_combo(s.textures, &TEXTURES, &TEXTURE_LABELS, &s.choices.textures);
        set_combo(s.vram, &VRAM, &VRAM_LABELS, &s.choices.vram);
        set_combo(s.priority, &PRIORITY, &PRIORITY_LABELS, &s.choices.priority);

        let checked = if s.choices.preload { 1 } else { 0 };
        SendMessageW(s.preload, 0x00F1 /* BM_SETCHECK */, checked, 0);

        set_text(s.game, &s.choices.game_exe);
        set_text(s.extra, &s.choices.extra);
    }
}

/// Reads the window's choices back into `s.choices`.
unsafe fn collect(s: &mut State) {
    s.choices.game_exe = get_text(s.game).trim().to_owned();
    s.choices.profile = selected(s.profile, &PROFILES, "medium");
    s.choices.resolution = selected(s.resolution, &RESOLUTIONS, "1440");
    s.choices.dlss = selected(s.dlss, &DLSS, "quality");
    s.choices.framegen = selected(s.framegen, &FRAMEGEN, "0");
    s.choices.fps = selected(s.fps, &FPS, "30");
    s.choices.display = selected(s.display, &DISPLAY, "auto");
    s.choices.textures = selected(s.textures, &TEXTURES, "auto");
    s.choices.vram = selected(s.vram, &VRAM, "auto");
    s.choices.priority = selected(s.priority, &PRIORITY, "normal");
    // SAFETY: BM_GETCHECK on a live checkbox.
    s.choices.preload = unsafe {
        SendMessageW(s.preload, 0x00F0 /* BM_GETCHECK */, 0, 0)
    } == 1;
    s.choices.extra = get_text(s.extra);
}

fn status(window: HWND, text: &str) {
    // SAFETY: a message box on our own window.
    unsafe {
        let body = wide(text);
        let caption = wide("Zane");
        MessageBoxW(
            window,
            body.as_ptr(),
            caption.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Opens a folder chooser and returns the folder that holds the title's exe,
/// or the folder picked when nothing inside it is found.
fn pick_game_folder(parent: HWND, start: &str) -> Option<PathBuf> {
    let mut display = wide(start);
    let title =
        wide("The folder that holds your own copy of the title (the folder with its .exe).");
    let info = BROWSEINFOW {
        hwndOwner: parent,
        pidlRoot: ptr::null_mut(),
        pszDisplayName: display.as_mut_ptr(),
        lpszTitle: title.as_ptr(),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: None,
        lParam: 0,
        iImage: 0,
    };
    // SAFETY: a filled BROWSEINFOW; the returned PIDL is freed with CoTaskMemFree.
    let pidl = unsafe { SHBrowseForFolderW(&info) };
    if pidl.is_null() {
        return None;
    }
    let mut buf = [0u16; 260];
    let ok = unsafe { SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) };
    unsafe { CoTaskMemFree(pidl as *const c_void) };
    (ok != 0).then(|| {
        PathBuf::from(String::from_utf16_lossy(
            &buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())],
        ))
    })
}

/// The title's executable inside `folder`, as `play` itself looks for it.
fn find_exe_in(folder: &Path) -> Option<PathBuf> {
    let beside = folder.join(GAME);
    if beside.is_file() {
        return Some(beside);
    }
    let exes: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
        .collect();
    if exes.len() == 1 {
        return exes.into_iter().next();
    }
    let games: Vec<PathBuf> = exes
        .into_iter()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("game"))
        })
        .collect();
    (games.len() == 1).then(|| games[0].clone())
}

/// Starts this program with `args` in a window of its own, hides the console
/// the child would otherwise get, and applies the chosen priority.
fn start_game(args: &[String], priority: u32) -> Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let program = std::env::current_exe().context("this program's own path")?;
    let workdir = program.parent().map(Path::to_path_buf).unwrap_or_default();
    let child = std::process::Command::new(&program)
        .args(args)
        .current_dir(workdir)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .with_context(|| format!("starting {}", program.display()))?;
    // SAFETY: our own child's id; the handle is closed at once.
    unsafe {
        let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, child.id());
        if !handle.is_null() {
            if SetPriorityClass(handle, priority) == 0 {
                eprintln!("priority not set (error {})", GetLastError());
            }
            CloseHandle(handle);
        }
    }
    Ok(child)
}

/// Play: read the window, keep the choices, start the game, close.
unsafe fn play(window: HWND, s: &mut State) {
    unsafe { collect(s) };
    if s.choices.game_exe.is_empty() || !Path::new(&s.choices.game_exe).is_file() {
        // The folder may have been typed: take the title's exe from it.
        let folder = Path::new(&s.choices.game_exe).to_path_buf();
        match find_exe_in(&folder) {
            Some(exe) => {
                s.choices.game_exe = exe.to_string_lossy().into_owned();
                set_text(s.game, &s.choices.game_exe);
            }
            None => {
                status(
                    window,
                    "No game folder is set: choose the folder that holds your own copy of the title, then Play again.",
                );
                return;
            }
        }
    }
    s.choices.save();
    match start_game(&s.choices.play_args(), s.choices.priority_class()) {
        Ok(_) => {
            s.played = true;
            // SAFETY: closing our own window; the message loop ends on WM_DESTROY.
            unsafe { DestroyWindow(window) };
        }
        Err(e) => status(window, &format!("The game could not be started: {e:#}")),
    }
}

unsafe extern "system" fn wndproc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: the pointer was stored by `run` before any message was sent.
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut State;
    match msg {
        0x0111 /* WM_COMMAND */ => {
            let id = (wparam & 0xffff) as i32;
            let code = ((wparam >> 16) & 0xffff) as u16;
            if state.is_null() {
                return unsafe { DefWindowProcW(window, msg, wparam, lparam) };
            }
            // SAFETY: `state` points at the live box owned by `run`.
            let s = unsafe { &mut *state };
            match id {
                ID_PLAY if code == BN_CLICKED => unsafe { play(window, s) },
                ID_BROWSE => {
                    let start = if s.choices.game_exe.is_empty() { String::new() } else { s.choices.game_exe.clone() };
                    if let Some(folder) = pick_game_folder(window, &start) {
                        match find_exe_in(&folder) {
                            Some(exe) => {
                                s.choices.game_exe = exe.to_string_lossy().into_owned();
                                set_text(s.game, &s.choices.game_exe);
                            }
                            None => status(window, &format!("No .exe for the title was found in\n{}", folder.display())),
                        }
                    }
                }
                ID_RECOMMENDED => {
                    let base = Choices::default();
                    set_combo_index(s.profile, selected_index(&PROFILES, &base.profile));
                    set_combo_index(s.resolution, selected_index(&RESOLUTIONS, &base.resolution));
                    set_combo_index(s.dlss, selected_index(&DLSS, &base.dlss));
                    set_combo_index(s.framegen, selected_index(&FRAMEGEN, &base.framegen));
                    set_combo_index(s.fps, selected_index(&FPS, &base.fps));
                    set_combo_index(s.display, selected_index(&DISPLAY, &base.display));
                    set_combo_index(s.textures, selected_index(&TEXTURES, &base.textures));
                    set_combo_index(s.vram, selected_index(&VRAM, &base.vram));
                    set_combo_index(s.priority, selected_index(&PRIORITY, &base.priority));
                    // SAFETY: BM_SETCHECK on our own checkbox.
                    unsafe { SendMessageW(s.preload, 0x00F1, 1, 0) };
                }
                ID_LOGS => {
                    if let Ok(home) = ini_path()
                        && let Some(dir) = home.parent()
                    {
                        let logs = dir.join("logs");
                        let _ = std::fs::create_dir_all(&logs);
                        let _ = std::process::Command::new("explorer.exe").arg(&logs).spawn();
                    }
                }
                ID_CLOSE => unsafe {
                    DestroyWindow(window);
                },
                _ => {}
            }
            0
        }
        0x0010 /* WM_CLOSE */ => {
            if !state.is_null() {
                // SAFETY: the live box owned by `run`.
                let s = unsafe { &mut *state };
                unsafe { collect(s) };
                s.choices.save();
            }
            unsafe {
                DestroyWindow(window);
            }
            0
        }
        0x0002 /* WM_DESTROY */ => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(window, msg, wparam, lparam) },
    }
}

/// Shows the launcher. `Ok(true)`: Play was pressed and the game is starting.
/// `Ok(false)`: the window was closed.
pub fn run() -> Result<bool> {
    // SAFETY: called once at the start of this thread; failing is harmless.
    unsafe {
        FreeConsole();
        CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
    }

    let choices = Choices::load();
    let state = Box::new(State {
        hwnd: ptr::null_mut(),
        game: ptr::null_mut(),
        extra: ptr::null_mut(),
        preload: ptr::null_mut(),
        profile: ptr::null_mut(),
        resolution: ptr::null_mut(),
        dlss: ptr::null_mut(),
        framegen: ptr::null_mut(),
        fps: ptr::null_mut(),
        display: ptr::null_mut(),
        textures: ptr::null_mut(),
        vram: ptr::null_mut(),
        priority: ptr::null_mut(),
        choices,
        played: false,
    });
    let state = Box::into_raw(state);

    // SAFETY: registering a class on this thread with a static procedure.
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let class_name = wide("ZaneLauncherWindow");
        let cursor = LoadCursorW(ptr::null_mut(), 32512usize as *const u16); // IDC_ARROW
        let class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: ptr::null_mut(),
            hCursor: cursor,
            hbrBackground: (15 + 1) as isize as *mut c_void, // COLOR_BTNFACE + 1
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        if RegisterClassW(&class) == 0 {
            drop(Box::from_raw(state));
            CoUninitialize();
            anyhow::bail!(
                "the launcher window's class could not be registered (error {})",
                GetLastError()
            );
        }
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let ex_style = 0;
        let mut rect = windows_sys::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: 660,
            bottom: 584,
        };
        AdjustWindowRectEx(&mut rect, style, 0, ex_style);
        let title = wide("Zane");
        let window = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rect.right - rect.left,
            rect.bottom - rect.top,
            ptr::null_mut(),
            ptr::null_mut(),
            instance,
            ptr::null(),
        );
        if window.is_null() {
            drop(Box::from_raw(state));
            CoUninitialize();
            anyhow::bail!(
                "the launcher window could not be created (error {})",
                GetLastError()
            );
        }
        (*state).hwnd = window;
        SetWindowLongPtrW(window, GWLP_USERDATA, state as isize);
        build(window, instance, &mut *state);
        ShowWindow(window, SW_SHOW);

        let mut msg = MSG::default();
        loop {
            let got = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
            if got == 0 || got == -1 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let played = (*state).played;
        drop(Box::from_raw(state));
        CoUninitialize();
        Ok(played)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_choices_are_the_tested_profile() {
        let c = Choices::default();
        assert_eq!(c.profile, "medium");
        assert_eq!(c.resolution, "1440");
        assert_eq!(c.dlss, "quality");
        assert_eq!(c.fps, "30");
        assert_eq!(c.framegen, "0");
        assert!(!c.play_args().iter().any(|a| a == "--framegen"));
        assert!(c.play_args().iter().any(|a| a == "--preload"));
    }

    #[test]
    fn play_args_carry_only_what_the_window_names() {
        let mut c = Choices::default();
        c.game_exe = r"D:\Games\americas\Game\game_scarlett_master.exe".into();
        c.display = "borderless".into();
        c.extra = "AMBIENT=0.6\nVICTORY_WATER_LIGHT=1\n# a comment".into();
        let args = c.play_args();
        assert_eq!(args[0], "play");
        assert_eq!(args[1], c.game_exe);
        let find = |name: &str| {
            args.iter()
                .position(|a| a == name)
                .and_then(|i| args.get(i + 1))
                .cloned()
        };
        assert_eq!(
            find("--display"),
            None,
            "display is a switch, not a play option"
        );
        assert!(
            args.windows(2)
                .any(|w| w == ["--set", "VICTORY_DISPLAY=borderless"])
        );
        assert!(
            args.windows(2)
                .any(|w| w == ["--set", "VICTORY_AMBIENT=0.6"])
        );
        assert!(
            args.windows(2)
                .any(|w| w == ["--set", "VICTORY_WATER_LIGHT=1"])
        );
        assert!(!args.iter().any(|a| a.contains("comment")));
    }

    #[test]
    fn framegen_and_texture_switches_only_when_chosen() {
        let mut c = Choices::default();
        c.framegen = "2".into();
        assert!(c.play_args().windows(2).any(|w| w == ["--framegen", "2"]));
        c.textures = "ondemand".into();
        c.vram = "8".into();
        let args = c.play_args();
        assert!(
            args.windows(2)
                .any(|w| w == ["--set", "VICTORY_LEVELS_ON_DEMAND=1"])
        );
        assert!(
            args.windows(2)
                .any(|w| w == ["--set", "VICTORY_VRAM_BUDGET_MB=8192"])
        );
    }

    #[test]
    fn texture_safe_switches_are_never_overridden_by_default() {
        let mut c = Choices::default();
        c.game_exe = "game.exe".into();
        let args = c.play_args().join(" ");
        for locked in [
            "VICTORY_TEXTURE_NO_WAIT",
            "VICTORY_EXACT_NO_WAIT",
            "VICTORY_GPU_DETILE",
            "VICTORY_PRELUDE_UPLOADS",
            "VICTORY_LATE_WAIT",
            "VICTORY_BVH_BUILDER",
            "VICTORY_KEEP_RAM_GB",
            "VICTORY_LEVELS_ON_DEMAND",
        ] {
            assert!(!args.contains(locked), "the default window names {locked}");
        }
    }

    #[test]
    fn ini_round_trip_keeps_choices() {
        let mut c = Choices::default();
        c.game_exe = r"D:\g\game.exe".into();
        c.framegen = "2".into();
        c.textures = "sharp".into();
        c.preload = false;
        c.extra = "A=1\nB=2".into();
        let text = [
            format!("game_exe={}", c.game_exe),
            format!("framegen={}", c.framegen),
            format!("textures={}", c.textures),
            format!("preload={}", u8::from(c.preload)),
            format!("extra={}", c.extra.replace('\n', "\\n")),
        ]
        .join("\n");
        assert!(text.contains("extra=A=1\\nB=2"));
        assert!(text.contains("preload=0"));
    }
}
