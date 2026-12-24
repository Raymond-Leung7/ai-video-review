#![windows_subsystem = "windows"]
//! 审片：看片、标意见、一键复制给 AI。一个文件，双击就开，关掉窗口什么都不剩。
//!   Review.exe [片子或文件夹…]    打开；已经开着就交给那个窗口
//!   Review.exe --browser [片子…]  不开自己的窗口，用默认浏览器看；网页关了，过一会儿自己退。电脑上没有 WebView2 时自动这样
//!   Review.exe --serve            只起后台不开窗口，自检用
//!   Review.exe --quit             请开着的窗口存好、关掉，安装程序换文件之前用。只管同一个 exe 开的，别处的便携版不动
//! 自检还用到几个环境变量：REVIEW_PORT、REVIEW_DATA 换位置，REVIEW_PAGE 换界面文件，REVIEW_TEST 静音并让自检能接上来（REVIEW_CDP）
mod srv;
use serde_json::{Value, json};
use std::{env, fs, io::{Read, Write}, net::{TcpListener, TcpStream}, path::PathBuf, sync::{Mutex, atomic::{AtomicBool, Ordering}}, thread, time::{Duration, Instant}};
use tao::{
    dpi::{LogicalSize, PhysicalSize}, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows}, window::{Fullscreen, Icon, Theme, WindowBuilder},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler};
use windows::{Win32::{Foundation::{HWND, RECT}, System::Com::*, UI::{Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::*}}, core::{HSTRING, w}};
use wry::{DragDropEvent, WebContext, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

enum Msg { Show(Vec<String>), Open(Vec<String>), Hover(bool), Page(String), Title(String), Quit }
static BYE: AtomicBool = AtomicBool::new(false); // 正在关：再双击图标就等它关完，另开一个
fn var(k: &str) -> Option<String> { env::var(k).ok().filter(|s| !s.is_empty()) }

fn main() {
    let args: Vec<String> = env::args().skip(1).collect(); let (serve, web) = (args.iter().any(|a| a == "--serve"), args.iter().any(|a| a == "--browser"));
    let files: Vec<String> = args.iter().filter(|a| !a.starts_with("--")).map(|a| srv::clean(a)).filter(|a| !a.is_empty()).collect();
    let port = var("REVIEW_PORT").and_then(|p| p.parse().ok()).unwrap_or(4690); let t0 = Instant::now();
    if args.iter().any(|a| a == "--quit") { if ask(port, "/api/quit", Some(json!(srv::me()).to_string())).is_some() { while t0.elapsed() < Duration::from_secs(6) && ask(port, "/api/ping", None).is_some() { thread::sleep(Duration::from_millis(60)) } } return }
    let l = loop { match TcpListener::bind(("127.0.0.1", port)) { // 只开一个：已经开着就把片子交过去，自己退下
        Ok(l) => break l, Err(_) if serve => std::process::exit(1), Err(_) if web && ask(port, "/api/ping", None).is_some_and(|s| s.contains("review")) => { ask(port, "/api/allow", Some(json!(files).to_string())); return browse(port, &files) } Err(_) if hand_over(port, &files) => return,
        Err(_) if t0.elapsed() < Duration::from_secs(4) && ask(port, "/api/ping", None).is_none_or(|s| s.contains("bye")) => thread::sleep(Duration::from_millis(60)), // 上一个正在关
        Err(_) => break TcpListener::bind(("127.0.0.1", 0)).unwrap_or_else(|e| fail(&e.to_string())),
    } };
    let port = l.local_addr().map(|a| a.port()).unwrap_or(port); srv::allow(&files);
    let data = var("REVIEW_DATA").map(PathBuf::from).unwrap_or_else(|| { let here = env::current_exe().ok().and_then(|p| Some(p.parent()?.join("data"))).unwrap_or_default(); match var("LOCALAPPDATA") { Some(a) if !here.is_dir() => PathBuf::from(a).join("Review"), _ => here } }); // 旁边有 data 就用旁边的，没有就放到系统给程序存东西的地方
    if let Err(e) = fs::create_dir_all(&data) { if serve { std::process::exit(1) } fail(&format!("cannot create the data folder 存意见的文件夹建不了: {} ({e})", data.display())) }
    let log = data.join("error.log"); std::panic::set_hook(Box::new(move |e| { let _ = fs::create_dir_all(log.parent().unwrap_or(&log)); if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&log) { let _ = writeln!(f, "{:?} {e}", std::time::SystemTime::now()); } }));
    let cfg = |show, quit| srv::Cfg { data, page: var("REVIEW_PAGE").map(Into::into), show, quit };
    if serve { let _ = srv::CFG.set(cfg(None, None)); return srv::run(l) }
    if web || wry::webview_version().is_err() { // 用浏览器看。网页说关了，一分半没动静就退；一直没消息（浏览器让它睡了），等半小时
        let _ = srv::CFG.set(cfg(Some(Box::new(move |f| browse(port, &f))), None)); thread::spawn(move || srv::run(l)); browse(port, &files); let tick = Duration::from_millis(if var("REVIEW_TEST").is_some() { 200 } else { 10_000 }); let (mut seen, mut idle) = (0, 0);
        loop { thread::sleep(tick); let n = srv::SEEN.load(Ordering::Relaxed); if n != seen { (seen, idle) = (n, 0) } else { idle += 1 } if idle >= if srv::GONE.load(Ordering::Relaxed) { 9 } else { 180 } { return } }
    }

    let el = EventLoopBuilder::<Msg>::with_user_event().build(); let px = el.create_proxy(); let (p, p0) = (Mutex::new(px.clone()), Mutex::new(px.clone()));
    let _ = srv::CFG.set(cfg(Some(Box::new(move |f| { if let Ok(p) = p.lock() { let _ = p.send_event(Msg::Show(f)); } })), Some(Box::new(move || { if let Ok(p) = p0.lock() { let _ = p.send_event(Msg::Quit); } }))));
    thread::spawn(move || srv::run(l));

    // 窗口：第一次铺满，以后记得上次的大小和位置。屏幕换过、窗口跑到外面，系统会自己挪回来
    let test = var("REVIEW_TEST").is_some(); let file = srv::data().join("window.json"); let was: Value = fs::read(&file).ok().and_then(|s| serde_json::from_slice(&s).ok()).unwrap_or_default(); let spot = was["rect"].as_array().and_then(|r| { let n: Vec<i32> = r.iter().filter_map(|x| Some(x.as_i64()? as i32)).collect(); n.try_into().ok() }).filter(|r: &[i32; 4]| r[2] - r[0] > 300 && r[3] - r[1] > 200);
    let (theme, back) = look(srv::light());
    let win = WindowBuilder::new().with_title(srv::say("Review", "审片")).with_theme(Some(theme)).with_background_color(back).with_visible(false).with_inner_size(LogicalSize::new(1440., 860.)).with_min_inner_size(LogicalSize::new(860., 540.)).with_maximized(spot.is_none() || was["max"] == true).with_window_icon(Icon::from_resource(1, None).ok()).with_taskbar_icon(Icon::from_resource(1, Some(PhysicalSize::new(256, 256))).ok()).build(&el).unwrap_or_else(|e| fail(&e.to_string()));
    let hwnd = HWND(win.hwnd() as _); if let Some(r) = spot { let p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, showCmd: SW_HIDE.0 as u32, rcNormalPosition: RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] }, ..Default::default() }; let _ = unsafe { SetWindowPlacement(hwnd, &p) }; }
    win.set_visible(true);
    let mut ctx = WebContext::new(Some(srv::data().join("webview"))); let home = address(port, &[]);
    let mut flags = String::from("--autoplay-policy=no-user-gesture-required --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,HardwareMediaKeyHandling,MediaSessionService"); if test { flags += " --mute-audio"; if let Some(p) = var("REVIEW_CDP") { flags += &format!(" --remote-debugging-port={p}") } }
    let at = address(port, &files); let t1 = Instant::now();
    let web = loop { // 上一个窗口刚关，它的界面可能还没退干净，等一下再试
        let (p1, p2, p3, own) = (px.clone(), px.clone(), px.clone(), home.clone());
        let b = WebViewBuilder::new_with_web_context(&mut ctx).with_url(&at).with_background_color(back).with_additional_browser_args(&flags).with_browser_accelerator_keys(false).with_hotkeys_zoom(false).with_general_autofill_enabled(false).with_devtools(test)
            .with_navigation_handler(move |u| u.starts_with(&own) || u.starts_with("about:"))
            .with_ipc_handler(move |r| { let _ = p1.send_event(Msg::Page(r.body().clone())); })
            .with_document_title_changed_handler(move |t| { let _ = p2.send_event(Msg::Title(t)); })
            .with_drag_drop_handler(move |e| { let _ = match e { DragDropEvent::Enter { .. } => p3.send_event(Msg::Hover(true)), DragDropEvent::Drop { paths, .. } => { let _ = p3.send_event(Msg::Hover(false)); p3.send_event(Msg::Open(paths.iter().map(|p| p.to_string_lossy().into_owned()).collect())) } DragDropEvent::Leave => p3.send_event(Msg::Hover(false)), _ => Ok(()) }; true });
        match b.build(&win) { Ok(w) => break w, Err(_) if t1.elapsed() < Duration::from_secs(5) => thread::sleep(Duration::from_millis(300)), Err(e) => fail(&e.to_string()) }
    };
    // 界面进程万一崩了：能重新载入就重新载入，整个没了就重开一个窗口。意见是一条一条存的，不会丢
    let failed = ProcessFailedEventHandler::create(Box::new(move |w, a| { let mut k = COREWEBVIEW2_PROCESS_FAILED_KIND::default(); if let Some(a) = a { unsafe { a.ProcessFailedKind(&mut k)? } }
        if k == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED { if let Some(w) = w { unsafe { w.Reload()? } } } else if k == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED && !BYE.swap(true, Ordering::Relaxed) { if t0.elapsed() < Duration::from_secs(10) { fail(srv::say("the interface closed right after opening", "界面刚打开就退出了")) } if let Ok(e) = env::current_exe() { let _ = std::process::Command::new(e).args(srv::NOW.lock().map(|n| n.clone()).unwrap_or_default()).spawn(); } std::process::exit(1) } Ok(()) }));
    let mut tok = 0; let _ = unsafe { web.webview().add_ProcessFailed(&failed, &mut tok) };

    let web = std::rc::Rc::new(web); let page = web.clone(); let js = move |v: Value| { let _ = page.evaluate_script(&format!("window.host&&host({v})")); }; let (mut end, mut before): (Option<Instant>, Option<Value>) = (None, None); let (mut ready, mut wait): (bool, Vec<String>) = (false, vec![]); // 界面还没载入好就有片子交过来，先记着
    let place = move || { let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() }; let _ = unsafe { GetWindowPlacement(hwnd, &mut p) }; let r = p.rcNormalPosition; json!({ "rect": [r.left, r.top, r.right, r.bottom], "max": p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || (p.showCmd == SW_SHOWMINIMIZED.0 as u32 && p.flags.contains(WPF_RESTORETOMAXIMIZED)) }) };
    el.run(move |e, _, cf| {
        let _keep = &ctx; *cf = end.map_or(ControlFlow::Wait, |t| if Instant::now() < t { ControlFlow::WaitUntil(t) } else { ControlFlow::Exit });
        match e {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } | Event::UserEvent(Msg::Quit) if end.is_none() => { // 先把窗口收起来，等界面把最后几个字存好再退，最多等三秒
                BYE.store(true, Ordering::Relaxed); let _ = fs::write(&file, before.take().unwrap_or_else(place).to_string());
                win.set_visible(false); let t = Instant::now() + Duration::from_secs(3); end = Some(t); *cf = ControlFlow::WaitUntil(t); js(json!({ "bye": 1 }))
            }
            Event::UserEvent(Msg::Show(f)) => { if win.is_minimized() { win.set_minimized(false) } win.set_focus(); if !f.is_empty() { let _ = px.send_event(Msg::Open(f)); } }
            Event::UserEvent(Msg::Open(f)) => if ready { js(json!({ "open": f })) } else { wait = f },
            Event::UserEvent(Msg::Hover(h)) => js(json!({ "hover": h })),
            Event::UserEvent(Msg::Title(t)) => win.set_title(&t),
            Event::UserEvent(Msg::Page(s)) => match s.as_str() {
                "ready" => { ready = true; if !wait.is_empty() { js(json!({ "open": std::mem::take(&mut wait) })) } }
                "bye" => *cf = ControlFlow::Exit,
                "stay" => { end = None; *cf = ControlFlow::Wait; BYE.store(false, Ordering::Relaxed); win.set_visible(true) } // 还有话没存上，先不关
                "full" => { let on = win.fullscreen().is_none(); before = on.then(place); win.set_fullscreen(on.then_some(Fullscreen::Borderless(None))); js(json!({ "full": on })) }
                m @ ("light" | "dark") => { let (t, c) = look(m == "light"); win.set_theme(Some(t)); win.set_background_color(Some(c)); let _ = web.set_background_color(c); }
                "pick" => { let (px, h) = (px.clone(), win.hwnd()); thread::spawn(move || { let l = once(|| pick(h).unwrap_or_default()); if !l.is_empty() { let _ = px.send_event(Msg::Open(l)); } }); }
                _ => {}
            },
            _ => {}
        }
    })
}

/// 白天、夜里：标题栏的样子，和界面出来之前的底色（要和 index.html 的 --bg 一样，不然会闪一下）
fn look(light: bool) -> (Theme, (u8, u8, u8, u8)) { if light { (Theme::Light, (241, 243, 247, 255)) } else { (Theme::Dark, (20, 20, 22, 255)) } }

/// 开不起来就说一声，不能双击了没反应
fn fail(why: &str) -> ! { unsafe { MessageBoxW(None, &HSTRING::from(format!("{}\n\n{why}", srv::say("Review could not open. Send this to your AI:", "审片打不开，把这句话发给 AI："))), w!("Review"), MB_ICONERROR | MB_SETFOREGROUND) }; std::process::exit(1) }

fn address(port: u16, files: &[String]) -> String { let q = files.iter().map(|f| format!("p={}", form_urlencoded::byte_serialize(f.as_bytes()).collect::<String>())).collect::<Vec<_>>().join("&"); format!("http://127.0.0.1:{port}/{}{q}", if q.is_empty() { "" } else { "?" }) }
fn browse(port: u16, files: &[String]) { if var("REVIEW_TEST").is_none() { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(address(port, files)), None, None, SW_SHOWNORMAL) }; } }

/// 网页那边要选文件：借一个看不见的置顶窗口当主人，不然「打开」会躲在浏览器后面。已经开着一个就不再开
pub fn choose() -> Vec<String> {
    once(|| thread::spawn(|| unsafe { let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { return vec![] }; let _ = SetForegroundWindow(h); let l = pick(h.0 as isize).unwrap_or_default(); let _ = DestroyWindow(h); l }).join().unwrap_or_default())
}
/// 选文件的窗口一次只开一个，连点两下也不会叠两层
fn once(f: impl FnOnce() -> Vec<String>) -> Vec<String> { static BUSY: AtomicBool = AtomicBool::new(false); if BUSY.swap(true, Ordering::Relaxed) { return vec![] } let l = f(); BUSY.store(false, Ordering::Relaxed); l }
/// 系统自带的「打开」窗口，可以一次选几段
fn pick(owner: isize) -> windows::core::Result<Vec<String>> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?; let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)?; d.SetTitle(&HSTRING::from(srv::say("Open film", "打开片子")))?; let kind = HSTRING::from(srv::say("Video", "视频")); d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: windows::core::PCWSTR(kind.as_ptr()), pszSpec: w!("*.mp4;*.mov;*.m4v;*.webm;*.mkv") }])?;
        d.Show(Some(HWND(owner as _)))?; let r = d.GetResults()?;
        (0..r.GetCount()?).map(|i| { let s = r.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?; let t = s.to_string().unwrap_or_default(); CoTaskMemFree(Some(s.0 as _)); Ok(t) }).collect()
    }
}
/// 打开文件所在的文件夹，选中它。自检时不弹
pub fn reveal(f: &std::path::Path) {
    if var("REVIEW_TEST").is_some() { return } let f = HSTRING::from(f);
    thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let id = ILCreateFromPathW(&f); if !id.is_null() { let _ = SHOpenFolderAndSelectItems(id, None, 0); ILFree(Some(id)) } CoUninitialize() });
}
fn ask(port: u16, path: &str, body: Option<String>) -> Option<String> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(500)).ok()?; s.set_read_timeout(Some(Duration::from_secs(2))).ok()?; let b = body.as_deref().unwrap_or("");
    write!(s, "{} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nSec-Fetch-Site: same-origin\r\nContent-Length: {}\r\n\r\n{b}", if body.is_some() { "POST" } else { "GET" }, b.len()).ok()?;
    let mut t = String::new(); s.read_to_string(&mut t).ok()?; let (h, b) = t.split_once("\r\n\r\n")?; h.starts_with("HTTP/1.1 200").then(|| b.into())
}
fn hand_over(port: u16, files: &[String]) -> bool {
    let Some(v) = ask(port, "/api/hello", None).and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return false };
    if v["app"] != "review" || v["window"] != true { return false } let _ = unsafe { AllowSetForegroundWindow(v["pid"].as_u64().unwrap_or(0) as u32) }; ask(port, "/api/show", Some(json!(files).to_string())).is_some()
}
pub fn leaving() -> bool { BYE.load(Ordering::Relaxed) }
