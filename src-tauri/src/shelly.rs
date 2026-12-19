//! Shelly-Lichter (Gen2 und neuer) im Heimnetz schalten: die IP kommt über den Gerätenamen
//! (`<kennung>.local`, sonst mDNS), geschaltet wird per `GET /rpc/Switch.Set` über HTTP, bei
//! eingeschaltetem Passwort mit Digest-Anmeldung. Ohne Cloud. Die Entscheidungen (Pfad,
//! Anmeldung) liegen in `murmel-logic`.

use crate::murmel_settings::MurmelSettings;
use murmel_logic::{digest_header, parse_status, qualify_host, search_net_hosts, shelly_info_id, switch_path};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream, ToSocketAddrs};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CONNECT_TIMEOUT: Duration = Duration::from_millis(2500);
const READ_TIMEOUT: Duration = Duration::from_millis(3500);
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(5);

static IPS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// Für Tests: `MURMEL_SHELLY_HOST=127.0.0.1:18080` schickt alle Anfragen dorthin.
fn host_override() -> Option<(String, u16)> {
    let value = crate::selftest_log::test_env("MURMEL_SHELLY_HOST")?;
    let (host, port) = value.rsplit_once(':')?;
    Some((host.to_string(), port.parse().ok()?))
}

fn cached(id: &str) -> Option<String> {
    IPS.lock().ok()?.as_ref()?.get(id).cloned()
}

fn remember(id: &str, ip: &str) {
    if let Ok(mut map) = IPS.lock() {
        map.get_or_insert_with(HashMap::new).insert(id.to_string(), ip.to_string());
    }
}

fn forget(id: &str) {
    if let Ok(mut map) = IPS.lock() {
        if let Some(map) = map.as_mut() {
            map.remove(id);
        }
    }
}

/// IPv4-Adresse zu `<kennung>.<Zusatz>` über den Namensdienst von Windows. Der Zusatz kommt aus
/// den Einstellungen (Standard `local`, bei manchen Routern `lan`). Ist er nicht `local`, wird
/// danach noch `local` versucht.
fn resolve_by_name(id: &str) -> Option<String> {
    let suffix = crate::murmel_settings::current().host_suffix;
    let mut names = vec![qualify_host(id, &suffix)];
    let local = qualify_host(id, "local");
    if !names.contains(&local) {
        names.push(local);
    }
    names.into_iter().find_map(|name| {
        (name, 80u16)
            .to_socket_addrs()
            .ok()?
            .find(|a| a.is_ipv4())
            .map(|a| a.ip().to_string())
    })
}

/// Sucht `id` per mDNS (`_http._tcp`), falls der Namensdienst es nicht auflöst.
fn resolve_by_mdns(id: &str) -> Option<String> {
    let daemon = mdns_sd::ServiceDaemon::new().ok()?;
    let receiver = daemon.browse("_http._tcp.local.").ok()?;
    let wanted = id.to_lowercase();
    let deadline = Instant::now() + DISCOVERY_TIMEOUT;
    let mut found = None;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match receiver.recv_timeout(left) {
            Ok(mdns_sd::ServiceEvent::ServiceResolved(info)) => {
                if info.get_fullname().to_lowercase().starts_with(&wanted) {
                    found = info
                        .get_addresses()
                        .iter()
                        .filter_map(|a| a.to_string().parse::<IpAddr>().ok())
                        .find(|a| a.is_ipv4())
                        .map(|a| a.to_string());
                    if found.is_some() {
                        break;
                    }
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let _ = daemon.shutdown();
    found
}

/// Fragt eine Adresse nach `GET /shelly` und liefert die Gerätekennung, falls dort ein Shelly antwortet.
fn probe(ip: Ipv4Addr) -> Option<String> {
    let address = std::net::SocketAddr::from((ip, 80));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(500)).ok()?;
    stream.set_read_timeout(Some(Duration::from_millis(900))).ok()?;
    stream
        .write_all(format!("GET /shelly HTTP/1.1\r\nHost: {ip}\r\nConnection: close\r\n\r\n").as_bytes())
        .ok()?;
    let mut raw = Vec::new();
    stream.take(16_384).read_to_end(&mut raw).ok()?;
    shelly_info_id(&String::from_utf8_lossy(&raw))
}

/// Fragt alle Adressen der Suchnetze einzeln ab (mDNS und Namen gehen nicht über Netzgrenzen und
/// nicht durch ein VPN). Liefert Kennung -> IP aller gefundenen Shellys und merkt sie sich.
fn sweep() -> HashMap<String, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let mut hosts: Vec<Ipv4Addr> = Vec::new();
    for (network, prefix) in crate::kasa::search_networks() {
        hosts.extend(search_net_hosts(network, prefix));
    }
    let next = AtomicUsize::new(0);
    let found: Mutex<HashMap<String, String>> = Mutex::new(HashMap::new());
    std::thread::scope(|scope| {
        for _ in 0..48 {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(&ip) = hosts.get(index) else { break };
                if let Some(id) = probe(ip) {
                    if let Ok(mut map) = found.lock() {
                        map.insert(id, ip.to_string());
                    }
                }
            });
        }
    });
    let found = found.into_inner().unwrap_or_default();
    for (id, ip) in &found {
        remember(id, ip);
    }
    found
}

fn resolve(id: &str) -> Option<(String, u16)> {
    if let Some(over) = host_override() {
        return Some(over);
    }
    if let Some(ip) = cached(id) {
        return Some((ip, 80));
    }
    let ip = resolve_by_name(id)
        .or_else(|| sweep().get(&id.to_lowercase()).cloned())
        .or_else(|| resolve_by_mdns(id))?;
    remember(id, &ip);
    Some((ip, 80))
}

/// Eine HTTP-Anfrage. Liefert Statuscode und den Kopf der Antwort.
fn http_get(host: &str, port: u16, path: &str, authorization: Option<&str>) -> Result<(u16, String), String> {
    let address = (host, port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("keine Adresse")?;
    let mut stream =
        TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(READ_TIMEOUT)).map_err(|e| e.to_string())?;
    let mut request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n");
    if let Some(auth) = authorization {
        request.push_str(&format!("Authorization: {auth}\r\n"));
    }
    request.push_str("Connection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    // Bis zum Ende lesen, höchstens 64 KB.
    stream.take(65_536).read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw).to_string();
    let head = text.split("\r\n\r\n").next().unwrap_or("").to_string();
    Ok((parse_status(&head), head))
}

fn cnonce() -> String {
    format!("{:016x}", std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64))
}

/// Schaltet ein Gerät. `true` bei Erfolg.
fn switch_one(id: &str, password: &str, on: bool) -> bool {
    let path = switch_path(on);
    for attempt in 0..2 {
        let Some((host, port)) = resolve(id) else {
            return false;
        };
        let result = http_get(&host, port, &path, None).and_then(|(status, head)| match status {
            200 => Ok(true),
            401 if !password.is_empty() => {
                let auth = digest_header(&head, &path, password, &cnonce())
                    .ok_or("Anmeldung nicht lesbar")?;
                Ok(http_get(&host, port, &path, Some(&auth))?.0 == 200)
            }
            _ => Ok(false),
        });
        match result {
            Ok(true) => return true,
            // IP hat sich vielleicht geändert: vergessen und beim zweiten Versuch neu suchen.
            _ if attempt == 0 => forget(id),
            _ => {}
        }
    }
    false
}

/// Schaltet alle `devices` (Kennung, Passwort) gleichzeitig. Liefert die Kennungen, die nicht
/// erreicht wurden.
pub fn switch(devices: &[(String, String)], on: bool) -> Vec<String> {
    let handles: Vec<_> = devices
        .iter()
        .cloned()
        .map(|(id, password)| {
            std::thread::spawn(move || (switch_one(&id, &password, on), id))
        })
        .collect();
    handles
        .into_iter()
        .filter_map(|h| h.join().ok())
        .filter(|(ok, _)| !ok)
        .map(|(_, id)| id)
        .collect()
}

/// Befehl „Licht an/aus“ (Shelly-Lichter und Kasa-Steckdosen).
pub fn run_light(settings: &MurmelSettings, target: &str, on: bool, authorized: bool) -> Result<String, String> {
    crate::lights::run(settings, target, on, authorized, &|devices, on| Ok(switch(devices, on)))
}

/// Prüfbericht für den Knopf „Geräte suchen und prüfen“ (Kennung, Name je Gerät).
pub fn check(devices: &[(String, String)]) -> Vec<String> {
    let mut lines = Vec::new();
    if devices.is_empty() {
        return lines;
    }
    let nets = crate::kasa::search_networks();
    let list: Vec<String> = nets.iter().map(|(n, p)| format!("{n}/{p}")).collect();
    lines.push(format!("Shelly: Einzelabfrage in {}", if list.is_empty() { "keinem Netz".into() } else { list.join(", ") }));
    let started = Instant::now();
    let found = sweep();
    lines.push(format!("Shelly: Suche in {} ms, {} Gerät(e) gefunden", started.elapsed().as_millis(), found.len()));
    for (id, name) in devices {
        let key = id.to_lowercase();
        let by_name = resolve_by_name(&key);
        let ip = found.get(&key).cloned().or_else(|| by_name.clone());
        match ip {
            None => lines.push(format!("{name}: nicht gefunden (weder Einzelabfrage noch Rechnername)")),
            Some(ip) => {
                let how = if found.contains_key(&key) { "Einzelabfrage" } else { "Rechnername" };
                let started = Instant::now();
                match http_get(&ip, 80, "/shelly", None) {
                    Ok((status, _)) => lines.push(format!(
                        "{name}: erreichbar unter {ip} ({how}, Antwort {status}, {} ms)",
                        started.elapsed().as_millis()
                    )),
                    Err(e) => lines.push(format!("{name}: {ip} ({how}) nicht erreichbar: {e}")),
                }
            }
        }
    }
    lines
}
