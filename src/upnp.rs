// Doorgang via de router (UPnP), alleen BINNEN het eigen huis.
// Situatie: modem -> router -> pc. Telefoon op het wifi van het modem zit in een ander netwerkje en ziet de pc niet.
// DraveLink vraagt de router om poort X door te sturen naar deze pc. Dat doen we ALLEEN als het "buiten"-adres
// van die router zelf een thuisadres is (192.168.x / 10.x / 172.16-31.x). Dan gaat het deurtje alleen open
// naar het netwerk van het modem, nooit naar het internet.
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Router { pub control: String, pub service: String, pub host: String }

#[derive(Clone, Debug)]
pub enum Status {
    Bezig,
    Gelukt { extern_ip: String, poort: u16 },
    GeenRouter,          // geen router gevonden die UPnP doet (meestal: maar één netwerk, dan is het ook niet nodig)
    NietNodig,           // router hangt direct aan het internet: we openen NIETS (veiligheid)
    Mislukt(String),
    Uit,
}

/// Is dit een adres binnen een thuisnetwerk?
pub fn is_thuisadres(ip: &str) -> bool {
    match ip.parse::<Ipv4Addr>() {
        Ok(a) => { let o = a.octets(); o[0] == 10 || (o[0] == 172 && (16..=31).contains(&o[1])) || (o[0] == 192 && o[1] == 168) }
        Err(_) => false,
    }
}

fn http(host: &str, pad: &str, methode: &str, extra: &str, body: &str) -> Result<String, String> {
    let adr: SocketAddr = host.parse().map_err(|_| format!("adres {}", host))?;
    let mut s = TcpStream::connect_timeout(&adr, Duration::from_secs(3)).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
    let verzoek = format!("{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n{}Content-Length: {}\r\n\r\n{}", methode, pad, host, extra, body.len(), body);
    s.write_all(verzoek.as_bytes()).map_err(|e| e.to_string())?;
    let mut r = Vec::new();
    let _ = s.read_to_end(&mut r);
    let t = String::from_utf8_lossy(&r).to_string();
    if t.is_empty() { return Err("geen antwoord".into()); }
    Ok(t)
}
fn split_url(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("http://")?;
    let (host, pad) = match rest.find('/') { Some(i) => (&rest[..i], &rest[i..]), None => (rest, "/") };
    let host = if host.contains(':') { host.to_string() } else { format!("{}:80", host) };
    Some((host, pad.to_string()))
}
fn tag<'a>(xml: &'a str, naam: &str) -> Option<&'a str> {
    let a = format!("<{}>", naam); let b = format!("</{}>", naam);
    let i = xml.find(&a)? + a.len(); let j = xml[i..].find(&b)? + i;
    Some(xml[i..j].trim())
}
/// Tag met mogelijk een namespace-voorvoegsel, bv. <NewExternalIPAddress> of <u:...>.
fn tag_los<'a>(xml: &'a str, naam: &str) -> Option<&'a str> {
    if let Some(v) = tag(xml, naam) { return Some(v); }
    let i = xml.find(&format!(":{}>", naam))? + naam.len() + 2;
    let j = xml[i..].find('<')? + i;
    Some(xml[i..j].trim())
}

/// Zoek een router die poorten kan doorsturen (SSDP), vanaf het netwerkadres `eigen_ip`.
pub fn zoek_router(eigen_ip: &str) -> Option<Router> {
    let sock = UdpSocket::bind((eigen_ip, 0)).or_else(|_| UdpSocket::bind("0.0.0.0:0")).ok()?;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(400)));
    for st in ["urn:schemas-upnp-org:device:InternetGatewayDevice:1", "urn:schemas-upnp-org:device:InternetGatewayDevice:2",
               "urn:schemas-upnp-org:service:WANIPConnection:1"] {
        let m = format!("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {}\r\n\r\n", st);
        let _ = sock.send_to(m.as_bytes(), "239.255.255.250:1900");
    }
    let tot = Instant::now() + Duration::from_millis(2600);
    let mut plekken: Vec<String> = Vec::new();
    let mut buf = [0u8; 2048];
    while Instant::now() < tot {
        if let Ok((n, _)) = sock.recv_from(&mut buf) {
            let t = String::from_utf8_lossy(&buf[..n]).to_string();
            for regel in t.lines() {
                if let Some((k, v)) = regel.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("location") { let v = v.trim().to_string(); if !plekken.contains(&v) { plekken.push(v); } }
                }
            }
        }
    }
    for plek in plekken {
        let Some((host, pad)) = split_url(&plek) else { continue };
        let Ok(xml) = http(&host, &pad, "GET", "", "") else { continue };
        for dienst in ["urn:schemas-upnp-org:service:WANIPConnection:2", "urn:schemas-upnp-org:service:WANIPConnection:1",
                       "urn:schemas-upnp-org:service:WANPPPConnection:1"] {
            let Some(i) = xml.find(&format!("<serviceType>{}</serviceType>", dienst)) else { continue };
            let rest = &xml[i..];
            let eind = rest.find("</service>").unwrap_or(rest.len());
            let Some(ctrl) = tag(&rest[..eind], "controlURL") else { continue };
            let (h, p) = if ctrl.starts_with("http://") { match split_url(ctrl) { Some(x) => x, None => continue } }
                         else { (host.clone(), if ctrl.starts_with('/') { ctrl.to_string() } else { format!("/{}", ctrl) }) };
            return Some(Router { control: p, service: dienst.to_string(), host: h });
        }
    }
    None
}

fn soap(r: &Router, actie: &str, args: &str) -> Result<String, String> {
    let body = format!("<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{a} xmlns:u=\"{s}\">{args}</u:{a}></s:Body></s:Envelope>",
                       a = actie, s = r.service, args = args);
    let extra = format!("Content-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{}#{}\"\r\n", r.service, actie);
    let t = http(&r.host, &r.control, "POST", &extra, &body)?;
    let code: u16 = t.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    if code == 200 { Ok(t) } else { Err(tag_los(&t, "errorDescription").map(|s| s.to_string()).unwrap_or(format!("HTTP {}", code))) }
}
pub fn extern_ip(r: &Router) -> Result<String, String> {
    let t = soap(r, "GetExternalIPAddress", "")?;
    tag_los(&t, "NewExternalIPAddress").map(|s| s.to_string()).ok_or("geen extern adres".into())
}
pub fn open(r: &Router, extern_poort: u16, eigen_ip: &str, poort: u16) -> Result<(), String> {
    let args = |duur: u32| format!("<NewRemoteHost></NewRemoteHost><NewExternalPort>{}</NewExternalPort><NewProtocol>TCP</NewProtocol><NewInternalPort>{}</NewInternalPort><NewInternalClient>{}</NewInternalClient><NewEnabled>1</NewEnabled><NewPortMappingDescription>DraveLink</NewPortMappingDescription><NewLeaseDuration>{}</NewLeaseDuration>",
                                   extern_poort, poort, eigen_ip, duur);
    // eerst met tijdslimiet (1 uur, wordt ververst); sommige routers kennen alleen 0 = tot we het weghalen
    soap(r, "AddPortMapping", &args(3600)).or_else(|_| soap(r, "AddPortMapping", &args(0))).map(|_| ())
}
pub fn dicht(r: &Router, extern_poort: u16) {
    let _ = soap(r, "DeletePortMapping", &format!("<NewRemoteHost></NewRemoteHost><NewExternalPort>{}</NewExternalPort><NewProtocol>TCP</NewProtocol>", extern_poort));
}

/// Alles in één keer: router zoeken, veiligheidscheck, deurtje openen.
pub fn regel(eigen_ip: &str, poort: u16) -> (Status, Option<(Router, u16)>) {
    let Some(r) = zoek_router(eigen_ip) else { return (Status::GeenRouter, None) };
    let ext = match extern_ip(&r) { Ok(e) => e, Err(e) => return (Status::Mislukt(e), None) };
    if !is_thuisadres(&ext) { return (Status::NietNodig, None); }
    let mut laatste = String::new();
    for p in poort..poort.saturating_add(5) {
        match open(&r, p, eigen_ip, poort) {
            Ok(()) => return (Status::Gelukt { extern_ip: ext, poort: p }, Some((r, p))),
            Err(e) => laatste = e,
        }
    }
    (Status::Mislukt(laatste), None)
}
