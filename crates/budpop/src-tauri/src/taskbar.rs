//! Battery indicators drawn on the Windows taskbar, next to the tray icons.

use budpop_bt::{HeadsetState, ShapeFamily};
use tauri::{AppHandle, Manager};

use crate::i18n::Language;
use crate::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Icon {
    Headphones,
    Gamepad,
}

/// One device on the taskbar: its icon followed by a single level.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Indicator {
    /// Id of the device, to show its popup when clicked.
    id: String,
    icon: Icon,
    text: String,
    charging: bool,
}

/// Starts the thread that draws the indicators. Call once at startup.
pub fn start(app: &AppHandle) {
    #[cfg(windows)]
    win32::start(app.clone());
    refresh(app);
}

/// Updates the indicators. Call whenever a device or the settings change.
pub fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let indicators = if state.settings().taskbar_indicators {
        let headsets = state.engine().map(|e| e.headsets()).unwrap_or_default();
        indicators(&headsets, Language::current())
    } else {
        Vec::new()
    };
    #[cfg(windows)]
    win32::set(indicators);
    #[cfg(not(windows))]
    drop(indicators);
}

fn indicators(headsets: &[HeadsetState], language: Language) -> Vec<Indicator> {
    headsets
        .iter()
        .filter(|h| h.connected)
        .filter_map(|h| indicator(h, language))
        .collect()
}

/// `None` while the battery is unknown.
fn indicator(headset: &HeadsetState, language: Language) -> Option<Indicator> {
    // Earbuds have several batteries but get one level: the bud that runs out
    // first. The case does not count, it is not what is being used.
    let lowest_bud = [headset.left, headset.right]
        .into_iter()
        .filter_map(|b| Some((b.level?, b.charging)))
        .min_by_key(|(level, _)| *level);
    let (text, charging) = match (headset.single, lowest_bud) {
        (Some(level), _) if headset.single_approximate => (
            language.battery_step(level).to_string(),
            headset.single_charging,
        ),
        (Some(level), _) => (format!("{level}%"), headset.single_charging),
        (None, Some((level, charging))) => (format!("{level}%"), charging),
        // Some controllers hide their level while charging.
        (None, None) if headset.single_charging => (String::new(), true),
        (None, None) => return None,
    };
    let icon = match headset.family {
        ShapeFamily::Stem | ShapeFamily::Bean | ShapeFamily::Headphones => Icon::Headphones,
        ShapeFamily::Gamepad | ShapeFamily::PlayStation => Icon::Gamepad,
    };
    Some(Indicator {
        id: headset.id.clone(),
        icon,
        text,
        charging,
    })
}

/// Width of `gamepad_icon` for a height in pixels.
#[cfg_attr(not(windows), allow(dead_code))]
fn gamepad_icon_width(height: i32) -> i32 {
    (height * 19 + 8) / 16
}

/// Outline of a controller in the style of the Windows icons, as tall as the
/// headphones one: how much each pixel is covered, by rows.
#[cfg_attr(not(windows), allow(dead_code))]
fn gamepad_icon(height: i32) -> Vec<u8> {
    type Point = (f32, f32);
    /// Height of the grid the shape is defined on.
    const GRID: f32 = 16.0;
    /// Horizontal center of the shape.
    const CENTER: f32 = 9.5;
    const STROKE: f32 = 1.1;
    const DOT: f32 = 1.8;
    const CURVE_STEPS: i32 = 8;
    /// Right half of the body, from the top to the bottom, as Bezier curves
    /// joined by straight lines. The left half mirrors it.
    const BODY: [[Point; 4]; 5] = [
        [(CENTER, 1.35); 4],
        [(13.1, 1.35), (15.4, 1.35), (16.6, 3.05), (17.2, 5.9)],
        [(17.9, 10.8), (18.4, 13.4), (17.6, 14.65), (16.45, 14.65)],
        [(16.45, 14.65), (15.25, 14.65), (14.5, 13.8), (13.8, 12.65)],
        [(13.1, 11.55), (12.6, 10.85), (12.15, 10.55), (11.4, 10.55)],
    ];
    const PAD: [(Point, Point); 2] = [((4.8, 6.0), (8.0, 6.0)), ((6.4, 4.4), (6.4, 7.6))];
    const BUTTONS: [Point; 2] = [(13.4, 4.8), (11.7, 7.2)];

    let mut outline: Vec<Point> = Vec::new();
    for [a, b, c, d] in BODY {
        for step in 0..=CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            let u = 1.0 - t;
            let mix = |a: f32, b: f32, c: f32, d: f32| {
                u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
            };
            outline.push((mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1)));
        }
    }
    outline.push((CENTER, 10.55));

    /// Distance from a point to a segment.
    fn distance(p: Point, (a, b): (Point, Point)) -> f32 {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx * dx + dy * dy;
        let t = if length > 0.0 {
            (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
    }

    let scale = height as f32 / GRID;
    let width = gamepad_icon_width(height);
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let p = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            let mirrored = (CENTER + (p.0 - CENTER).abs(), p.1);
            let body = outline
                .windows(2)
                .map(|pair| distance(mirrored, (pair[0], pair[1])));
            let pad = PAD.iter().map(|&line| distance(p, line));
            let lines = body.chain(pad).fold(f32::MAX, f32::min) - STROKE / 2.0;
            let buttons = BUTTONS
                .iter()
                .map(|&center| distance(p, (center, center)))
                .fold(f32::MAX, f32::min)
                - DOT / 2.0;
            // One pixel wide soft edge.
            let coverage = (0.5 - lines.min(buttons) * scale).clamp(0.0, 1.0);
            pixels.push((coverage * 255.0).round() as u8);
        }
    }
    pixels
}

/// The indicators are a layered child window of the taskbar, so they move,
/// hide and stay below full-screen apps together with it.
///
/// A child window ties the input of its thread to the one of the taskbar. It
/// lives in its own thread, which never waits for the rest of the app.
#[cfg(windows)]
mod win32 {
    use std::cell::RefCell;
    use std::sync::Mutex;
    use std::thread;

    use tauri::{AppHandle, Manager};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GdiFlush,
        GetTextExtentPoint32W, GetTextFaceW, SelectObject, SetBkMode, SetTextColor, TextOutW,
        AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER,
        BLENDFUNCTION, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS, FW_NORMAL, HDC, HFONT,
        OUT_DEFAULT_PRECIS, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{
        GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW,
        FindWindowW, GetMessageW, GetWindow, GetWindowRect, IsWindow, IsWindowVisible, LoadCursorW,
        RegisterClassW, SetTimer, SetWindowPos, UpdateLayeredWindow, GW_HWNDPREV, HWND_TOP,
        IDC_ARROW, MA_NOACTIVATE, MSG, SWP_NOACTIVATE, SWP_SHOWWINDOW, ULW_ALPHA, WM_LBUTTONUP,
        WM_MOUSEACTIVATE, WM_TIMER, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_NOPARENTNOTIFY,
    };

    use super::{Icon, Indicator};
    use crate::popup::PopupReason;
    use crate::AppState;

    const CLASS: PCWSTR = w!("BudPopTaskbar");
    /// How often the indicators follow the taskbar and the latest levels.
    const TICK_MS: u32 = 500;

    // Sizes in logical pixels.
    const ICON_SIZE: i32 = 16;
    const TEXT_SIZE: i32 = 14;
    const BOLT_SIZE: i32 = 11;
    const ICON_GAP: i32 = 5;
    const BOLT_GAP: i32 = 2;
    /// Space at each side of an indicator.
    const PADDING: i32 = 8;

    // The same in both icon fonts.
    const GLYPH_HEADPHONES: &str = "\u{E7F6}";
    const GLYPH_BOLT: &str = "\u{E945}";

    /// What the taskbar must show.
    static WANTED: Mutex<Vec<Indicator>> = Mutex::new(Vec::new());

    thread_local! {
        static STRIP: RefCell<Option<Strip>> = const { RefCell::new(None) };
    }

    pub fn set(indicators: Vec<Indicator>) {
        *WANTED.lock().unwrap() = indicators;
    }

    pub fn start(app: AppHandle) {
        let spawned = thread::Builder::new()
            .name("budpop-taskbar".into())
            .spawn(move || run(app));
        if let Err(e) = spawned {
            log::error!("cannot start the taskbar indicators: {e}");
        }
    }

    fn run(app: AppHandle) {
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 || SetTimer(None, 0, TICK_MS, None) == 0 {
                log::error!("cannot set up the taskbar indicators");
                return;
            }
            STRIP.set(Some(Strip::new(app)));
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_TIMER && msg.hwnd.is_invalid() {
                    with_strip(Strip::update);
                } else {
                    DispatchMessageW(&msg);
                }
            }
        }
    }

    /// Does nothing when called again from a message sent during `f`.
    fn with_strip(f: impl FnOnce(&mut Strip)) {
        STRIP.with(|strip| {
            if let Ok(mut strip) = strip.try_borrow_mut() {
                if let Some(strip) = strip.as_mut() {
                    f(strip);
                }
            }
        });
    }

    extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                with_strip(|strip| strip.click(x));
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    /// Everything the image depends on.
    #[derive(PartialEq)]
    struct Look {
        indicators: Vec<Indicator>,
        dpi: i32,
        height: i32,
        light: bool,
    }

    struct Strip {
        app: AppHandle,
        hwnd: Option<HWND>,
        shown: Option<Look>,
        width: i32,
        /// Right edge of each indicator, to tell which one is clicked.
        edges: Vec<i32>,
        place: Option<(i32, i32, i32)>,
        create_failed: bool,
    }

    impl Strip {
        fn new(app: AppHandle) -> Self {
            Self {
                app,
                hwnd: None,
                shown: None,
                width: 0,
                edges: Vec::new(),
                place: None,
                create_failed: false,
            }
        }

        fn click(&self, x: i32) {
            let Some(look) = &self.shown else { return };
            let Some(index) = self.edges.iter().position(|&edge| x < edge) else {
                return;
            };
            if let Some(engine) = self.app.state::<AppState>().engine() {
                engine.show_popup(look.indicators[index].id.clone(), PopupReason::Preview);
            }
        }

        fn remove(&mut self) {
            if let Some(hwnd) = self.hwnd.take() {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            self.shown = None;
            self.place = None;
        }

        fn update(&mut self) {
            let indicators = WANTED.lock().unwrap().clone();
            let taskbar = Taskbar::find();
            let Some(taskbar) = taskbar.filter(|_| !indicators.is_empty()) else {
                self.remove();
                return;
            };
            // Restarting Explorer destroys the taskbar and its children.
            if self
                .hwnd
                .is_some_and(|h| !unsafe { IsWindow(Some(h)) }.as_bool())
            {
                self.hwnd = None;
                self.shown = None;
                self.place = None;
            }
            let Some(hwnd) = self.hwnd.or_else(|| self.create(&taskbar)) else {
                return;
            };

            let look = Look {
                indicators,
                dpi: taskbar.dpi,
                height: taskbar.height,
                light: light_taskbar(),
            };
            if self.shown.as_ref() != Some(&look) {
                let Some((width, edges)) = draw(hwnd, &look) else {
                    return;
                };
                self.width = width;
                self.edges = edges;
                self.shown = Some(look);
            }

            let place = (taskbar.tray_left - self.width, self.width, taskbar.height);
            if self.place != Some(place) || covered(hwnd) {
                let (x, width, height) = place;
                let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
                let moved =
                    unsafe { SetWindowPos(hwnd, Some(HWND_TOP), x, 0, width, height, flags) };
                self.place = moved.is_ok().then_some(place);
            }
        }

        fn create(&mut self, taskbar: &Taskbar) -> Option<HWND> {
            let created = unsafe {
                CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_NOPARENTNOTIFY,
                    CLASS,
                    w!("BudPop"),
                    WS_CHILD | WS_CLIPSIBLINGS,
                    0,
                    0,
                    1,
                    1,
                    Some(taskbar.hwnd),
                    None,
                    None,
                    None,
                )
            };
            match created {
                Ok(hwnd) => {
                    self.hwnd = Some(hwnd);
                    self.create_failed = false;
                }
                // Tried again on the next tick, but logged once.
                Err(e) if !self.create_failed => {
                    log::error!("cannot create the taskbar indicators: {e}");
                    self.create_failed = true;
                }
                Err(_) => {}
            }
            self.hwnd
        }
    }

    struct Taskbar {
        hwnd: HWND,
        dpi: i32,
        height: i32,
        /// Left edge of the tray icons, relative to the taskbar.
        tray_left: i32,
    }

    impl Taskbar {
        /// The taskbar of the main monitor. `None` when it is vertical: the
        /// indicators would not fit.
        fn find() -> Option<Taskbar> {
            unsafe {
                let hwnd = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
                let tray = FindWindowExW(Some(hwnd), None, w!("TrayNotifyWnd"), None).ok()?;
                let (mut bar, mut icons) = (RECT::default(), RECT::default());
                GetWindowRect(hwnd, &mut bar).ok()?;
                GetWindowRect(tray, &mut icons).ok()?;
                let (width, height) = (bar.right - bar.left, bar.bottom - bar.top);
                (width > height && height > 0).then_some(Taskbar {
                    hwnd,
                    dpi: GetDpiForWindow(hwnd) as i32,
                    height,
                    tray_left: icons.left - bar.left,
                })
            }
        }
    }

    /// Whether another part of the taskbar was raised above the indicators.
    fn covered(hwnd: HWND) -> bool {
        unsafe {
            let mut own = RECT::default();
            if GetWindowRect(hwnd, &mut own).is_err() {
                return false;
            }
            let mut above = GetWindow(hwnd, GW_HWNDPREV);
            while let Ok(other) = above {
                let mut rect = RECT::default();
                if IsWindowVisible(other).as_bool()
                    && GetWindowRect(other, &mut rect).is_ok()
                    && rect.left < own.right
                    && rect.right > own.left
                    && rect.top < own.bottom
                    && rect.bottom > own.top
                {
                    return true;
                }
                above = GetWindow(other, GW_HWNDPREV);
            }
            false
        }
    }

    /// The taskbar has its own light or dark setting, apart from the apps.
    fn light_taskbar() -> bool {
        windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|key| key.get_u32("SystemUsesLightTheme"))
            .is_ok_and(|value| value != 0)
    }

    struct Fonts {
        icon: HFONT,
        text: HFONT,
        bolt: HFONT,
    }

    /// A piece of an indicator and where it goes.
    enum Run {
        Text {
            font: HFONT,
            text: Vec<u16>,
            x: i32,
            height: i32,
        },
        /// Drawn here: the only controller of the icon fonts is a plain pill.
        Gamepad { x: i32, height: i32 },
    }

    /// Paints the window. Returns its width and the right edge of each
    /// indicator.
    fn draw(hwnd: HWND, look: &Look) -> Option<(i32, Vec<i32>)> {
        let px = |logical: i32| (logical * look.dpi + 48) / 96;
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            // Windows 11 fonts first, then the ones of Windows 10.
            let icon_fonts = [w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets")];
            let text_fonts = [w!("Segoe UI Variable Text"), w!("Segoe UI")];
            let fonts = Fonts {
                icon: font(dc, &icon_fonts, px(ICON_SIZE)),
                text: font(dc, &text_fonts, px(TEXT_SIZE)),
                bolt: font(dc, &icon_fonts, px(BOLT_SIZE)),
            };
            let (runs, edges) = lay_out(dc, look, &fonts, px);
            let width = edges.last().copied().unwrap_or(0);
            let painted = paint(hwnd, dc, look, &runs, width);
            // Before deleting the fonts, which must not be in use.
            let _ = DeleteDC(dc);
            for font in [fonts.icon, fonts.text, fonts.bolt] {
                let _ = DeleteObject(font.into());
            }
            painted.then_some((width, edges))
        }
    }

    unsafe fn lay_out(
        dc: HDC,
        look: &Look,
        fonts: &Fonts,
        px: impl Fn(i32) -> i32,
    ) -> (Vec<Run>, Vec<i32>) {
        let mut runs = Vec::new();
        let mut edges = Vec::new();
        let mut x = 0;
        for indicator in &look.indicators {
            x += px(PADDING);
            let mut parts = Vec::new();
            match indicator.icon {
                Icon::Headphones => parts.push((fonts.icon, GLYPH_HEADPHONES, 0)),
                Icon::Gamepad => {
                    let height = px(ICON_SIZE);
                    runs.push(Run::Gamepad { x, height });
                    x += super::gamepad_icon_width(height);
                }
            }
            if !indicator.text.is_empty() {
                parts.push((fonts.text, &indicator.text, px(ICON_GAP)));
            }
            if indicator.charging {
                parts.push((fonts.bolt, GLYPH_BOLT, px(BOLT_GAP)));
            }
            for (font, text, gap) in parts {
                let text: Vec<u16> = text.encode_utf16().collect();
                let mut size = SIZE::default();
                SelectObject(dc, font.into());
                let _ = GetTextExtentPoint32W(dc, &text, &mut size);
                x += gap;
                runs.push(Run::Text {
                    font,
                    text,
                    x,
                    height: size.cy,
                });
                x += size.cx;
            }
            x += px(PADDING);
            edges.push(x);
        }
        (runs, edges)
    }

    unsafe fn paint(hwnd: HWND, dc: HDC, look: &Look, runs: &[Run], width: i32) -> bool {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative: rows go from top to bottom.
                biHeight: -look.height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            return false;
        };
        let previous = SelectObject(dc, bitmap.into());

        // GDI knows nothing about transparency: white text on the black bitmap
        // gives how much each pixel is covered, which becomes its alpha.
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        for run in runs {
            if let Run::Text {
                font,
                text,
                x,
                height,
            } = run
            {
                SelectObject(dc, (*font).into());
                let _ = TextOutW(dc, *x, (look.height - height) / 2, text);
            }
        }
        let _ = GdiFlush();
        let pixels =
            std::slice::from_raw_parts_mut(bits.cast::<u32>(), (width * look.height) as usize);
        for run in runs {
            if let Run::Gamepad { x, height } = *run {
                let top = (look.height - height) / 2;
                let columns = super::gamepad_icon_width(height) as usize;
                for (row, line) in super::gamepad_icon(height).chunks(columns).enumerate() {
                    let start = (top + row as i32) * width + x;
                    for (column, &coverage) in line.iter().enumerate() {
                        // The icon can be taller than a very thin taskbar.
                        if let Some(pixel) = pixels.get_mut((start as usize).wrapping_add(column)) {
                            *pixel = coverage as u32;
                        }
                    }
                }
            }
        }
        for pixel in pixels {
            let coverage = *pixel & 0xFF;
            let color = if look.light {
                0
            } else {
                coverage * 0x0001_0101
            };
            // Fully transparent pixels would let clicks through.
            *pixel = coverage.max(1) << 24 | color;
        }

        let size = SIZE {
            cx: width,
            cy: look.height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        let updated = UpdateLayeredWindow(
            hwnd,
            None,
            None,
            Some(&size),
            Some(dc),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        SelectObject(dc, previous);
        let _ = DeleteObject(bitmap.into());
        if let Err(e) = &updated {
            log::error!("cannot draw the taskbar indicators: {e}");
        }
        updated.is_ok()
    }

    /// The first installed font of the list, or the last one.
    unsafe fn font(dc: HDC, names: &[PCWSTR], size: i32) -> HFONT {
        let mut chosen = HFONT::default();
        for &name in names {
            let _ = DeleteObject(chosen.into());
            chosen = CreateFontW(
                -size,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                name,
            );
            // Windows silently picks another font when one is missing.
            let previous = SelectObject(dc, chosen.into());
            let mut face = [0u16; 64];
            let len = GetTextFaceW(dc, Some(&mut face)) as usize;
            SelectObject(dc, previous);
            if face[..len.saturating_sub(1)] == *name.as_wide() {
                break;
            }
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popup::sample_headset;
    use budpop_bt::Battery;

    fn shown(headset: &HeadsetState) -> Option<(Icon, String, bool)> {
        indicator(headset, Language::English).map(|i| (i.icon, i.text, i.charging))
    }

    #[test]
    fn earbuds_show_the_lowest_bud() {
        let mut buds = sample_headset(ShapeFamily::Stem);
        buds.left = Battery::new(Some(80), true);
        buds.right = Battery::new(Some(30), false);
        buds.case = Battery::new(Some(10), true);
        assert_eq!(shown(&buds), Some((Icon::Headphones, "30%".into(), false)));
        buds.right = Battery::UNKNOWN;
        assert_eq!(shown(&buds), Some((Icon::Headphones, "80%".into(), true)));
        buds.left = Battery::UNKNOWN;
        assert_eq!(shown(&buds), None);
    }

    #[test]
    fn controllers_show_what_they_report() {
        let mut pad = sample_headset(ShapeFamily::Gamepad);
        assert_eq!(shown(&pad), Some((Icon::Gamepad, "80%".into(), false)));
        pad.single_approximate = true;
        assert_eq!(shown(&pad), Some((Icon::Gamepad, "Full".into(), false)));
        pad.single = None;
        assert_eq!(shown(&pad), None);
        pad.single_charging = true;
        assert_eq!(shown(&pad), Some((Icon::Gamepad, String::new(), true)));
    }

    #[test]
    fn gamepad_icon_is_not_cut() {
        for height in [16, 20, 24, 32] {
            let icon = gamepad_icon(height);
            let width = gamepad_icon_width(height) as usize;
            assert_eq!(icon.len(), width * height as usize);
            assert!(icon.iter().any(|&c| c > 200));
            // Pixels at the borders are partly empty: the outline ends there.
            let rows: Vec<&[u8]> = icon.chunks(width).collect();
            let edges = [rows[0], rows[rows.len() - 1]].concat();
            assert!(edges.iter().all(|&c| c < 200));
            assert!(rows.iter().all(|r| r[0] < 200 && r[width - 1] < 200));
        }
    }

    #[test]
    fn disconnected_devices_are_left_out() {
        let mut buds = sample_headset(ShapeFamily::Bean);
        buds.connected = false;
        assert!(indicators(&[buds], Language::English).is_empty());
    }
}
