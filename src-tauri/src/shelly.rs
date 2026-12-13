//! Shelly-Lichter (Gen2 und neuer) im Heimnetz schalten: die IP kommt über den Gerätenamen
//! (`<kennung>.local`, sonst mDNS), geschaltet wird per `GET /rpc/Switch.Set` über HTTP, bei
//! eingeschaltetem Passwort mit Digest-Anmeldung. Ohne Cloud. Die Entscheidungen (Pfad,
//! Anmeldung) liegen in `murmel-logic`.

use crate::murmel_settings::MurmelSettings;
use murmel_logic::{digest_header, match_devices, parse_status, switch_path};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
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

/// IPv4-Adresse zu `<kennung>.local` über den Namensdienst von Windows.
fn resolve_by_name(id: &str) -> Option<String> {
    (format!("{id}.local"), 80u16)
        .to_socket_addrs()
        .ok()?
        .find(|a| a.is_ipv4())
        .map(|a| a.ip().to_string())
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

fn resolve(id: &str) -> Option<(String, u16)> {
    if let Some(over) = host_override() {
        return Some(over);
    }
    if let Some(ip) = cached(id) {
        return Some((ip, 80));
    }
    let ip = resolve_by_name(id).or_else(|| resolve_by_mdns(id))?;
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

/// Befehl „Licht an/aus“: passende Lichter wählen, schalten und das Ergebnis beschreiben.
pub fn run_light(settings: &MurmelSettings, target: &str, on: bool) -> Result<String, String> {
    let names: Vec<String> = settings.shellys.iter().map(|d| d.name.clone()).collect();
    let matched = match_devices(target, &names);
    if matched.is_empty() {
        return Err(if names.is_empty() {
            "Keine Lichter eingetragen".to_string()
        } else {
            format!("Welches Licht? (gehört: {target})")
        });
    }
    let devices: Vec<(String, String)> = matched
        .iter()
        .map(|&i| (settings.shellys[i].id.clone(), settings.shellys[i].password.clone()))
        .collect();
    let failed = switch(&devices, on);
    if !failed.is_empty() {
        let unreachable: Vec<&str> = matched
            .iter()
            .map(|&i| &settings.shellys[i])
            .filter(|d| failed.contains(&d.id))
            .map(|d| d.name.as_str())
            .collect();
        return Err(format!("{} nicht erreichbar", unreachable.join(", ")));
    }
    let state = if on { "an" } else { "aus" };
    Ok(if matched.len() == 1 {
        format!("{} {state}", names[matched[0]])
    } else {
        format!("{} Lichter {state}", matched.len())
    })
}
