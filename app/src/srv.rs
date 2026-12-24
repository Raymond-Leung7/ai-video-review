//! 后台：找片子、给片子数据、存意见。只听本机，和窗口在同一个程序里，窗口一关就全没了。
use serde_json::{Map, Value, json};
use std::{
    cmp::Ordering, collections::HashMap, fs, io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream}, path::{Component, Path, PathBuf}, sync::{Mutex, MutexGuard, OnceLock, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}}, thread, time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows::{Win32::{System::SystemInformation::GetLocalTime, UI::Shell::StrCmpLogicalW}, core::HSTRING};

pub const PAGE: &str = include_str!("../index.html");
const CHUNK: u64 = 4 << 20; // 每次只读 4 MB 就放手，不占着片子文件，AI 随时能覆盖
pub struct Cfg { pub data: PathBuf, pub page: Option<PathBuf>, pub show: Option<Box<dyn Fn(Vec<String>) + Send + Sync>>, pub quit: Option<Box<dyn Fn() + Send + Sync>> }
pub static CFG: OnceLock<Cfg> = OnceLock::new();
pub static SEEN: AtomicU32 = AtomicU32::new(0); // 收到过几次请求；GONE：最后一次是网页说它关了。用浏览器看的时候靠这两个知道什么时候该退
pub static GONE: AtomicBool = AtomicBool::new(false);
fn cfg() -> &'static Cfg { CFG.get().expect("还没设好") }
pub fn data() -> &'static Path { &cfg().data }
pub fn me() -> String { std::env::current_exe().map(|p| text(&p).to_lowercase()).unwrap_or_default() }
// 用哪种话、白天还是夜里：右上角的按钮说了算，没点过就是英文、夜里
fn chose(f: &str, v: &str) -> bool { CFG.get().is_some_and(|c| fs::read(c.data.join(f)).is_ok_and(|s| s == v.as_bytes())) }
pub fn zh() -> bool { chose("lang.txt", "zh") }
pub fn light() -> bool { chose("look.txt", "light") }
pub fn say(en: &'static str, cn: &'static str) -> &'static str { if zh() { cn } else { en } }
pub static NOW: Mutex<Vec<String>> = Mutex::new(vec![]); // 这次开着的片子，界面整个崩了重开时用

// 出错：找不到是 404，其余 500，文字原样给界面
pub struct Fail(u16, String);
impl From<io::Error> for Fail { fn from(e: io::Error) -> Self { Fail(if e.kind() == io::ErrorKind::NotFound { 404 } else { 500 }, e.to_string()) } }
impl From<serde_json::Error> for Fail { fn from(e: serde_json::Error) -> Self { Fail(500, e.to_string()) } }
fn no<T>(s: &str) -> Res<T> { Err(Fail(500, s.into())) }
type Res<T> = Result<T, Fail>;

// ---- 小工具 ----
fn kind(p: &Path) -> Option<&'static str> { match p.extension()?.to_str()?.to_ascii_lowercase().as_str() { "mp4" | "m4v" | "mov" => Some("video/mp4"), "webm" | "mkv" => Some("video/webm"), _ => None } }
fn bare(p: &Path) -> String { p.file_stem().unwrap_or_default().to_string_lossy().into_owned() }
fn leaf(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into_owned() }
fn text(p: &Path) -> String { p.to_string_lossy().into_owned() }
fn hash(s: &str) -> String { sha1_smol::Sha1::from(s).digest().to_string()[..8].into() }
fn by_name(a: &str, b: &str) -> Ordering { unsafe { StrCmpLogicalW(&HSTRING::from(a), &HSTRING::from(b)) }.cmp(&0) } // 和资源管理器同一个顺序：第 2 段排在第 10 段前面
fn ms(t: SystemTime) -> u64 { ((t.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() + 500_000) / 1_000_000) as u64 }
fn now() -> u64 { ms(SystemTime::now()) }

// ---- 片名 ----
// 片子属于哪个工程：往上找第一个像名字的文件夹，「分段」「导出」这种谁都有的跳过
fn project(dir: &Path) -> String { dir.ancestors().map(leaf).find(|n| !matches!(n.to_lowercase().as_str(), "" | "export" | "exports" | "output" | "outputs" | "render" | "renders" | "final" | "分段" | "导出" | "成片" | "交付" | "发布" | "审片")).unwrap_or_else(|| text(dir)) }
// 工程名去掉前面的日期
fn title(dir: &Path) -> String {
    let p = project(dir); let n = p.bytes().take(8).take_while(u8::is_ascii_digit).count();
    let t = if n >= 6 { p[n..].trim_start_matches(['-', '_', ' ']) } else { &p };
    if t.is_empty() { p } else { t.into() }
}

// ---- 一部片：一个文件、几个文件，或一个文件夹 ----
struct Part { name: String, path: String, ver: String }
fn parts(ps: &[String]) -> Res<Vec<Part>> {
    let mut l: Vec<PathBuf> = ps.iter().map(PathBuf::from).collect();
    if l.len() == 1 && fs::metadata(&l[0])?.is_dir() { l = fs::read_dir(&l[0])?.flatten().map(|e| e.path()).filter(|p| kind(p).is_some() && !leaf(p).starts_with("._")).collect(); l.sort_by(|a, b| by_name(&leaf(a), &leaf(b))) }
    l.iter().map(|p| { let m = fs::metadata(p)?; if kind(p).is_none() || m.is_dir() { return no("不是视频") } Ok(Part { name: leaf(p), path: text(p), ver: format!("{}-{}", m.len(), ms(m.modified()?)) }) }).collect()
}
fn sig(l: &[Part]) -> String { l.iter().map(|f| format!("{}:{}", f.name, f.ver)).collect::<Vec<_>>().join("|") }
fn full(p: &str) -> String { let s = std::path::absolute(p).map(|x| text(&x)).unwrap_or_else(|_| p.into()); let t = s.trim_end_matches(['\\', '/']); if t.len() > 2 { t.into() } else { s } }
// 先写到旁边、落到硬盘上，再换上去，断电也不会留半个或者空的文件。临时名字各用各的；正好有人在读就等一下再换
fn write(f: &Path, s: &[u8]) -> Res<()> {
    static N: AtomicU32 = AtomicU32::new(0); fs::create_dir_all(f.parent().unwrap_or(f))?; let mut t = f.as_os_str().to_owned(); t.push(format!(".{}.tmp", N.fetch_add(1, Relaxed)));
    if let Err(e) = fs::File::create(&t).and_then(|mut h| { h.write_all(s)?; h.sync_all() }) { let _ = fs::remove_file(&t); return Err(e.into()) }
    for i in 0.. { match fs::rename(&t, f) { Ok(()) => break, Err(_) if i < 25 => thread::sleep(Duration::from_millis(20)), Err(e) => { let _ = fs::remove_file(&t); return Err(e.into()) } } } Ok(())
}
fn pretty(v: &Value) -> Vec<u8> { let mut b = vec![]; let mut s = serde_json::Serializer::with_formatter(&mut b, serde_json::ser::PrettyFormatter::with_indent(b" ")); let _ = serde::Serialize::serialize(v, &mut s); b }

// 意见只由这里改，一次改一条，改的时候别人等着：几个窗口同时开也不会互相盖掉
static LOCK: Mutex<()> = Mutex::new(());
fn lock() -> MutexGuard<'static, ()> { LOCK.lock().unwrap_or_else(|e| e.into_inner()) }
fn file(id: &str) -> PathBuf { data().join(id).join("notes.json") }
fn notes(id: &str) -> Res<Map<String, Value>> {
    let f = file(id); let s = match fs::read(&f) { Ok(s) => s, Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Map::new()), Err(e) => return Err(e.into()) };
    if let Ok(Value::Object(d)) = serde_json::from_slice(&s) { return Ok(d) }
    fs::rename(&f, f.with_file_name(format!("notes.broken-{}.json", now())))?; Ok(Map::new()) // 读不懂就另存，不盖掉
}
fn rev(d: &Map<String, Value>) -> i64 { d.get("rev").and_then(Value::as_i64).unwrap_or(0) }
fn keep(id: &str, d: &Map<String, Value>) -> Res<()> { write(&file(id), &pretty(&Value::Object(d.clone()))) }
fn change(id: &str, f: impl FnOnce(&mut Vec<Value>) -> Res<()>) -> Res<Value> {
    let _g = lock(); let mut d = notes(id)?; let was = rev(&d); let mut l = match d.remove("notes") { Some(Value::Array(l)) => l, _ => vec![] };
    f(&mut l)?; d.insert("notes".into(), l.into()); d.insert("rev".into(), (was + 1).into()); keep(id, &d)?; Ok(json!({ "rev": was + 1, "was": was }))
}
fn on(n: &Value, k: &str) -> bool { match &n[k] { Value::Null => false, Value::Bool(b) => *b, Value::Number(x) => x.as_f64() != Some(0.), Value::String(s) => !s.is_empty(), _ => true } }
// 片子换了新版：交给 AI 的意见变灰留着核对；核对过、或者又交过一批以后，再换新版才收起来。
// 哪些算交过：按过复制或导出的，只认按过的那些，后来说的一条不动；一条都没按过，就是 AI 自己来拿的，换掉的那段上的都算。
// 新文件做好以后才说的，AI 不可能见过，不算（编号开头是说这条的时刻，版本后半截是文件的时刻）
fn renew(d: &mut Map<String, Value>, files: &[(String, String)]) {
    let had: Vec<String> = d.get("names").and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.as_str().map(Into::into)).collect()).unwrap_or_default();
    let (mut l, mut past, all) = (vec![], vec![], match d.remove("notes") { Some(Value::Array(l)) => l, _ => vec![] });
    let find = |n: &Value| {
        let (f, ver) = (n["f"].as_str().unwrap_or("").to_string(), n["ver"].as_str().unwrap_or("").to_string());
        let mut i = files.iter().position(|x| x.0 == f && x.1 == ver).or_else(|| files.iter().position(|x| x.1 == ver)).or_else(|| files.iter().position(|x| x.0 == f)); // 先认内容再认名字：中间插一段、改了编号，意见跟着原来的画面走
        if i.is_none() && had.len() == files.len() { i = had.iter().position(|x| *x == f).filter(|&k| !had.contains(&files[k].0)) } // 同一段换了文件名
        i
    };
    let all: Vec<(Value, Option<usize>)> = all.into_iter().map(|n| { let i = find(&n); (n, i) }).collect(); let held = all.iter().any(|(n, _)| on(n, "sent") && !on(n, "old"));
    let took = |n: &Value, i: Option<usize>| !held && !on(n, "old") && i.is_some_and(|i| n["ver"] != *files[i].1 && n["at"].as_u64().or_else(|| n["id"].as_str().and_then(|s| u64::from_str_radix(s.get(..8)?, 36).ok())).unwrap_or(0) < files[i].1.rsplit('-').next().and_then(|s| s.parse().ok()).unwrap_or(u64::MAX)); let batch: Vec<usize> = all.iter().filter(|(n, i)| took(n, *i)).filter_map(|x| x.1).collect();
    let mut nos: Vec<(usize, f64, String)> = all.iter().filter(|(n, _)| !on(n, "old")).map(|(n, i)| (i.unwrap_or(usize::MAX), n["t"].as_f64().unwrap_or(0.), n["id"].as_str().unwrap_or("").into())).collect(); nos.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))); // 编号和界面上看到的一样
    for (mut n, i) in all {
        let mine = took(&n, i);
        if let Some(i) = i && let (name, ver) = &files[i] && (n["ver"] != **ver || n["f"] != **name) { if on(&n, "old") && (on(&n, "done") || batch.contains(&i)) { past.push(n); continue } if mine { n["no"] = nos.iter().position(|x| n["id"] == *x.2).map_or(0, |k| k + 1).into() } if mine || on(&n, "sent") { n["old"] = 1.into() } n["ver"] = ver.as_str().into(); n["f"] = name.as_str().into() }
        l.push(n);
    }
    d.insert("notes".into(), l.into()); d.insert("names".into(), files.iter().map(|f| f.0.as_str()).collect::<Value>());
    if !past.is_empty() { match d.entry("past").or_insert_with(|| json!([])) { Value::Array(p) => p.extend(past), v => *v = past.into() } }
}
fn space(c: char) -> bool { (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}' }
fn ident(name: &str, ps: &[String]) -> String {
    let end = format!("-{}", hash(&ps.join("|").to_lowercase())); // 同一部片子认编号不认名字：起名的规矩变了，以前的意见也还在原来那个文件夹里
    if let Some(d) = fs::read_dir(data()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|d| d.ends_with(&end)) { return d }
    let (mut s, mut gap) = (String::new(), false);
    for c in name.chars() { if space(c) || "\\/:*?\"<>|.".contains(c) { if !gap { s.push('_') } gap = true } else { s.push(c); gap = false } }
    s.chars().take(40).collect::<String>() + &end
}
// 网址里带的共享文件夹（\\别的电脑\…），得是他自己打开过的才认：不然别人发个普通链接，跳一下就能让这边去连外面的电脑
static NET: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn allow(l: &[String]) { if let Ok(mut k) = NET.lock() { for p in l { let p = full(p).to_lowercase(); if p.starts_with(r"\\") && !k.contains(&p) { k.push(p) } } } }
fn trusted(q: &Req) -> bool {
    let l: Vec<String> = q.all("p").map(|p| full(p).to_lowercase()).collect(); if !l.iter().any(|p| p.starts_with(r"\\")) || NET.lock().is_ok_and(|k| l.iter().all(|p| !p.starts_with(r"\\") || k.contains(p))) { return true }
    let end = format!("-{}", hash(&l.join("|"))); fs::read_dir(data()).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().ends_with(&end))
}
fn open(q: &Req) -> Res<Value> {
    let ps: Vec<String> = q.all("p").map(full).collect(); allow(&ps); let files = parts(&ps)?;
    if files.is_empty() { return no("空文件夹") }
    let one = files.len() == 1 && files[0].path == ps[0]; let first = Path::new(&files[0].path);
    let name = if one { bare(first) } else { title(first.parent().unwrap_or(first)) };
    if let Ok(mut n) = NOW.lock() { *n = ps.clone() }
    Ok(json!({ "id": ident(&name, &ps), "name": name, "ps": ps, "sig": sig(&files), "files": files.iter().map(|f| json!({ "name": f.name, "path": f.path, "ver": f.ver })).collect::<Value>() }))
}

// ---- 接口 ----
fn safe(s: &str) -> Res<&str> { if s.is_empty() || s.starts_with('.') || s.contains(['/', '\\', ':', '\0']) { no("名字不对") } else { Ok(s) } }
fn unbase64(s: &str) -> Vec<u8> {
    let (mut out, mut a, mut n) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for c in s.bytes() { let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue }; a = a << 6 | v as u32; n += 6; if n >= 8 { n -= 8; out.push((a >> n) as u8) } }
    out
}
fn app() -> u64 { match &cfg().page { Some(p) => fs::metadata(p).and_then(|m| m.modified()).map(ms).unwrap_or(0), None => u32::from_str_radix(&hash(PAGE), 16).unwrap_or(0) as u64 } }
fn api(at: &str, q: &Req) -> Res<Value> {
    let id = || safe(q.get("id")); let body = || serde_json::from_slice::<Value>(&q.body);
    match at {
        "ping" => Ok(json!(if crate::leaving() { "bye" } else { "review" })),
        "hello" => Ok(json!({ "app": "review", "pid": std::process::id(), "window": cfg().show.is_some() && !crate::leaving() })),
        "allow" if q.post => { allow(&serde_json::from_slice::<Vec<String>>(&q.body)?); Ok(json!({})) }
        "show" if q.post => match &cfg().show { Some(f) => { let l: Vec<String> = serde_json::from_slice(&q.body)?; allow(&l); f(l); Ok(json!({})) } None => no("没有窗口") }, // 又双击了一次图标：交给已经开着的窗口
        "quit" if q.post => match &cfg().quit { Some(f) if body()? == me() => { f(); Ok(json!({})) } _ => no("不是这一份") },
        "open" => open(q),
        "ver" => { let l: Vec<String> = q.all("p").map(Into::into).collect(); let r = { let _g = lock(); rev(&notes(id()?)?) }; Ok(json!({ "sig": sig(&parts(&l)?), "rev": r, "app": app() })) }
        "take" => { // 片子确实放得出来了，才拿意见
            let id = id()?; let files: Vec<(String, String)> = body()?.as_array().into_iter().flatten().map(|f| (f["name"].as_str().unwrap_or("").into(), f["ver"].as_str().unwrap_or("").into())).collect();
            let _g = lock(); let mut d = notes(id)?; let was = d.get("notes").cloned(); renew(&mut d, &files); if d.get("notes") != was.as_ref() { d.insert("rev".into(), (rev(&d) + 1).into()); } keep(id, &d)?; d.remove("past"); d.insert("fresh".into(), was.is_none().into()); Ok(d.into())
        }
        "note" => { let n = body()?; change(id()?, |l| { match l.iter_mut().find(|x| x["id"] == n["id"]) { Some(Value::Object(o)) => { if let Value::Object(n) = n { o.extend(n) } } _ => l.push(n) } Ok(()) }) }
        "drop" => { let n = q.get("n"); change(id()?, |l| { l.retain(|x| x["id"] != n); Ok(()) }) }
        "sent" => { let b = body()?; change(id()?, |l| { for n in l { if let Some(i) = b.as_array().and_then(|b| b.iter().position(|x| *x == n["id"])) { n["sent"] = 1.into(); n["no"] = (i + 1).into() } else if on(n, "old") { n["done"] = 1.into() } } Ok(()) }) }
        "state" => { let id = id()?; let _g = lock(); let mut d = notes(id)?; if let Value::Object(b) = body()? { d.extend(b) } keep(id, &d)?; Ok(json!({})) }
        "pic" => { let s = String::from_utf8_lossy(&q.body); write(&data().join(id()?).join(format!("{}.jpg", safe(q.get("n"))?)), &unbase64(s.split_once(',').map_or("", |x| x.1)))?; Ok(json!({})) }
        "copy" => { // 每次复制都另存一份编好号的截图，粘出去的编号永远对得上
            let base = data().join(id()?); let t = unsafe { GetLocalTime() }; let dir = base.join(format!("{:02}{:02}-{:02}{:02}{:02}", t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)); fs::create_dir_all(&dir)?; let mut k = 0;
            for (i, n) in body()?.as_array().into_iter().flatten().enumerate() { let f = base.join(format!("{}.jpg", safe(n.as_str().unwrap_or(""))?)); if f.exists() { fs::copy(f, dir.join(format!("{}.jpg", i + 1)))?; k += 1 } }
            Ok(json!({ "dir": if k > 0 { text(&dir) } else { String::new() } }))
        }
        "brief" if q.post => { // 复制走的那段话，和那一批截图放在一起。开头带 BOM，Windows 自带的工具读中文才不乱
            write(&data().join(id()?).join(safe(q.get("d"))?).join("notes.txt"), &[&b"\xef\xbb\xbf"[..], &q.body].concat())?; Ok(json!({}))
        }
        "live" if q.post => { // 还要改的意见一直有一份现成的，AI 直接来读，不用他按什么。固定的地方放正开着的这部，片子自己的文件夹里也留一份；没有要改的，两份都拿掉
            for f in [data().join(id()?).join(LATEST), data().join(LATEST)] { if !q.body.is_empty() { write(&f, &[&b"\xef\xbb\xbf"[..], &q.body].concat())? } else if let Err(e) = fs::remove_file(&f) && e.kind() != io::ErrorKind::NotFound { return Err(e.into()) } } Ok(json!({}))
        }
        "md" if q.post => { // 导出：一轮一个文件，名字带本机时间，同一部片说几轮都不会混。存好了在资源管理器里指给他看，直接拖给 AI
            let t = unsafe { GetLocalTime() }; let f = data().join(id()?).join("exports").join(format!("revision-notes-{:04}{:02}{:02}-{:02}{:02}{:02}.md", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)); write(&f, &[&b"\xef\xbb\xbf"[..], &q.body].concat())?; if cfg().show.is_some() { crate::reveal(&f) } Ok(json!({ "path": text(&f) }))
        }
        "pick" if q.post && cfg().show.is_some() => Ok(json!(crate::choose())), // 在浏览器里看的时候，网页拿不到文件位置，由这边叫出系统的选文件窗口
        "lang" if q.post => { write(&data().join("lang.txt"), if q.get("v") == "zh" { b"zh" } else { b"en" })?; Ok(json!({})) }
        "look" if q.post => { write(&data().join("look.txt"), if q.get("v") == "light" { b"light" } else { b"dark" })?; Ok(json!({})) }
        "gone" if q.post => Ok(json!({})),
        _ => Err(Fail(404, String::new())),
    }
}
struct Out { code: u16, kind: &'static str, range: String, body: Vec<u8> }
fn video(q: &Req) -> Res<Out> {
    let p = Path::new(q.get("p")); let Some(kind) = kind(p) else { return no("不是视频") }; let mut f = fs::File::open(p)?; let size = f.metadata()?.len();
    let (a, z): (u64, u64) = q.head.get("range").and_then(|r| r.strip_prefix("bytes=")?.split_once('-')).and_then(|(a, z)| Some((a.parse().ok()?, z.parse().unwrap_or(u64::MAX)))).unwrap_or((0, u64::MAX));
    let z: u64 = z.min(a.saturating_add(CHUNK - 1)).min(size.saturating_sub(1)); if a > z || size == 0 { return Ok(Out { code: 416, kind, range: format!("bytes */{size}"), body: vec![] }) }
    f.seek(SeekFrom::Start(a))?; let mut body = vec![0; (z - a + 1) as usize]; f.read_exact(&mut body)?; Ok(Out { code: 206, kind, range: format!("bytes {a}-{z}/{size}"), body })
}
fn route(q: &Req) -> Res<Out> {
    let ok = |kind, body| Ok(Out { code: 200, kind, range: String::new(), body });
    let host = q.head.get("host").map_or("", String::as_str); if !host.split_once(':').is_some_and(|(h, p)| (h == "127.0.0.1" || h == "localhost") && !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit())) { return Err(Fail(403, String::new())) }
    let site = q.head.get("sec-fetch-site").map(String::as_str); if matches!(site, Some("cross-site" | "same-site")) { return Err(Fail(403, String::new())) } // 别的网页连界面都不许打开：网址里能带片子路径，会骗这边去连外面的共享文件夹
    if q.path == "/" && !trusted(q) { return Err(Fail(403, String::new())) }
    if q.path == "/" { let p = match &cfg().page { Some(p) => fs::read_to_string(p)?, None => PAGE.into() }; return ok("text/html; charset=utf-8", p.replacen("<html lang=\"en\">", &format!("<html lang=\"{}\" class=\"{}\">", if zh() { "zh-CN" } else { "en" }, if light() { "light" } else { "" }), 1).into_bytes()) }
    if site != Some("same-origin") { return Err(Fail(403, String::new())) } // 其余的只认自己的界面，说不清从哪来的也不行
    if q.path == "/v" { return video(q) }
    if let Some((id, n)) = q.path.strip_prefix("/pic/").and_then(|s| s.split_once('/')) { return ok("image/jpeg", fs::read(data().join(safe(id)?).join(safe(n)?))?) }
    match q.path.strip_prefix("/api/") { Some(a) => ok("application/json; charset=utf-8", api(a, q)?.to_string().into_bytes()), None => Err(Fail(404, String::new())) }
}

// ---- 收发 ----
// 界面只许用自己这里的东西，不许连外面，也不许被别的网页嵌进去。script-src 放最后：自检的工具要在后面补一个词
const RULE: &str = "Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; img-src 'self' data:; media-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; script-src 'unsafe-inline'";
struct Req { post: bool, path: String, q: Vec<(String, String)>, head: HashMap<String, String>, body: Vec<u8> }
impl Req {
    fn all<'a>(&'a self, k: &'a str) -> impl Iterator<Item = &'a str> + 'a { self.q.iter().filter(move |x| x.0 == k).map(|x| x.1.as_str()) }
    fn get<'a>(&'a self, k: &'a str) -> &'a str { self.all(k).next().unwrap_or("") }
}
fn request(r: &mut BufReader<TcpStream>) -> io::Result<Option<Req>> {
    let bad = |s| io::Error::new(io::ErrorKind::InvalidData, s); let (mut head, mut first, mut n) = (HashMap::new(), String::new(), 0);
    loop {
        let mut l = vec![]; let k = r.by_ref().take(1 << 16).read_until(b'\n', &mut l)?; n += k; if k == 0 { return Ok(None) } if n > 1 << 18 || k == 1 << 16 { return Err(bad("请求头太长")) }
        let l = String::from_utf8_lossy(&l); let l = l.trim_end(); if l.is_empty() { if first.is_empty() { continue } break }
        if first.is_empty() { first = l.into() } else if let Some((k, v)) = l.split_once(':') { head.insert(k.trim().to_ascii_lowercase(), v.trim().to_string()); }
    }
    let mut w = first.split(' '); let (m, u) = (w.next().unwrap_or(""), w.next().unwrap_or("")); let (path, q) = u.split_once('?').unwrap_or((u, ""));
    let len: usize = head.get("content-length").and_then(|x| x.parse().ok()).unwrap_or(0); if len > 20_000_000 || head.contains_key("transfer-encoding") { return Err(bad("内容太大")) } let mut body = vec![0; len]; r.read_exact(&mut body)?;
    Ok(Some(Req { post: m == "POST", path: percent_encoding::percent_decode_str(path).decode_utf8_lossy().into_owned(), q: form_urlencoded::parse(q.as_bytes()).into_owned().collect(), head, body }))
}
fn serve(mut s: TcpStream) -> io::Result<()> {
    s.set_nodelay(true)?; s.set_read_timeout(Some(Duration::from_secs(300)))?; let mut r = BufReader::new(s.try_clone()?);
    while let Some(q) = request(&mut r)? {
        let o = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| route(&q))).unwrap_or_else(|_| no("程序出错")).unwrap_or_else(|e| Out { code: e.0, kind: "text/plain; charset=utf-8", range: String::new(), body: e.1.into_bytes() });
        if o.code != 403 { GONE.store(q.path == "/api/gone", Relaxed); SEEN.fetch_add(1, Relaxed); }
        let word = match o.code { 200 => "OK", 206 => "Partial Content", 403 => "Forbidden", 404 => "Not Found", 416 => "Range Not Satisfiable", _ => "Internal Server Error" };
        let mut h = format!("HTTP/1.1 {} {word}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n", o.code, o.kind, o.body.len()); if !o.range.is_empty() { h += &format!("Accept-Ranges: bytes\r\nContent-Range: {}\r\n", o.range) } if o.kind.starts_with("text/html") { h += RULE; if std::env::var_os("REVIEW_TEST").is_some() { h += " 'unsafe-eval'" } h += "\r\n" } h += "\r\n";
        if o.body.len() < 1 << 16 { let mut b = h.into_bytes(); b.extend(o.body); s.write_all(&b)? } else { s.write_all(h.as_bytes())?; s.write_all(&o.body)? }
        if q.head.get("connection").is_some_and(|c| c.eq_ignore_ascii_case("close")) { break }
    }
    Ok(())
}
// 上次留下的先拿掉，免得 AI 读到别的片子。意见都在各自的 notes.json 里，打开哪部就重新写哪部的
const LATEST: &str = "latest-notes.txt";
pub fn run(l: TcpListener) { let _ = fs::remove_file(data().join(LATEST)); for s in l.incoming().flatten() { let _ = thread::Builder::new().stack_size(1 << 20).spawn(move || { let _ = serve(s); }); } }
pub fn clean(p: &str) -> String { let p = full(p); if Path::new(&p).components().any(|c| matches!(c, Component::Prefix(_))) { p } else { String::new() } }
