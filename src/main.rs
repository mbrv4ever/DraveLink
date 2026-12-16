// DraveLink 1.0 - chatten en bestanden delen op je eigen netwerk (Dravenlock, Roger & Claudio, in Rust)
// Eén pc draait DraveLink = de server. Iedereen (ook jij) doet mee via de browser met een naam.
// Alles blijft op je eigen netwerk. Instellingen in dravelink_config.json naast het programma (portable).
#![windows_subsystem = "windows"]

mod upnp;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const APP: &str = "DraveLink";
const VERSIE: &str = "1.1";
const MAIL: &str = "service@dravenlock.nl";
const DONEER: &str = "https://paypal.me/roger076";
const WEB_POORT: u16 = 8080;
const PEER_TIMEOUT: f64 = 30.0;
const WEB_HTML: &str = include_str!("web.html");

const BG: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x11);
const PANEL: Color32 = Color32::from_rgb(0x15, 0x15, 0x1b);
const PANEL2: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0c);
const ZILVER: Color32 = Color32::from_rgb(0xd4, 0xd4, 0xd4);
const ACCENT: Color32 = Color32::from_rgb(0x6f, 0xa3, 0xd6);
const STIL: Color32 = Color32::from_rgb(0x8b, 0x90, 0x9a);
const RAND: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x36);
const ORANJE: Color32 = Color32::from_rgb(0xe0, 0xa2, 0x3a);
const GROEN: Color32 = Color32::from_rgb(0x4c, 0xc2, 0x6a);
const DONKER: Color32 = Color32::from_rgb(0x07, 0x12, 0x1d);

// ---------------------------------------------------------------- taal
static NL: OnceLock<bool> = OnceLock::new();
fn nl() -> bool { *NL.get().unwrap_or(&true) }
fn t(n: &'static str, e: &'static str) -> &'static str { if nl() { n } else { e } }

// ---------------------------------------------------------------- instellingen (zelfde bestand als DraveLink 0.x)
fn exe_map() -> PathBuf { std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default() }
fn cfg_pad() -> PathBuf { exe_map().join("dravelink_config.json") }
fn lees_cfg() -> Value {
    let mut v: Value = std::fs::read_to_string(cfg_pad()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
    if !v.is_object() { v = json!({}); }
    for (k, d) in [("lang", json!("")), ("web_port", json!(WEB_POORT)), ("access_code", json!("")), ("share_dir", json!("")), ("upnp", json!(true))] {
        if v.get(k).is_none() { v[k] = d; }
    }
    v
}
fn bewaar_cfg(v: &Value) -> bool {
    let pad = cfg_pad();
    let tmp = pad.with_extension("json.nieuw");
    std::fs::write(&tmp, serde_json::to_string_pretty(v).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, &pad)).is_ok()
}
fn s_cfg(v: &Value, k: &str) -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string() }
fn deelmap(cfg: &Value) -> PathBuf {
    let s = s_cfg(cfg, "share_dir");
    if s.trim().is_empty() { exe_map().join("_dravelink_share") } else { PathBuf::from(s) }
}

// ---------------------------------------------------------------- hulpjes
fn nu() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }
/// Willekeurige id (32 hex-tekens) uit tijd, teller en adres van een stack-variabele.
fn nieuwe_id() -> String {
    static TELLER: AtomicU64 = AtomicU64::new(0x9E37_79B9);
    let mut x = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
        ^ TELLER.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed) ^ (&x_adres as *const _ as u64);
    let mut uit = String::new();
    for _ in 0..2 {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        let y = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        uit.push_str(&format!("{:016x}", y));
    }
    uit
}
#[allow(non_upper_case_globals)]
static x_adres: u8 = 0;
fn maat(n: u64) -> String {
    let mut f = n as f64; let mut i = 0; let e = ["B", "KB", "MB", "GB"];
    while f >= 1024.0 && i < 3 { f /= 1024.0; i += 1; }
    if i == 0 { format!("{} B", n) } else { format!("{:.1} {}", f, e[i]) }
}
fn veilige_naam(s: &str) -> String {
    let n = Path::new(s).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let n: String = n.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
    if n.trim().is_empty() { "bestand".into() } else { n }
}
fn mime(naam: &str) -> &'static str {
    let e = naam.rsplit('.').next().unwrap_or("").to_lowercase();
    match e.as_str() {
        "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "bmp" => "image/bmp",
        "svg" => "image/svg+xml", "pdf" => "application/pdf", "txt" => "text/plain; charset=utf-8", "mp3" => "audio/mpeg",
        "mp4" => "video/mp4", "zip" => "application/zip", "html" | "htm" => "text/html; charset=utf-8", _ => "application/octet-stream",
    }
}
fn url_decode(s: &str) -> String {
    let b = s.as_bytes(); let mut uit = Vec::with_capacity(b.len()); let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => { uit.push(b' '); i += 1; }
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) { Ok(v) => { uit.push(v); i += 3; } Err(_) => { uit.push(b'%'); i += 1; } }
            }
            c => { uit.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&uit).to_string()
}
fn query(url: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    if let Some((_, q)) = url.split_once('?') {
        for deel in q.split('&') {
            let (k, v) = deel.split_once('=').unwrap_or((deel, ""));
            m.insert(url_decode(k), url_decode(v));
        }
    }
    m
}
fn base64_decode(s: &str) -> Vec<u8> {
    let tab = |c: u8| -> Option<u32> { match c { b'A'..=b'Z' => Some((c - b'A') as u32), b'a'..=b'z' => Some((c - b'a' + 26) as u32),
        b'0'..=b'9' => Some((c - b'0' + 52) as u32), b'+' | b'-' => Some(62), b'/' | b'_' => Some(63), _ => None } };
    let mut uit = Vec::new(); let mut buf = 0u32; let mut n = 0;
    for &c in s.as_bytes() { if let Some(v) = tab(c) { buf = (buf << 6) | v; n += 6; if n >= 8 { n -= 8; uit.push((buf >> n) as u8 & 0xff); } } }
    uit
}

/// De echte netwerkadressen van deze pc. Virtuele kaarten (Hyper-V, WSL, VMware, VirtualBox) eruit,
/// het adres waarlangs de pc het internet op gaat bovenaan.
fn lan_adressen() -> Vec<String> {
    let mut hoofd: Option<String> = None;
    if let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if s.connect("8.8.8.8:80").is_ok() { if let Ok(a) = s.local_addr() { hoofd = Some(a.ip().to_string()); } }
    }
    let virtueel = ["vethernet", "wsl", "hyper-v", "vmware", "virtualbox", "vbox", "loopback", "docker", "tap", "tailscale", "zerotier"];
    let mut lijst: Vec<String> = Vec::new();
    if let Ok(ifs) = if_addrs::get_if_addrs() {
        for i in ifs {
            if i.is_loopback() { continue; }
            if let std::net::IpAddr::V4(v4) = i.ip() {
                let naam = i.name.to_lowercase();
                if virtueel.iter().any(|v| naam.contains(v)) || v4.is_link_local() { continue; }
                lijst.push(v4.to_string());
            }
        }
    }
    if let Some(h) = hoofd { lijst.retain(|x| x != &h); lijst.insert(0, h); }
    lijst.dedup();
    if lijst.is_empty() { lijst.push("127.0.0.1".into()); }
    lijst
}

/// Het Tailscale-adres van deze pc (100.64.x.x - 100.127.x.x), als Tailscale aan staat.
fn tailscale_adres() -> Option<String> {
    let ifs = if_addrs::get_if_addrs().ok()?;
    for i in ifs {
        if let std::net::IpAddr::V4(v4) = i.ip() {
            let o = v4.octets();
            if o[0] == 100 && (64..=127).contains(&o[1]) { return Some(v4.to_string()); }
        }
    }
    None
}
/// Eerste drie getallen van een adres, bv. "192.168.50".
fn net_deel(ip: &str) -> String { ip.rsplitn(2, '.').nth(1).unwrap_or(ip).to_string() }

// ---------------------------------------------------------------- de hub (kern)
#[derive(Clone)]
struct Deelnemer { naam: String, laatst: f64 }
#[derive(Clone)]
struct Bestand { naam: String, pad: PathBuf }
#[derive(Clone)]
struct Bericht { seq: u64, scope: String, frm: String, naam: String, to: String, tekst: String, bestand: Option<(String, String, u64)>, ts: f64 }
impl Bericht {
    fn json(&self) -> Value {
        json!({"seq": self.seq, "type": if self.bestand.is_some() { "file" } else { "chat" }, "scope": self.scope, "frm": self.frm,
               "name": self.naam, "to": self.to, "text": self.tekst, "ts": self.ts,
               "file": self.bestand.as_ref().map(|(id, n, m)| json!({"id": id, "name": n, "size": m}))})
    }
}
#[derive(Default)]
struct HubData { deelnemers: HashMap<String, Deelnemer>, berichten: Vec<Bericht>, bestanden: HashMap<String, Bestand>, seq: u64 }
struct Hub { data: Mutex<HubData>, cv: Condvar, map: PathBuf, naar_scherm: Mutex<Sender<Bericht>> }
impl Hub {
    fn join(&self, naam: &str) -> String {
        let id = nieuwe_id();
        let mut d = self.data.lock().unwrap();
        d.deelnemers.insert(id.clone(), Deelnemer { naam: naam.to_string(), laatst: nu() });
        self.cv.notify_all();
        id
    }
    fn touch(&self, id: &str) { if let Some(p) = self.data.lock().unwrap().deelnemers.get_mut(id) { p.laatst = nu(); } }
    fn leave(&self, id: &str) { self.data.lock().unwrap().deelnemers.remove(id); self.cv.notify_all(); }
    fn is_lid(&self, id: &str) -> bool { self.data.lock().unwrap().deelnemers.contains_key(id) }
    fn post(&self, frm: &str, scope: &str, to: &str, tekst: String, bestand: Option<(String, String, u64)>) {
        let m = {
            let mut d = self.data.lock().unwrap();
            let naam = d.deelnemers.get(frm).map(|p| p.naam.clone()).unwrap_or("?".into());
            d.seq += 1;
            let m = Bericht { seq: d.seq, scope: if scope == "group" { "group".into() } else { "private".into() }, frm: frm.into(), naam,
                              to: to.into(), tekst, bestand, ts: nu() };
            d.berichten.push(m.clone());
            if d.berichten.len() > 1000 { let n = d.berichten.len() - 1000; d.berichten.drain(..n); }
            self.cv.notify_all();
            m
        };
        let _ = self.naar_scherm.lock().unwrap().send(m);
    }
    fn peers(d: &HubData) -> Vec<Value> { d.deelnemers.iter().map(|(u, p)| json!({"uuid": u, "name": p.naam})).collect() }
    /// Long-poll: wacht tot er nieuwe, voor deze deelnemer zichtbare berichten zijn (max 25 s). Privé blijft privé.
    fn events(&self, id: &str, sinds: u64) -> Value {
        let tot = Instant::now() + Duration::from_secs(25);
        let mut d = self.data.lock().unwrap();
        loop {
            let ev: Vec<Value> = d.berichten.iter().filter(|m| m.seq > sinds && (m.scope == "group" || m.frm == id || m.to == id)).map(|m| m.json()).collect();
            let nu_ = Instant::now();
            if !ev.is_empty() || nu_ >= tot { return json!({"events": ev, "seq": d.seq, "peers": Hub::peers(&d)}); }
            d = self.cv.wait_timeout(d, tot - nu_).unwrap().0;
        }
    }
    fn opruimen(&self) {
        let mut d = self.data.lock().unwrap();
        let n = nu(); let voor = d.deelnemers.len();
        d.deelnemers.retain(|_, p| n - p.laatst <= PEER_TIMEOUT);
        if d.deelnemers.len() != voor { self.cv.notify_all(); }
    }
}

// ---------------------------------------------------------------- webserver
fn antwoord_json(req: tiny_http::Request, v: Value, code: u16) {
    let h1 = tiny_http::Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap();
    let h2 = tiny_http::Header::from_bytes("Cache-Control", "no-store").unwrap();
    let _ = req.respond(tiny_http::Response::from_string(v.to_string()).with_status_code(code).with_header(h1).with_header(h2));
}
fn body_json(req: &mut tiny_http::Request) -> Value {
    let mut s = String::new();
    let _ = req.as_reader().take(1_000_000).read_to_string(&mut s);
    serde_json::from_str(&s).unwrap_or(json!({}))
}
fn code_ok(req: &tiny_http::Request, code: &str) -> bool {
    if code.is_empty() { return true; }
    for h in req.headers() {
        if h.field.equiv("Authorization") {
            let v = h.value.as_str();
            if let Some(b) = v.strip_prefix("Basic ") {
                let raw = String::from_utf8_lossy(&base64_decode(b.trim())).to_string();
                if raw.split_once(':').map(|(_, pw)| pw) == Some(code) { return true; }
            }
        }
    }
    false
}
fn behandel(hub: Arc<Hub>, mut req: tiny_http::Request, code: Arc<String>) {
    if !code_ok(&req, &code) {
        let h = tiny_http::Header::from_bytes("WWW-Authenticate", "Basic realm=\"DraveLink\"").unwrap();
        let _ = req.respond(tiny_http::Response::empty(401).with_header(h));
        return;
    }
    let url = req.url().to_string();
    let pad = url.split('?').next().unwrap_or("/").to_string();
    let q = query(&url);
    let get = |k: &str| q.get(k).cloned().unwrap_or_default();
    match (req.method(), pad.as_str()) {
        (tiny_http::Method::Get, "/") | (tiny_http::Method::Get, "/index.html") => {
            let h = tiny_http::Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap();
            let _ = req.respond(tiny_http::Response::from_string(WEB_HTML).with_header(h));
        }
        (tiny_http::Method::Get, "/api/events") => {
            let sid = get("sid");
            hub.touch(&sid);
            let v = hub.events(&sid, get("since").parse().unwrap_or(0));
            antwoord_json(req, v, 200);
        }
        (tiny_http::Method::Get, p) if p.starts_with("/api/file/") => {
            let fid = p.rsplit('/').next().unwrap_or("").to_string();
            let info = hub.data.lock().unwrap().bestanden.get(&fid).cloned();
            match info.and_then(|b| std::fs::File::open(&b.pad).ok().map(|f| (b, f))) {
                Some((b, f)) => {
                    let h1 = tiny_http::Header::from_bytes("Content-Type", mime(&b.naam)).unwrap();
                    let naam_ascii: String = b.naam.chars().map(|c| if c.is_ascii() && c != '"' { c } else { '_' }).collect();
                    let h2 = tiny_http::Header::from_bytes("Content-Disposition", format!("attachment; filename=\"{}\"", naam_ascii)).unwrap();
                    let _ = req.respond(tiny_http::Response::from_file(f).with_header(h1).with_header(h2).with_chunked_threshold(usize::MAX));
                }
                None => antwoord_json(req, json!({"error": "not found"}), 404),
            }
        }
        (tiny_http::Method::Post, "/api/join") => {
            let d = body_json(&mut req);
            let mut naam: String = d.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().chars().take(40).collect();
            if naam.is_empty() { naam = "Gast".into(); }
            let id = hub.join(&naam);
            antwoord_json(req, json!({"sid": id}), 200);
        }
        (tiny_http::Method::Post, "/api/send") => {
            let d = body_json(&mut req);
            let s = |k: &str| d.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let sid = s("sid");
            if hub.is_lid(&sid) {
                let tekst: String = s("text").chars().take(4000).collect();
                if !tekst.trim().is_empty() { hub.post(&sid, &s("scope"), &s("to"), tekst, None); }
            }
            antwoord_json(req, json!({"ok": true}), 200);
        }
        (tiny_http::Method::Post, "/api/upload") => {
            let sid = get("sid");
            if !hub.is_lid(&sid) { antwoord_json(req, json!({"error": "unknown"}), 403); return; }
            let naam = veilige_naam(&get("name"));
            let fid = nieuwe_id();
            let _ = std::fs::create_dir_all(&hub.map);
            let pad = hub.map.join(format!("{}_{}", fid, naam));
            let ok = std::fs::File::create(&pad).and_then(|mut f| std::io::copy(&mut req.as_reader(), &mut f));
            match ok {
                Ok(n) => {
                    hub.data.lock().unwrap().bestanden.insert(fid.clone(), Bestand { naam: naam.clone(), pad });
                    let scope = get("scope");
                    hub.post(&sid, &scope, &get("to"), String::new(), Some((fid.clone(), naam, n)));
                    antwoord_json(req, json!({"ok": true, "id": fid}), 200);
                }
                Err(e) => antwoord_json(req, json!({"error": e.to_string()}), 500),
            }
        }
        (tiny_http::Method::Post, "/api/leave") => { hub.leave(&get("sid")); antwoord_json(req, json!({"ok": true}), 200); }
        _ => antwoord_json(req, json!({"error": "not found"}), 404),
    }
}
/// Start de webserver op de eerste vrije poort vanaf `poort`. Geeft de poort terug.
fn start_server(hub: Arc<Hub>, poort: u16, code: String) -> Result<u16, String> {
    let mut laatste = String::new();
    for p in poort..poort.saturating_add(12) {
        match tiny_http::Server::http(("0.0.0.0", p)) {
            Ok(s) => {
                let s = Arc::new(s);
                let code = Arc::new(code);
                std::thread::spawn(move || {
                    for req in s.incoming_requests() {
                        let (h, c) = (hub.clone(), code.clone());
                        std::thread::spawn(move || behandel(h, req, c));
                    }
                });
                return Ok(p);
            }
            Err(e) => laatste = e.to_string(),
        }
    }
    Err(laatste)
}

// ---------------------------------------------------------------- het venster (serverconsole)
enum Regel { Info(String, Color32), Bol(String, Color32), Bericht(String, String, String), Bestand(String, String, String, u64, PathBuf) }

struct App {
    cfg: Value,
    hub: Arc<Hub>,
    rx: Receiver<Bericht>,
    poort: Option<u16>,
    fout: Option<String>,
    adressen: Vec<String>,
    code_aan: bool,
    log: Vec<Regel>,
    bekend: HashMap<String, String>,
    melding: Option<(String, Instant)>,
    instellingen: Option<(String, String, String, String, bool)>, // poort, map, taal, code, upnp
    gids: bool,
    hulp: bool,
    tailscale: Option<String>,
    upnp: Arc<Mutex<upnp::Status>>,
    deurtje: Arc<Mutex<Option<(upnp::Router, u16)>>>,
    over: bool,
    logo: Option<egui::TextureHandle>,
}

impl App {
    fn new(cfg: Value) -> Self {
        let (tx, rx) = channel();
        let map = deelmap(&cfg);
        let _ = std::fs::create_dir_all(&map);
        let hub = Arc::new(Hub { data: Mutex::new(HubData::default()), cv: Condvar::new(), map, naar_scherm: Mutex::new(tx) });
        let h2 = hub.clone();
        std::thread::spawn(move || loop { std::thread::sleep(Duration::from_secs(2)); h2.opruimen(); });
        let code = s_cfg(&cfg, "access_code");
        let poort = cfg.get("web_port").and_then(|x| x.as_u64()).unwrap_or(WEB_POORT as u64).clamp(1024, 65535) as u16;
        let (p, fout) = match start_server(hub.clone(), poort, code.clone()) { Ok(p) => (Some(p), None), Err(e) => (None, Some(e)) };
        let upnp_aan = cfg.get("upnp").and_then(|x| x.as_bool()).unwrap_or(true);
        let mut a = App { cfg, hub, rx, poort: p, fout, adressen: lan_adressen(), code_aan: !code.is_empty(), log: vec![], bekend: HashMap::new(),
                          melding: None, instellingen: None, gids: false, hulp: false, over: false, logo: None, tailscale: tailscale_adres(),
                          upnp: Arc::new(Mutex::new(if upnp_aan { upnp::Status::Bezig } else { upnp::Status::Uit })), deurtje: Arc::new(Mutex::new(None)) };
        if let Some(p) = p {
            a.log.push(Regel::Info(format!("{} {}", t("Webserver gestart op poort", "Web server started on port"), p), STIL));
            if upnp_aan {
                // doorgang via de router: op de achtergrond, elke 50 minuten verversen
                let (st, dt, ip) = (a.upnp.clone(), a.deurtje.clone(), a.adressen[0].clone());
                std::thread::spawn(move || loop {
                    let (s, d) = upnp::regel(&ip, p);
                    let klaar = !matches!(s, upnp::Status::Gelukt { .. });
                    *st.lock().unwrap() = s; *dt.lock().unwrap() = d;
                    if klaar { break; }
                    std::thread::sleep(Duration::from_secs(50 * 60));
                });
            }
        }
        a
    }
    /// Alle links met uitleg: (uitleg, link, hoofdlink?)
    fn links(&self) -> Vec<(&'static str, String, bool)> {
        let mut v = Vec::new();
        let Some(p) = self.poort else { return v };
        if let Some(ip) = self.adressen.first() { v.push((t("Zelfde netwerk:", "Same network:"), format!("http://{}:{}/", ip, p), true)); }
        if let upnp::Status::Gelukt { extern_ip, poort } = &*self.upnp.lock().unwrap() {
            v.push((t("Ander netwerk in huis:", "Other network at home:"), format!("http://{}:{}/", extern_ip, poort), false));
        }
        if let Some(ip) = &self.tailscale { v.push((t("Via Tailscale (ook buitenshuis):", "Via Tailscale (also away from home):"), format!("http://{}:{}/", ip, p), false)); }
        v
    }
    fn meld(&mut self, s: impl Into<String>) { self.melding = Some((s.into(), Instant::now())); }
    fn knop(ui: &mut egui::Ui, s: &str, hoofd: bool) -> egui::Response {
        ui.add(egui::Button::new(RichText::new(s).size(18.0).strong().color(if hoofd { DONKER } else { ZILVER }))
            .fill(if hoofd { ACCENT } else { Color32::from_rgb(0x1b, 0x1b, 0x22) }).stroke(Stroke::new(1.0_f32, if hoofd { ACCENT } else { RAND }))
            .corner_radius(9.0).min_size(Vec2::new(0.0, 40.0)))
    }
    fn bijwerken(&mut self) {
        // wie kwam binnen, wie ging weg
        let nu_: HashMap<String, String> = self.hub.data.lock().unwrap().deelnemers.iter().map(|(u, p)| (u.clone(), p.naam.clone())).collect();
        for (u, n) in &nu_ { if !self.bekend.contains_key(u) { self.log.push(Regel::Bol(format!("{} {}", n, t("kwam binnen", "joined")), GROEN)); } }
        let weg: Vec<String> = self.bekend.iter().filter(|(u, _)| !nu_.contains_key(*u)).map(|(_, n)| n.clone()).collect();
        for n in weg { self.log.push(Regel::Bol(format!("{} {}", n, t("ging weg", "left")), STIL)); }
        self.bekend = nu_;
        // nieuwe berichten (alleen groep; privé blijft privé)
        while let Ok(m) = self.rx.try_recv() {
            if m.scope != "group" { continue; }
            let tijd = chrono::DateTime::from_timestamp(m.ts as i64, 0).map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default();
            match &m.bestand {
                Some((id, naam, maat_)) => {
                    let pad = self.hub.data.lock().unwrap().bestanden.get(id).map(|b| b.pad.clone()).unwrap_or_default();
                    self.log.push(Regel::Bestand(tijd, m.naam.clone(), naam.clone(), *maat_, pad));
                }
                None => self.log.push(Regel::Bericht(tijd, m.naam.clone(), m.tekst.clone())),
            }
        }
        if self.log.len() > 400 { let n = self.log.len() - 400; self.log.drain(..n); }
    }
}

/// Tekst op het Windows-klembord zetten (rechtstreeks, werkt altijd).
#[cfg(windows)]
fn naar_klembord(tekst: &str) -> bool {
    #[link(name = "user32")] extern "system" {
        fn OpenClipboard(h: isize) -> i32; fn EmptyClipboard() -> i32; fn SetClipboardData(f: u32, h: isize) -> isize; fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")] extern "system" {
        fn GlobalAlloc(f: u32, n: usize) -> isize; fn GlobalLock(h: isize) -> *mut u16; fn GlobalUnlock(h: isize) -> i32;
    }
    let w: Vec<u16> = tekst.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        for _ in 0..5 { if OpenClipboard(0) != 0 { break; } std::thread::sleep(Duration::from_millis(30)); }
        EmptyClipboard();
        let h = GlobalAlloc(0x0002, w.len() * 2);
        if h == 0 { CloseClipboard(); return false; }
        let p = GlobalLock(h);
        if p.is_null() { CloseClipboard(); return false; }
        std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
        GlobalUnlock(h);
        let ok = SetClipboardData(13, h) != 0;
        CloseClipboard();
        ok
    }
}
#[cfg(not(windows))]
fn naar_klembord(_: &str) -> bool { false }
fn bol(ui: &mut egui::Ui, k: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 6.0, k);
}
fn open_pad(p: &Path) { let _ = std::process::Command::new("explorer").arg(p).spawn(); }

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // deurtje in de router weer dicht
        if let Some((r, p)) = self.deurtje.lock().unwrap().take() { upnp::dicht(&r, p); }
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { egui::Rgba::from(BG).to_array() }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.bijwerken();
        ctx.request_repaint_after(Duration::from_millis(700));

        // ---- kop ----
        egui::TopBottomPanel::top("kop").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(16, 10))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.logo.is_none() {
                    if let Ok(i) = image::load_from_memory(include_bytes!("../icon.png")) {
                        let i = i.resize(96, 96, image::imageops::FilterType::Lanczos3).to_rgba8(); let (w, h) = i.dimensions();
                        self.logo = Some(ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &i), Default::default()));
                    }
                }
                if let Some(l) = &self.logo { ui.add(egui::Image::new(l).fit_to_exact_size(Vec2::splat(40.0)).corner_radius(8.0)); }
                ui.label(RichText::new(APP).size(24.0).strong().color(ZILVER));
                ui.label(RichText::new(format!("v{}", VERSIE)).size(16.0).color(STIL));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Self::knop(ui, t("Over", "About"), false).clicked() { self.over = true; }
                    if Self::knop(ui, t("Snelgids", "Quick guide"), false).clicked() { self.gids = true; }
                    if Self::knop(ui, t("Instellingen…", "Settings…"), false).clicked() {
                        let p = self.cfg.get("web_port").and_then(|x| x.as_u64()).unwrap_or(WEB_POORT as u64).to_string();
                        self.instellingen = Some((p, deelmap(&self.cfg).to_string_lossy().to_string(), s_cfg(&self.cfg, "lang"), s_cfg(&self.cfg, "access_code"),
                                                  self.cfg.get("upnp").and_then(|x| x.as_bool()).unwrap_or(true)));
                    }
                });
            });
        });
        // ---- adresbalk ----
        egui::TopBottomPanel::top("adres").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(16, 12)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x20, 0x20, 0x2a)))).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if let Some(f) = &self.fout {
                    ui.label(RichText::new(format!("{} {}", t("De webserver kon niet starten:", "The web server could not start:"), f)).size(18.0).color(ORANJE));
                    return;
                }
                ui.label(RichText::new(t("Anderen doen mee via de browser:", "Others join via the browser:")).size(18.0).color(STIL));
            });
            let mut gekopieerd: Option<String> = None;
            if self.fout.is_none() {
                for (uitleg, u, hoofd) in self.links() {
                    ui.horizontal(|ui| {
                        ui.add_sized([290.0, 28.0], egui::Label::new(RichText::new(uitleg).size(17.0).color(STIL)));
                        ui.label(RichText::new(&u).size(if hoofd { 22.0 } else { 19.0 }).strong().color(if hoofd { ZILVER } else { ACCENT }));
                        if ui.add(egui::Button::new(RichText::new(t("Kopieer", "Copy")).size(15.0).color(ZILVER)).fill(Color32::from_rgb(0x1b, 0x1b, 0x22))
                            .stroke(Stroke::new(1.0_f32, RAND)).corner_radius(7.0)).clicked() { gekopieerd = Some(u.clone()); }
                    });
                }
                if matches!(*self.upnp.lock().unwrap(), upnp::Status::Bezig) {
                    ui.label(RichText::new(t("Bezig met zoeken naar een router voor een doorgang…", "Looking for a router to make a passage…")).size(15.0).color(STIL));
                }
            }
            if let Some(u) = gekopieerd {
                if !naar_klembord(&u) { ctx.copy_text(u.clone()); }
                self.meld(format!("{} {}", t("Gekopieerd!", "Copied!"), u));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if self.code_aan { ui.label(RichText::new(t("🔒 Beveiligd met toegangscode", "🔒 Protected with access code")).size(17.0).color(ACCENT)); }
                else { ui.label(RichText::new(t("⚠ Geen code: open voor iedereen die het adres kent", "⚠ No code: open to anyone who knows the address")).size(17.0).color(ORANJE)); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(p) = self.poort {
                        if Self::knop(ui, t("Open in browser", "Open in browser"), true).clicked() { ctx.open_url(egui::OpenUrl::new_tab(format!("http://127.0.0.1:{}/", p))); }
                        if Self::knop(ui, t("Werkt het niet op je telefoon?", "Not working on your phone?"), false).clicked() { self.hulp = true; }
                    }
                });
            });
        });
        // ---- onderbalk ----
        egui::TopBottomPanel::bottom("onder").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(16, 8))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let m = self.melding.as_ref().filter(|(_, s)| s.elapsed().as_secs() < 6).map(|(m, _)| m.clone());
                ui.label(RichText::new(m.unwrap_or(format!("{} v{}  ·  Dravenlock", APP, VERSIE))).size(16.0).color(STIL));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new(t("♥ Doneren", "♥ Donate")).size(16.0).strong().color(Color32::WHITE))
                        .fill(Color32::from_rgb(0x5b, 0x2a, 0x86)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xa7, 0x7b, 0xff))).corner_radius(8.0)).clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab(DONEER));
                    }
                });
            });
        });
        // ---- online (links) ----
        egui::SidePanel::left("online").exact_width(270.0).resizable(false).frame(egui::Frame::new().fill(BG).inner_margin(14.0)).show(ctx, |ui| {
            let mut namen: Vec<String> = self.bekend.values().cloned().collect();
            namen.sort_by_key(|n| n.to_lowercase());
            ui.label(RichText::new(format!("{} ({})", t("Online", "Online"), namen.len())).size(19.0).strong().color(ZILVER));
            ui.add_space(6.0);
            egui::Frame::new().fill(PANEL2).corner_radius(10.0).stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x20, 0x20, 0x2a))).inner_margin(10.0).show(ui, |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), ui.available_height().max(120.0)));
                egui::ScrollArea::vertical().id_salt("namen").show(ui, |ui| {
                    if namen.is_empty() { ui.label(RichText::new(t("Nog niemand. Wacht op apparaten…", "No one yet. Waiting for devices…")).size(16.0).color(STIL)); }
                    for n in namen { ui.horizontal(|ui| { bol(ui, GROEN); ui.label(RichText::new(n).size(18.0).color(ZILVER)); }); }
                });
            });
        });
        // ---- activiteit ----
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(14.0)).show(ctx, |ui| {
            ui.label(RichText::new(t("Activiteit", "Activity")).size(19.0).strong().color(ZILVER));
            ui.label(RichText::new(t("Groepsberichten en gedeelde bestanden. Privégesprekken staan hier niet in.", "Group messages and shared files. Private chats are not shown here.")).size(14.0).color(STIL));
            ui.add_space(6.0);
            egui::Frame::new().fill(PANEL2).corner_radius(10.0).stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x20, 0x20, 0x2a))).inner_margin(12.0).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    for r in &self.log {
                        match r {
                            Regel::Info(s, k) => { ui.label(RichText::new(s).size(17.0).color(*k)); }
                            Regel::Bol(s, k) => { ui.horizontal(|ui| { bol(ui, *k); ui.label(RichText::new(s).size(17.0).color(if *k == GROEN { ACCENT } else { STIL })); }); }
                            Regel::Bericht(tijd, naam, tekst) => {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(tijd).size(15.0).color(STIL));
                                    ui.label(RichText::new(format!("{}:", naam)).size(17.0).strong().color(ZILVER));
                                    ui.label(RichText::new(tekst).size(17.0).color(ZILVER));
                                });
                            }
                            Regel::Bestand(tijd, naam, bnaam, m, pad) => {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(tijd).size(15.0).color(STIL));
                                    ui.label(RichText::new(naam).size(17.0).strong().color(ZILVER));
                                    ui.label(RichText::new(format!("{} 📎 {}", t("deelde", "shared"), bnaam)).size(17.0).color(ZILVER));
                                    ui.label(RichText::new(format!("({})", maat(*m))).size(15.0).color(STIL));
                                    if ui.link(RichText::new(t("Openen", "Open")).size(16.0).color(ACCENT)).clicked() { open_pad(pad); }
                                    if ui.link(RichText::new(t("Map openen", "Open folder")).size(16.0).color(ACCENT)).clicked() {
                                        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", pad.display())).spawn();
                                    }
                                });
                            }
                        }
                    }
                });
            });
        });

        // ---- vensters ----
        let venster = |titel: &str| egui::Window::new(RichText::new(titel).size(22.0).strong().color(ACCENT)).collapsible(false).resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).frame(egui::Frame::window(&ctx.style()).fill(PANEL).inner_margin(18.0).stroke(Stroke::new(2.0_f32, ACCENT)));
        if let Some((mut poort, mut map, mut taal, mut code, mut upnp_aan)) = self.instellingen.take() {
            let mut open = true; let mut klaar: Option<bool> = None;
            venster(t("Instellingen", "Settings")).open(&mut open).show(ctx, |ui| {
                ui.set_min_width(560.0);
                let lab = |ui: &mut egui::Ui, s: &str| { ui.label(RichText::new(s).size(17.0).color(ZILVER)); };
                lab(ui, t("Webpoort:", "Web port:"));
                ui.add(egui::TextEdit::singleline(&mut poort).font(egui::FontId::proportional(18.0)).desired_width(140.0));
                lab(ui, t("Map voor gedeelde bestanden:", "Folder for shared files:"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut map).font(egui::FontId::proportional(16.0)).desired_width(380.0));
                    if Self::knop(ui, t("Map kiezen…", "Choose folder…"), false).clicked() {
                        if let Some(d) = rfd::FileDialog::new().set_directory(&map).pick_folder() { map = d.to_string_lossy().to_string(); }
                    }
                });
                lab(ui, t("Taal:", "Language:"));
                ui.horizontal(|ui| {
                    for (w, n) in [("", t("Automatisch", "Automatic")), ("nl", "Nederlands"), ("en", "English")] {
                        if ui.selectable_label(taal == w, RichText::new(n).size(17.0)).clicked() { taal = w.into(); }
                    }
                });
                lab(ui, t("Toegangscode (voor toegang van buitenaf):", "Access code (for outside access):"));
                ui.add(egui::TextEdit::singleline(&mut code).font(egui::FontId::proportional(18.0)).desired_width(300.0)
                    .hint_text(t("leeg = open (alleen veilig op je eigen netwerk)", "empty = open (only safe on your own network)")));
                ui.add_space(6.0);
                ui.checkbox(&mut upnp_aan, RichText::new(t("Doorgang via de router maken (alleen binnen je eigen huis)", "Make a passage through the router (only inside your own home)")).size(17.0).color(ZILVER));
                ui.add_space(6.0);
                ui.label(RichText::new(t("Na opslaan DraveLink opnieuw starten, dan gaan de nieuwe instellingen in.", "Restart DraveLink after saving to use the new settings.")).size(15.0).color(STIL));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if Self::knop(ui, t("Opslaan", "Save"), true).clicked() { klaar = Some(true); }
                    if Self::knop(ui, t("Annuleren", "Cancel"), false).clicked() { klaar = Some(false); }
                });
            });
            match klaar {
                Some(true) => {
                    let p: u64 = poort.trim().parse().unwrap_or(WEB_POORT as u64).clamp(1024, 65535);
                    self.cfg["web_port"] = json!(p); self.cfg["share_dir"] = json!(map.trim()); self.cfg["lang"] = json!(taal); self.cfg["access_code"] = json!(code.trim()); self.cfg["upnp"] = json!(upnp_aan);
                    if bewaar_cfg(&self.cfg) { self.meld(t("Opgeslagen. Start DraveLink opnieuw om het te gebruiken.", "Saved. Restart DraveLink to use it.")); }
                    else { self.meld(t("Opslaan lukte niet.", "Saving failed.")); }
                }
                Some(false) => {}
                None => if open { self.instellingen = Some((poort, map, taal, code, upnp_aan)); },
            }
        }
        if self.gids {
            let mut open = true;
            venster(t("Snelgids", "Quick guide")).open(&mut open).show(ctx, |ui| {
                ui.set_max_width(640.0);
                let kop = |ui: &mut egui::Ui, s: &str| { ui.add_space(6.0); ui.label(RichText::new(s).size(19.0).strong().color(ACCENT)); };
                let p = |ui: &mut egui::Ui, s: &str| { ui.label(RichText::new(s).size(17.0).color(ZILVER)); };
                if nl() {
                    p(ui, "Met DraveLink chat je en deel je bestanden met mensen in huis, via je eigen wifi. Geen internet, geen cloud.");
                    kop(ui, "Hoe het werkt");
                    p(ui, "1. Start DraveLink op één pc. Bovenaan staat het webadres.");
                    p(ui, "2. Zelf meechatten? Klik op 'Open in browser'.");
                    p(ui, "3. Op een telefoon, tablet of andere pc op hetzelfde wifi: open hetzelfde adres in de browser en kies een naam.");
                    kop(ui, "Chatten en bestanden");
                    p(ui, "Klik op Groep voor iedereen, of op een naam voor een privégesprek. Met 📎 stuur je een bestand.");
                    kop(ui, "Goed om te weten");
                    p(ui, "• Alles blijft op je eigen netwerk. • De server-pc moet aan blijven. • Werkt het niet op je telefoon? Klik op 'Werkt het niet op je telefoon?'.");
                } else {
                    p(ui, "DraveLink lets people at home chat and share files over your own Wi-Fi. No internet, no cloud.");
                    kop(ui, "How it works");
                    p(ui, "1. Start DraveLink on one PC. The web address is shown at the top.");
                    p(ui, "2. Want to chat yourself? Click 'Open in browser'.");
                    p(ui, "3. On a phone, tablet or other PC on the same Wi-Fi: open the same address in the browser and pick a name.");
                    kop(ui, "Chat and files");
                    p(ui, "Click Group for everyone, or a name for a private chat. Use 📎 to send a file.");
                    kop(ui, "Good to know");
                    p(ui, "• Everything stays on your own network. • The server PC must stay on. • Not working on your phone? Click 'Not working on your phone?'.");
                }
            });
            if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.gids = false; }
        }
        if self.hulp {
            let mut open = true;
            let pc = self.adressen.first().cloned().unwrap_or_default();
            let st = self.upnp.lock().unwrap().clone();
            let ts = self.tailscale.clone();
            venster(t("Werkt het niet op je telefoon?", "Not working on your phone?")).open(&mut open).show(ctx, |ui| {
                ui.set_max_width(680.0);
                let kop = |ui: &mut egui::Ui, s: &str| { ui.add_space(8.0); ui.label(RichText::new(s).size(19.0).strong().color(ACCENT)); };
                let p = |ui: &mut egui::Ui, s: String| { ui.label(RichText::new(s).size(17.0).color(ZILVER)); };
                kop(ui, t("Stap 1: kijk naar de adressen", "Step 1: look at the addresses"));
                p(ui, format!("{} {}", t("Deze pc heeft adres", "This PC has address"), pc));
                p(ui, t("Kijk op je telefoon bij Instellingen → Wifi → je netwerk welk IP-adres die heeft.",
                        "On your phone, look under Settings → Wi-Fi → your network for its IP address.").into());
                kop(ui, t("Begint het met dezelfde drie getallen?", "Does it start with the same three numbers?"));
                p(ui, format!("{} {}.…  {}", t("Ja, ook", "Yes, also"), net_deel(&pc),
                    t("→ dan zit je goed. Sta DraveLink toe in de firewall en zet je netwerk op Privé.", "→ then you're fine. Allow DraveLink in the firewall and set your network to Private.")));
                p(ui, t("Nee, iets anders → je telefoon zit in een ander netwerkje. Dat gebeurt als er een router achter je modem zit, of met een versterker of gastennetwerk.",
                        "No, something else → your phone is in a different network. This happens with a router behind your modem, a range extender or a guest network.").into());
                kop(ui, t("Wat je dan kunt doen", "What you can do then"));
                let (kleur, tekst): (Color32, String) = match &st {
                    upnp::Status::Gelukt { extern_ip, poort } => (GROEN, format!("{} http://{}:{}/", t("1. Gelukt! DraveLink heeft een doorgang gemaakt. Gebruik op je telefoon:", "1. Done! DraveLink made a passage. On your phone use:"), extern_ip, poort)),
                    upnp::Status::Bezig => (STIL, t("1. DraveLink zoekt nog naar een router voor een doorgang…", "1. DraveLink is still looking for a router to make a passage…").into()),
                    upnp::Status::GeenRouter => (ORANJE, t("1. Je router doet geen automatische doorgang (UPnP). Zet je telefoon op het wifi van dezelfde router als de pc.", "1. Your router doesn't allow an automatic passage (UPnP). Put your phone on the Wi-Fi of the same router as the PC.").into()),
                    upnp::Status::NietNodig => (STIL, t("1. Je router hangt direct aan het internet. Uit veiligheid zet DraveLink daar niets open. Zet je telefoon op hetzelfde wifi als de pc.", "1. Your router is connected straight to the internet. For safety DraveLink opens nothing there. Put your phone on the same Wi-Fi as the PC.").into()),
                    upnp::Status::Mislukt(e) => (ORANJE, format!("{} ({})", t("1. De router wilde geen doorgang maken. Zet je telefoon op het wifi van dezelfde router als de pc.", "1. The router refused the passage. Put your phone on the Wi-Fi of the same router as the PC."), e)),
                    upnp::Status::Uit => (STIL, t("1. De doorgang via de router staat uit. Je kunt hem aanzetten bij Instellingen.", "1. The passage through the router is off. You can switch it on in Settings.").into()),
                };
                ui.label(RichText::new(tekst).size(17.0).color(kleur));
                match &ts {
                    Some(ip) => p(ui, format!("{} http://{}:{}/", t("2. Tailscale staat aan op deze pc. Zet Tailscale ook aan op je telefoon en gebruik:", "2. Tailscale is on for this PC. Switch Tailscale on on your phone too and use:"), ip, self.poort.unwrap_or(WEB_POORT))),
                    None => p(ui, t("2. Met de gratis app Tailscale op de pc én je telefoon werkt het altijd, ook buitenshuis.", "2. With the free Tailscale app on the PC and your phone it always works, even away from home.").into()),
                }
                p(ui, t("3. Gastennetwerk? Die laat bijna nooit toe dat je bij andere apparaten komt. Kies het gewone wifi.", "3. Guest network? Those almost never let you reach other devices. Choose the normal Wi-Fi.").into());
            });
            if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.hulp = false; }
        }
        if self.over {
            let mut open = true;
            venster(t("Over DraveLink", "About DraveLink")).open(&mut open).show(ctx, |ui| {
                ui.set_min_width(480.0);
                ui.label(RichText::new(format!("{} {}", APP, VERSIE)).size(26.0).strong().color(ZILVER));
                ui.label(RichText::new(t("Chatten en bestanden delen op je eigen netwerk.", "Chat and share files on your own network.")).size(17.0).color(STIL));
                ui.add_space(8.0);
                ui.label(RichText::new(t("Gemaakt door Roger & Claudio - Dravenlock", "Made by Roger & Claudio - Dravenlock")).size(18.0).strong().color(ACCENT));
                ui.label(RichText::new(t("Dit programma is gratis. Vind je het fijn? Een kleine gift helpt ons verder te maken.",
                    "This program is free. Do you like it? A small donation helps us make more.")).size(16.0).color(ZILVER));
                if Self::knop(ui, t("Doneren via PayPal", "Donate via PayPal"), true).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(DONEER)); }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t("Vragen of ideeën:", "Questions or ideas:")).size(16.0).color(STIL));
                    ui.hyperlink_to(RichText::new(MAIL).size(16.0).color(ACCENT), format!("mailto:{}", MAIL));
                });
            });
            if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.over = false; }
        }
    }
}

// ---------------------------------------------------------------- zelftest (zonder venster): echte http-test tegen 127.0.0.1
fn zelftest() {
    use std::io::Write;
    let mut uit: Vec<String> = Vec::new();
    let mut ok = |n: String, g: bool| uit.push(format!("{} {}", if g { "OK  " } else { "FOUT" }, n));
    let (tx, _rx) = channel();
    let map = exe_map().join("cache").join("zelftest_share");
    let _ = std::fs::create_dir_all(&map);
    let hub = Arc::new(Hub { data: Mutex::new(HubData::default()), cv: Condvar::new(), map, naar_scherm: Mutex::new(tx) });
    let poort = start_server(hub.clone(), 18765, "geheim".into()).unwrap_or(0);
    ok(format!("server op poort {}", poort), poort > 0);
    let vraag = |methode: &str, pad: &str, body: &[u8], auth: bool| -> (u16, Vec<u8>) {
        let mut s = match std::net::TcpStream::connect(("127.0.0.1", poort)) { Ok(s) => s, Err(_) => return (0, vec![]) };
        let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
        let a = if auth { "Authorization: Basic eDpnZWhlaW0=\r\n" } else { "" }; // x:geheim
        let _ = write!(s, "{} {} HTTP/1.1\r\nHost: x\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n", methode, pad, a, body.len());
        let _ = s.write_all(body);
        let mut r = Vec::new(); let _ = s.read_to_end(&mut r);
        let tekst = String::from_utf8_lossy(&r).to_string();
        let code = tekst.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
        let lijf = r.windows(4).position(|w| w == b"\r\n\r\n").map(|i| r[i + 4..].to_vec()).unwrap_or_default();
        (code, lijf)
    };
    let js = |b: &[u8]| serde_json::from_slice::<Value>(b).unwrap_or(json!({}));
    ok("zonder code -> 401".into(), vraag("GET", "/", b"", false).0 == 401);
    let (c, b) = vraag("GET", "/", b"", true);
    ok(format!("pagina -> {} ({} bytes)", c, b.len()), c == 200 && b.len() > 5000);
    let a = js(&vraag("POST", "/api/join", br#"{"name":"Anna"}"#, true).1)["sid"].as_str().unwrap_or("").to_string();
    let bb = js(&vraag("POST", "/api/join", "{\"name\":\"Bas é\"}".as_bytes(), true).1)["sid"].as_str().unwrap_or("").to_string();
    ok("twee mensen meedoen".into(), a.len() == 32 && bb.len() == 32 && a != bb);
    vraag("POST", "/api/send", json!({"sid": a, "scope": "group", "to": "group", "text": "Hallo allemaal"}).to_string().as_bytes(), true);
    vraag("POST", "/api/send", json!({"sid": a, "scope": "private", "to": bb, "text": "geheimpje"}).to_string().as_bytes(), true);
    let data: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let up = js(&vraag("POST", &format!("/api/upload?sid={}&scope=group&to=group&name=foto%20test.png", bb), &data, true).1);
    let fid = up["id"].as_str().unwrap_or("").to_string();
    ok("bestand uploaden (300 KB)".into(), fid.len() == 32);
    let (c, terug) = vraag("GET", &format!("/api/file/{}", fid), b"", true);
    ok(format!("bestand downloaden -> {} ({} bytes, gelijk: {})", c, terug.len(), terug == data), c == 200 && terug == data);
    let ev_b = js(&vraag("GET", &format!("/api/events?sid={}&since=0", bb), b"", true).1);
    let teksten: Vec<String> = ev_b["events"].as_array().map(|a| a.iter().map(|m| m["text"].as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
    ok(format!("Bas ziet groep + privé: {:?}", teksten), teksten.contains(&"Hallo allemaal".into()) && teksten.contains(&"geheimpje".into()));
    let c = vraag("POST", "/api/join", br#"{"name":"Cor"}"#, true).1; let cs = js(&c)["sid"].as_str().unwrap_or("").to_string();
    let ev_c = js(&vraag("GET", &format!("/api/events?sid={}&since=0", cs), b"", true).1);
    let s = ev_c.to_string();
    ok("Cor ziet het privébericht NIET".into(), !s.contains("geheimpje") && s.contains("Hallo allemaal"));
    ok(format!("3 deelnemers, naam met accent: {}", s.contains("Bas é")), ev_c["peers"].as_array().map_or(0, |a| a.len()) == 3);
    // long-poll: wacht op een nieuw bericht
    let seq = ev_c["seq"].as_u64().unwrap_or(0);
    let (a2, p2) = (a.clone(), poort);
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(800));
        let mut s = std::net::TcpStream::connect(("127.0.0.1", p2)).unwrap(); let b = json!({"sid": a2, "scope": "group", "to": "group", "text": "later"}).to_string();
        let _ = write!(s, "POST /api/send HTTP/1.1\r\nHost: x\r\nAuthorization: Basic eDpnZWhlaW0=\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", b.len(), b); let mut r = vec![]; let _ = s.read_to_end(&mut r); });
    let t0 = Instant::now();
    let lp = js(&vraag("GET", &format!("/api/events?sid={}&since={}", cs, seq), b"", true).1);
    ok(format!("long-poll wacht en krijgt 'later' na {:.1} s", t0.elapsed().as_secs_f32()), lp.to_string().contains("later") && t0.elapsed().as_millis() >= 600);
    vraag("POST", &format!("/api/leave?sid={}", cs), b"", true);
    ok("weggaan".into(), !hub.is_lid(&cs));
    ok(format!("netwerkadressen: {:?}", lan_adressen()), true);
    ok(format!("tailscale: {:?}", tailscale_adres()), true);
    let eigen = lan_adressen()[0].clone();
    match upnp::zoek_router(&eigen) {
        Some(r) => { let e = upnp::extern_ip(&r); ok(format!("router gevonden {} -> extern {:?}, thuisadres: {}", r.host, e, e.as_deref().map(upnp::is_thuisadres).unwrap_or(false)), true); }
        None => ok("geen UPnP-router gevonden".into(), true),
    }
    let _ = std::fs::write(exe_map().join("cache").join("zelftest.txt"), uit.join("\n") + "\n");
}

fn main() -> eframe::Result<()> {
    let cfg = lees_cfg();
    let taal = s_cfg(&cfg, "lang");
    let _ = NL.set(if taal == "nl" { true } else if taal == "en" { false } else { sys_locale::get_locale().unwrap_or_default().to_lowercase().starts_with("nl") });
    if std::env::args().any(|a| a == "--zelftest") { let _ = std::fs::create_dir_all(exe_map().join("cache")); zelftest(); return Ok(()); }
    let icoon = image::load_from_memory(include_bytes!("../icon.png")).ok().map(|i| {
        let i = i.to_rgba8(); let (w, h) = i.dimensions();
        egui::IconData { rgba: i.into_raw(), width: w, height: h }
    });
    let mut v = egui::ViewportBuilder::default().with_title(format!("{} - server", APP)).with_inner_size([1040.0, 700.0]).with_min_inner_size([820.0, 520.0]);
    if let Some(i) = icoon { v = v.with_icon(i); }
    eframe::run_native(APP, eframe::NativeOptions { viewport: v, ..Default::default() },
        Box::new(move |cc| { cc.egui_ctx.set_visuals(egui::Visuals::dark()); Ok(Box::new(App::new(cfg))) }))
}
