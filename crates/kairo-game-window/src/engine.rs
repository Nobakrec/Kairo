//! The game's window on Windows: a plain window with Windows' own browser
//! engine, WebView2, filling it. Everything here runs on one thread, whose
//! messages carry the engine's events and, posted by a thread that reads
//! them, Kairo's.

use std::{
    cell::{Cell, RefCell},
    io::BufRead,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow};
use serde_json::json;
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DownloadStartingEventHandler,
    Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler,
    WebResourceRequestedEventHandler, take_pwstr,
};
use windows::{
    Win32::{
        Foundation::{
            COLORREF, E_POINTER, ERROR_FILE_NOT_FOUND, FILETIME, HGLOBAL, HWND, LPARAM, LRESULT,
            POINT, RECT, WPARAM,
        },
        Graphics::{
            Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
            Gdi::{
                CreateSolidBrush, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
                MonitorFromPoint,
            },
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            },
            DataExchange::{
                AddClipboardFormatListener, CloseClipboard, GetClipboardData, OpenClipboard,
                RemoveClipboardFormatListener,
            },
            LibraryLoader::GetModuleHandleW,
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Threading::{GetCurrentProcess, GetProcessTimes},
        },
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, GetDpiForWindow,
                MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::SetFocus,
            Shell::{
                Common::COMDLG_FILTERSPEC, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog,
                IFileOpenDialog, SHCreateMemStream, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w},
};

use crate::{Control, Failure, Job, LONGEST, PAGE, PAGE_ADDRESS, Report, policy, report, tell};

/// Carries a [`Control`] to the window's thread, as a leaked box in the
/// message's `lparam`.
const CONTROL: u32 = WM_APP + 1;

/// The window's size at first, and its least, on a screen at 100%.
const SIZE: (i32, i32) = (1200, 780);
const LEAST: (i32, i32) = (420, 420);

/// How the engine starts: games may play sounds before the first click, as
/// in Discord's client, and keep up to 100 MB of their files. One left
/// minimized still runs its timers, once a second: at once a minute, its
/// server would think it gone.
const ARGUMENTS: &str = "--autoplay-policy=no-user-gesture-required --disk-cache-size=104857600 --disable-features=msWebOOUI,msPdfOOUI,IntensiveWakeUpThrottling";

/// How often the engine is asked to start, and how long apart.
const TRIES: u32 = 4;
const APART: Duration = Duration::from_millis(400);

/// The oldest engine with all this uses. It updates itself on every Windows
/// that has it, so a computer with an older one is rare.
const OLDEST_ENGINE: &str = "104.0.1293.44";

/// Opens the engine's tools with the window, to look into a game.
const TOOLS: &str = "YAPFAST_GAME_DEVTOOLS";

/// The clipboard's format for text, and the longest address looked for there.
const CF_UNICODETEXT: u32 = 13;
const ADDRESS: usize = 512;

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    /// The window is minimized, and the engine rests.
    static RESTING: Cell<bool> = const { Cell::new(false) };
    /// How many messages the page sent Kairo, and Kairo the page.
    static MESSAGES: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    /// The game's own website, when that's what the window shows.
    static SITE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The engine in the window, once it's there. Its objects are counted
/// references: calls into them go through clones, since the engine sends the
/// window messages meanwhile, which look here again.
#[derive(Clone)]
struct Open {
    controller: ICoreWebView2Controller,
    page: ICoreWebView2,
}

fn opened() -> Option<Open> {
    OPEN.with_borrow(Clone::clone)
}

impl Open {
    /// Fills `window` with the engine's picture.
    fn fit(&self, window: HWND) {
        let mut inside = RECT::default();
        // SAFETY: the window is there, and `inside` is the call's to fill.
        unsafe {
            if GetClientRect(window, &mut inside).is_ok() {
                let _ = self.controller.SetBounds(inside);
            }
        }
    }

    /// Has the engine draw nothing and give back what memory it can while
    /// the window is minimized, or go on once it isn't.
    fn rest(&self, resting: bool) {
        let level = if resting {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        // SAFETY: calls into the engine's objects with plain values.
        unsafe {
            let _ = self.controller.SetIsVisible(!resting);
            if let Ok(page) = self.page.cast::<ICoreWebView2_19>() {
                let _ = page.SetMemoryUsageTargetLevel(level);
            }
        }
    }
}

/// Shows `job`'s game until its window closes.
pub fn show(job: Job) -> Result<()> {
    // SAFETY: neither takes a pointer, and nothing here used windows or COM
    // before. The awareness may be set already, which is as good.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .context("could not start COM")?;
    }
    let began = Instant::now();
    let window = create(&job)?;
    listen(window)?;
    if let Err(error) = start(window, &job) {
        // A window closed meanwhile, by the person or by Kairo, failed
        // nothing.
        if !there(window) {
            return Ok(());
        }
        tell(&Report::Failed(if missing(&error) {
            Failure::NoEngine
        } else {
            Failure::Engine
        }));
        return Err(error);
    }
    let ended = run();
    let (said, told) = MESSAGES.get();
    tracing::info!(
        open_s = began.elapsed().as_secs(),
        cpu_ms = worked().as_millis() as u64,
        said,
        told,
        "a game's window ends"
    );
    ended
}

/// The processor time this process took so far, without the engine's own
/// processes.
fn worked() -> Duration {
    let mut times = [FILETIME::default(); 4];
    let [created, ended, kernel, user] = &mut times;
    // SAFETY: the pseudo handle is this process's, and the times are the
    // call's to fill.
    let _ = unsafe { GetProcessTimes(GetCurrentProcess(), created, ended, kernel, user) };
    let hundreds_of_ns =
        |time: &FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Duration::from_nanos((hundreds_of_ns(kernel) + hundreds_of_ns(user)) * 100)
}

/// Whether the window hasn't been closed.
fn there(window: HWND) -> bool {
    // SAFETY: it takes a handle to a window that's gone.
    unsafe { IsWindow(Some(window)) }.as_bool()
}

/// Whether what went wrong is that this computer has no engine.
fn missing(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<windows::core::Error>()
        .is_some_and(|error| error.code() == ERROR_FILE_NOT_FOUND.to_hresult())
}

/// The thread's messages, until the window is gone.
fn run() -> Result<()> {
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is this call's to fill, and then the others' to
        // read.
        unsafe {
            match GetMessageW(&mut message, None, 0, 0).0 {
                0 => return Ok(()),
                -1 => return Err(windows::core::Error::from_thread().into()),
                _ => {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
    }
}

/// Makes the window, in the middle of the screen the pointer is on, before
/// the engine is there to fill it.
fn create(job: &Job) -> Result<HWND> {
    let title = HSTRING::from(job.title.as_str());
    // 0x00BBGGRR: the page's own backgrounds.
    let back = COLORREF(if job.dark { 0x0014_1211 } else { 0x00f5_f3f2 });
    // SAFETY: the structures are whole and outlive the calls, the strings
    // are NUL-terminated, and `procedure` is a window procedure. The icon is
    // the program's own, 1 in its resources; without one, Windows draws its.
    unsafe {
        let module = GetModuleHandleW(None)?;
        let icon = LoadImageW(
            Some(module.into()),
            PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        )
        .map(|icon| HICON(icon.0))
        .unwrap_or_default();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: module.into(),
            hIcon: icon,
            hIconSm: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: CreateSolidBrush(back),
            lpszClassName: w!("KairoGame"),
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(windows::core::Error::from_thread()).context("could not make a window");
        }
        let place = place();
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("KairoGame"),
            &title,
            WS_OVERLAPPEDWINDOW,
            place.left,
            place.top,
            place.right - place.left,
            place.bottom - place.top,
            None,
            None,
            Some(module.into()),
            None,
        )
        .context("could not make a window")?;
        let dark = BOOL::from(job.dark);
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            size_of::<BOOL>() as u32,
        );
        let _ = ShowWindow(window, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(window);
        Ok(window)
    }
}

/// Where the window opens: [`SIZE`] at the screen's scale, or what fits on
/// it, in its middle.
fn place() -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut dpi, mut same) = (96, 96);
    // SAFETY: each call fills what it's given, or leaves it as it is.
    unsafe {
        let mut pointer = POINT::default();
        let _ = GetCursorPos(&mut pointer);
        let monitor = MonitorFromPoint(pointer, MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(monitor, &mut info);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    }
    centred(info.rcWork, dpi)
}

/// [`SIZE`] at `dpi` in the middle of `area`, with some of it left around.
fn centred(area: RECT, dpi: u32) -> RECT {
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    if width <= 0 || height <= 0 {
        return RECT {
            left: 0,
            top: 0,
            right: SIZE.0,
            bottom: SIZE.1,
        };
    }
    let scaled = |size: i32, room: i32| (size * dpi as i32 / 96).min(room * 19 / 20);
    let (wide, high) = (scaled(SIZE.0, width), scaled(SIZE.1, height));
    let left = area.left + (width - wide) / 2;
    let top = area.top + (height - high) / 2;
    RECT {
        left,
        top,
        right: left + wide,
        bottom: top + high,
    }
}

/// Reads Kairo's controls on a thread of their own, and hands each to the
/// window's. Kairo closing its end, as it does by quitting, closes the
/// window.
fn listen(window: HWND) -> Result<()> {
    let window = window.0 as isize;
    std::thread::Builder::new()
        .name("yapfast-game-input".into())
        .stack_size(128 << 10)
        .spawn(move || {
            let window = HWND(window as _);
            let send = |control: Control| {
                let control = Box::into_raw(Box::new(control));
                // SAFETY: the window's procedure takes the box back. One
                // that's gone doesn't, so this does.
                unsafe {
                    let sent =
                        PostMessageW(Some(window), CONTROL, WPARAM(0), LPARAM(control as isize));
                    if sent.is_err() {
                        drop(Box::from_raw(control));
                    }
                    sent.is_ok()
                }
            };
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(control) => {
                        if !send(control) {
                            return;
                        }
                    }
                    Err(error) => tracing::warn!(%error, "unknown control of a game's window"),
                }
            }
            send(Control::Close);
        })
        .context("could not listen to Kairo")?;
    Ok(())
}

/// Does what Kairo asked.
fn obey(window: HWND, control: Control) {
    match control {
        // SAFETY: the calls take a window that's there: this runs in its
        // procedure.
        Control::Front => unsafe {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
        },
        // SAFETY: as above.
        Control::Close => unsafe {
            let _ = DestroyWindow(window);
        },
        Control::Pick => tell(&Report::Picked(pick(window).ok())),
        Control::Say(_) | Control::Ask { .. } | Control::Tell(_) => {
            let (said, told) = MESSAGES.get();
            MESSAGES.set((said, told + 1));
            if let Some(open) = opened()
                && let Ok(message) = serde_json::to_string(&control)
                && let Err(error) = post(&open.page, &message)
            {
                tracing::warn!(%error, "could not reach a game's page");
            }
        }
    }
}

/// The picture the person picks in Windows' own dialog, over the window,
/// which goes on meanwhile. Closing the dialog is an error too.
fn pick(window: HWND) -> windows::core::Result<PathBuf> {
    // SAFETY: calls into the dialog's own objects, on a thread COM knows,
    // with strings that live through each.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: w!("Pictures"),
            pszSpec: w!("*.png;*.jpg;*.jpeg;*.gif"),
        }])?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)?;
        dialog.Show(Some(window))?;
        let picked = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        Ok(take_pwstr(picked).into())
    }
}

/// Tells Kairo of an address of the game's own website that the person just
/// copied in the window. What's copied anywhere else is nobody's business.
fn copied(window: HWND) {
    // SAFETY: it takes nothing.
    if unsafe { GetForegroundWindow() } != window {
        return;
    }
    let site = SITE.with_borrow(Clone::clone);
    let Some((site, text)) = site.zip(clipboard(window)) else {
        return;
    };
    let address = text.trim();
    if within(address, &site) && !address.contains(char::is_whitespace) {
        tell(&Report::Copied(address.to_owned()));
    }
}

/// The text on the clipboard, when it's no longer than an address.
fn clipboard(window: HWND) -> Option<String> {
    // SAFETY: the clipboard is closed again once it opened, and its text is
    // read within the size Windows says it has, while it's locked.
    unsafe {
        // Others that listen may be reading it too.
        let mut tries = 5;
        while let Err(error) = OpenClipboard(Some(window)) {
            tries -= 1;
            if tries == 0 {
                tracing::warn!(%error, "could not read what was copied");
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|text| {
            let text = HGLOBAL(text.0);
            let start = GlobalLock(text).cast::<u16>();
            if start.is_null() {
                return None;
            }
            let units = (GlobalSize(text) / size_of::<u16>()).min(ADDRESS);
            let units = std::slice::from_raw_parts(start, units);
            let end = units.iter().position(|unit| *unit == 0);
            let read = end.map(|end| String::from_utf16_lossy(&units[..end]));
            let _ = GlobalUnlock(text);
            read
        });
        let _ = CloseClipboard();
        text
    }
}

/// Whether `address` is one of `site`'s, which has no slash at its end.
fn within(address: &str, site: &str) -> bool {
    address
        .strip_prefix(site)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']))
}

/// Whether a download from `address` is a picture or file of `site`'s: made
/// in its page, or from it or a server under its name.
fn gives(address: &str, site: &str) -> bool {
    let address = address.strip_prefix("blob:").unwrap_or(address);
    let under = || {
        let host = address
            .strip_prefix("https://")?
            .split(['/', '?', '#'])
            .next()?;
        let name = site.strip_prefix("https://")?;
        host.strip_suffix(name)?.strip_suffix('.')
    };
    address.starts_with("data:image/") || within(address, site) || under().is_some()
}

/// Hands the window's page a message, as JSON.
fn post(page: &ICoreWebView2, message: &str) -> windows::core::Result<()> {
    // SAFETY: the string is NUL-terminated and lives through the call.
    unsafe { page.PostWebMessageAsJson(&HSTRING::from(message)) }
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows calls this with a window of this class and the
    // message's own parameters: `lparam` points at a RECT for
    // WM_DPICHANGED and at a MINMAXINFO for WM_GETMINMAXINFO, and is the
    // box [`listen`] leaked for CONTROL, which comes once.
    unsafe {
        match message {
            CONTROL => {
                let control = Box::from_raw(lparam.0 as *mut Control);
                obey(window, *control);
                return LRESULT(0);
            }
            WM_SIZE => {
                let minimized = wparam.0 as u32 == SIZE_MINIMIZED;
                if let Some(open) = opened() {
                    if RESTING.replace(minimized) != minimized {
                        open.rest(minimized);
                    }
                    if !minimized {
                        open.fit(window);
                    }
                }
                return LRESULT(0);
            }
            WM_MOVE => {
                if let Some(open) = opened() {
                    let _ = open.controller.NotifyParentWindowPositionChanged();
                }
            }
            WM_SETFOCUS => {
                if let Some(open) = opened() {
                    let _ = open
                        .controller
                        .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let to = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    window,
                    None,
                    to.left,
                    to.top,
                    to.right - to.left,
                    to.bottom - to.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let dpi = GetDpiForWindow(window).max(96) as i32;
                let sizes = &mut *(lparam.0 as *mut MINMAXINFO);
                sizes.ptMinTrackSize = POINT {
                    x: LEAST.0 * dpi / 96,
                    y: LEAST.1 * dpi / 96,
                };
                return LRESULT(0);
            }
            WM_CLIPBOARDUPDATE => {
                copied(window);
                return LRESULT(0);
            }
            WM_DESTROY => {
                if SITE.take().is_some() {
                    let _ = RemoveClipboardFormatListener(window);
                }
                if let Some(open) = OPEN.take() {
                    let _ = open.controller.Close();
                }
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

/// Starts the engine in the window and loads the page with the game in it.
fn start(window: HWND, job: &Job) -> Result<()> {
    let (environment, controller) = engine(window, job)?;
    // SAFETY: it fills the pointer it's given with a string of its own.
    let version = text(|to| unsafe { environment.BrowserVersionString(to) });
    tracing::info!(version, "a game's window has its engine");
    // SAFETY: calls into the engine's objects, on the thread that made them,
    // with values and strings that live through each.
    unsafe {
        let page = controller.CoreWebView2()?;
        if let Ok(controller) = controller.cast::<ICoreWebView2Controller2>() {
            let shade = if job.dark {
                (0x11, 0x12, 0x14)
            } else {
                (0xf2, 0xf3, 0xf5)
            };
            let _ = controller.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: 255,
                R: shade.0,
                G: shade.1,
                B: shade.2,
            });
        }
        restrict(&page, job.site)?;
        let first = if job.site {
            SITE.set(Some(job.origin.clone()));
            if let Err(error) = AddClipboardFormatListener(window) {
                tracing::warn!(%error, "a game's links have to be pasted by hand");
            }
            &job.address
        } else {
            answer(&environment, &page, job)?;
            listen_to_frame(&page, job)?;
            PAGE_ADDRESS
        };
        watch(window, &page, job)?;
        let open = Open { controller, page };
        open.fit(window);
        OPEN.set(Some(open.clone()));
        open.page.Navigate(&HSTRING::from(first))?;
        let _ = SetFocus(Some(window));
        if std::env::var_os(TOOLS).is_some_and(|on| on == "1") {
            let _ = open.page.OpenDevToolsWindow();
        }
    }
    Ok(())
}

/// The engine in the window. The last game's may still be on its way out,
/// and takes a window that comes to it then along: it's asked again.
fn engine(window: HWND, job: &Job) -> Result<(ICoreWebView2Environment, ICoreWebView2Controller)> {
    let mut tries = TRIES;
    loop {
        tries -= 1;
        let started = environment(job)
            .and_then(|environment| Ok((environment.clone(), controller(window, &environment)?)));
        match started {
            Err(error) if tries > 0 && there(window) && !missing(&error) => {
                tracing::warn!(error = format!("{error:#}"), "the engine didn't start");
                std::thread::sleep(APART);
            }
            started => return started,
        }
    }
}

/// The engine, with the games' files in `job`'s folder.
fn environment(job: &Job) -> Result<ICoreWebView2Environment> {
    let options = CoreWebView2EnvironmentOptions::default();
    // SAFETY: nobody else has the options yet.
    unsafe {
        options.set_additional_browser_arguments(ARGUMENTS.into());
        options.set_target_compatible_browser_version(OLDEST_ENGINE.into());
        // Discord's client has none, and a game with ads may wait for them.
        // The games' folder holds nothing of the person's own browsing.
        options.set_enable_tracking_prevention(false);
        // A crash stays on this computer.
        options.set_is_custom_crash_reporting_enabled(true);
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let folder = HSTRING::from(job.folder.as_path());
    let (made, environment) = mpsc::channel::<windows::core::Result<_>>();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        // SAFETY: the folder and the options live through the call.
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |result, environment| {
            result?;
            let _ = made.send(environment.ok_or_else(|| E_POINTER.into()));
            Ok(())
        }),
    )
    .map_err(failure)?;
    Ok(environment
        .recv()
        .map_err(|_| anyhow!("the engine gave nothing"))??)
}

/// The engine in the window.
fn controller(
    window: HWND,
    environment: &ICoreWebView2Environment,
) -> Result<ICoreWebView2Controller> {
    let environment = environment.clone();
    let (made, controller) = mpsc::channel::<windows::core::Result<_>>();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        // SAFETY: the window is this thread's.
        Box::new(move |handler| unsafe {
            environment
                .CreateCoreWebView2Controller(window, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |result, controller| {
            result?;
            let _ = made.send(controller.ok_or_else(|| E_POINTER.into()));
            Ok(())
        }),
    )
    .map_err(failure)?;
    Ok(controller
        .recv()
        .map_err(|_| anyhow!("the engine gave nothing"))??)
}

/// An error of the engine's, with Windows' own at its root when it has one.
fn failure(error: webview2_com::Error) -> anyhow::Error {
    match error {
        webview2_com::Error::WindowsError(error) => error.into(),
        other => anyhow!("{other}"),
    }
}

/// Turns off what makes the window a browser: a game's page gets the frame
/// it plays in, and nothing of the person's. A game's own website keeps what
/// one counts on: its questions, and the engine's word when it won't load.
fn restrict(page: &ICoreWebView2, site: bool) -> windows::core::Result<()> {
    // SAFETY: calls into the engine's objects with plain values.
    unsafe {
        let settings = page.Settings()?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(site)?;
        settings.SetAreDevToolsEnabled(std::env::var_os(TOOLS).is_some())?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsBuiltInErrorPageEnabled(site)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings.SetIsWebMessageEnabled(!site)?;
        // Newer engines' settings, each left as it is on one without it.
        if let Ok(settings) = settings.cast::<ICoreWebView2Settings3>() {
            settings.SetAreBrowserAcceleratorKeysEnabled(false)?;
        }
        if let Ok(settings) = settings.cast::<ICoreWebView2Settings4>() {
            settings.SetIsPasswordAutosaveEnabled(false)?;
            settings.SetIsGeneralAutofillEnabled(false)?;
        }
        if let Ok(settings) = settings.cast::<ICoreWebView2Settings5>() {
            settings.SetIsPinchZoomEnabled(false)?;
        }
        if let Ok(settings) = settings.cast::<ICoreWebView2Settings6>() {
            settings.SetIsSwipeNavigationEnabled(false)?;
        }
        // Microsoft would be asked about the game's address, which has the
        // ticket in it. The window loads nothing else, and downloads nothing.
        // A website may do both.
        if !site && let Ok(settings) = settings.cast::<ICoreWebView2Settings8>() {
            settings.SetIsReputationCheckingRequired(false)?;
        }
    }
    Ok(())
}

/// A string one of the engine's objects gives through `read`.
fn text(read: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut text = PWSTR::null();
    match read(&mut text) {
        Ok(()) => take_pwstr(text),
        Err(_) => String::new(),
    }
}

/// Answers the window's own page from [`PAGE`]. Nothing else of Discord's
/// site loads in the window itself; the game's requests, from inside its
/// frame, go out as they come.
fn answer(
    environment: &ICoreWebView2Environment,
    page: &ICoreWebView2,
    job: &Job,
) -> windows::core::Result<()> {
    let headers = HSTRING::from(format!(
        "Content-Type: text/html; charset=utf-8\nContent-Security-Policy: {}\nReferrer-Policy: origin\nCache-Control: no-store",
        policy(&job.origin)
    ));
    let environment = environment.clone();
    let mut token = 0;
    // SAFETY: calls into the engine's objects, on the thread that made them,
    // with values and strings that live through each.
    unsafe {
        page.AddWebResourceRequestedFilter(
            w!("https://discord.com/*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;
        page.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, request| {
                let Some(request) = request else {
                    return Ok(());
                };
                let asked = request.Request()?;
                let address = text(|to| asked.Uri(to));
                let response = if address == PAGE_ADDRESS {
                    let page = SHCreateMemStream(Some(PAGE.as_bytes()));
                    environment.CreateWebResourceResponse(page.as_ref(), 200, w!("OK"), &headers)?
                } else {
                    environment.CreateWebResourceResponse(None, 404, w!("Not Found"), w!(""))?
                };
                request.SetResponse(&response)
            })),
            &mut token,
        )
    }
}

/// Listens to the window's own page and the game in its frame.
fn listen_to_frame(page: &ICoreWebView2, job: &Job) -> windows::core::Result<()> {
    let game = job.address.clone();
    let open = json!({"open": {
        "title": job.title,
        "address": job.address,
        "origin": job.origin,
        "parameters": job.parameters,
        "dark": job.dark,
        "links": job.links,
    }})
    .to_string();
    let mut token = 0;
    // SAFETY: calls into the engine's objects, on the thread that made them,
    // with values and strings that live through each.
    unsafe {
        page.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |page, message| {
                let (Some(page), Some(message)) = (page, message) else {
                    return Ok(());
                };
                // Only the window's own page speaks for it.
                if text(|to| message.Source(to)) != PAGE_ADDRESS {
                    return Ok(());
                }
                let line = text(|to| message.TryGetWebMessageAsString(to));
                if line == "ready" {
                    return post(&page, &open);
                }
                // As it came, once it reads as something a page may say.
                if line.len() <= 4 * LONGEST
                    && !line.contains('\n')
                    && let Ok(Report::Said(_) | Report::Answered { .. }) =
                        serde_json::from_str(&line)
                {
                    let (said, told) = MESSAGES.get();
                    MESSAGES.set((said + 1, told));
                    report(&line);
                }
                Ok(())
            })),
            &mut token,
        )?;
        // The game's own load, among those of the frames in it.
        let loading = std::rc::Rc::new(std::cell::Cell::new(0));
        let loads = loading.clone();
        page.add_FrameNavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, navigation| {
                if let Some(to) = navigation
                    && text(|address| to.Uri(address)) == game
                {
                    let mut id = 0;
                    to.NavigationId(&mut id)?;
                    loads.set(id);
                }
                Ok(())
            })),
            &mut token,
        )?;
        page.add_FrameNavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |page, navigation| {
                let (Some(page), Some(navigation)) = (page, navigation) else {
                    return Ok(());
                };
                let (mut id, mut loaded) = (0, BOOL::default());
                navigation.NavigationId(&mut id)?;
                navigation.IsSuccess(&mut loaded)?;
                if id != loading.get() || loaded.as_bool() {
                    return Ok(());
                }
                let mut why = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                navigation.WebErrorStatus(&mut why)?;
                // One the next load took the place of.
                if why == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                    return Ok(());
                }
                let mut status = 0;
                if let Ok(navigation) =
                    navigation.cast::<ICoreWebView2NavigationCompletedEventArgs2>()
                {
                    let _ = navigation.HttpStatusCode(&mut status);
                }
                tracing::warn!(error = why.0, status, "a game's page didn't load");
                let why = if status >= 400 {
                    format!("The game didn't load. Its site answered {status}.")
                } else {
                    "The game didn't load. Check your connection.".to_owned()
                };
                post(&page, &json!({"failed": why}).to_string())
            })),
            &mut token,
        )
    }
}

/// Listens to the engine for as long as the window is there.
fn watch(window: HWND, page: &ICoreWebView2, job: &Job) -> windows::core::Result<()> {
    let site = job.site.then(|| job.origin.clone());
    let own = site.clone();
    let mut token = 0;
    // SAFETY: calls into the engine's objects, on the thread that made them,
    // with values and strings that live through each.
    unsafe {
        // The window stays on its page, or the game's own website: a game
        // that wants a link opened asks Kairo. A link one opens itself, which
        // only some may, goes to Kairo too, when the person clicked it.
        page.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, navigation| {
                let Some(navigation) = navigation else {
                    return Ok(());
                };
                let to = text(|to| navigation.Uri(to));
                let Some(site) = &site else {
                    return navigation.SetCancel(to != PAGE_ADDRESS);
                };
                if within(&to, site) {
                    return Ok(());
                }
                navigation.SetCancel(true)?;
                let mut clicked = BOOL::default();
                navigation.IsUserInitiated(&mut clicked)?;
                if clicked.as_bool() {
                    tell(&Report::Link(to));
                }
                Ok(())
            })),
            &mut token,
        )?;
        page.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, asked| {
                let Some(asked) = asked else {
                    return Ok(());
                };
                asked.SetHandled(true)?;
                let mut clicked = BOOL::default();
                asked.IsUserInitiated(&mut clicked)?;
                if clicked.as_bool() {
                    tell(&Report::Link(text(|to| asked.Uri(to))));
                }
                Ok(())
            })),
            &mut token,
        )?;
        page.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, asked| {
                let Some(asked) = asked else {
                    return Ok(());
                };
                asked.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                // Sound is all a game may have without asking.
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                asked.PermissionKind(&mut kind)?;
                if kind == COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY {
                    asked.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        // A game's own website may give what was drawn on it to keep; nothing
        // else downloads.
        if let Ok(page) = page.cast::<ICoreWebView2_4>() {
            page.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |_, download| {
                    let Some(download) = download else {
                        return Ok(());
                    };
                    download.SetCancel(true)?;
                    if let Some(site) = &own {
                        let file = download.DownloadOperation()?;
                        if gives(&text(|to| file.Uri(to)), site) {
                            download.SetCancel(false)?;
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        let framed = !job.site;
        page.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |page, failed| {
                let (Some(page), Some(failed)) = (page, failed) else {
                    return Ok(());
                };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                failed.ProcessFailedKind(&mut kind)?;
                tracing::warn!(kind = kind.0, "part of a game's window stopped");
                match kind {
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                    | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                        tell(&Report::Failed(Failure::Engine));
                        DestroyWindow(window)
                    }
                    COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED if framed => {
                        post(&page, &json!({"failed": "The game crashed."}).to_string())
                    }
                    // The engine starts the others again itself.
                    _ => Ok(()),
                }
            })),
            &mut token,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_opens_in_the_middle_and_fits_its_screen() {
        let screen = |right, bottom| RECT {
            left: 0,
            top: 0,
            right,
            bottom,
        };
        let wide = centred(screen(1920, 1040), 96);
        assert_eq!((wide.left, wide.top), (360, 130));
        assert_eq!((wide.right, wide.bottom), (1560, 910));
        // A screen on its side is narrower than the window.
        let tall = centred(screen(1080, 1880), 96);
        assert_eq!((tall.left, tall.right), (27, 1053));
        // On a screen at 200% it's as large as it looks at 100%.
        let sharp = centred(screen(3840, 2080), 192);
        assert_eq!(
            (sharp.right - sharp.left, sharp.bottom - sharp.top),
            (2400, 1560)
        );
        // A screen that says nothing.
        assert_eq!(centred(RECT::default(), 96).right, 1200);
    }

    #[test]
    fn a_games_own_website_is_known_by_its_whole_name() {
        let site = "https://example.com";
        for address in ["", "/", "/en/?c=1", "?c=1"] {
            assert!(within(&format!("{site}{address}"), site));
        }
        for address in [
            "https://example.com.evil.test/",
            "https://example.com@evil.test/",
            "http://example.com/",
            "https://www.example.com/",
        ] {
            assert!(!within(address, site), "{address}");
        }
        for address in [
            "blob:https://example.com/1b4e",
            "data:image/gif;base64,R0lG",
            "https://example.com/album.gif",
            "https://files.example.com/album.gif",
        ] {
            assert!(gives(address, site), "{address}");
        }
        for address in [
            "blob:https://evil.test/1b4e",
            "data:text/html,hi",
            "https://evil-example.com/album.gif",
            "https://files.example.com@evil.test/album.gif",
        ] {
            assert!(!gives(address, site), "{address}");
        }
    }
}
