//! Kasa-Steckdosen HS100/HS110 im Heimnetz schalten. Das Protokoll (Verschlüsselung, Nachrichten)
//! steckt in `murmel-logic`. Hier liegen das Netzwerk: die IP-Adresse über die MAC-Adresse
//! finden (UDP-Suche im Heimnetz, auf Windows wie auf Android) und die TCP-Verbindung.
//! Ohne Cloud und ohne Anmeldung (ältere Firmware). Gemeinsam für Windows und Android.

use crate::murmel_settings::KasaDevice;
use murmel_logic::{
    kasa_decrypt, kasa_parse_sysinfo, kasa_relay_ok, kasa_relay_request, kasa_tcp_body_len,
    kasa_tcp_frame, kasa_udp_frame, normalize_mac, KASA_PORT, KASA_SYSINFO_REQUEST,
};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CONNECT_TIMEOUT: Duration = Duration::from_millis(2500);
const READ_TIMEOUT: Duration = Duration::from_millis(3000);
const DISCOVERY_TIME: Duration = Duration::from_millis(2500);

/// MAC-Adresse (12 Hex-Ziffern) -> zuletzt gefundene IP.
static IPS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// Für Tests: `MURMEL_KASA_HOST=127.0.0.1:19999` richtet die Suche und alle Verbindungen auf
/// diese Adresse und diesen Anschluss.
fn host_override() -> Option<(String, u16)> {
    let value = crate::selftest_log::test_env("MURMEL_KASA_HOST")?;
    let (host, port) = value.rsplit_once(':')?;
    Some((host.to_string(), port.parse().ok()?))
}

fn port() -> u16 {
    host_override().map_or(KASA_PORT, |(_, port)| port)
}

fn cached(mac: &str) -> Option<String> {
    IPS.lock().ok()?.as_ref()?.get(mac).cloned()
}

fn remember(mac: &str, ip: &str) {
    if let Ok(mut map) = IPS.lock() {
        map.get_or_insert_with(HashMap::new).insert(mac.to_string(), ip.to_string());
    }
}

fn forget(mac: &str) {
    if let Ok(mut map) = IPS.lock() {
        if let Some(map) = map.as_mut() {
            map.remove(mac);
        }
    }
}

/// Die eigene IPv4-Adresse im Heimnetz (ohne etwas zu senden).
fn local_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

fn search_targets() -> Vec<SocketAddr> {
    if let Some((host, port)) = host_override() {
        return (host.as_str(), port).to_socket_addrs().map(|a| a.collect()).unwrap_or_default();
    }
    let mut targets = vec![SocketAddr::from((Ipv4Addr::BROADCAST, KASA_PORT))];
    if let Some(ip) = local_ipv4() {
        let [a, b, c, _] = ip.octets();
        targets.push(SocketAddr::from((Ipv4Addr::new(a, b, c, 255), KASA_PORT)));
    }
    targets
}

/// Sucht Kasa-Geräte im Heimnetz: schickt die verschlüsselte Geräteabfrage an alle und liest die
/// Antworten. Liefert MAC-Adresse (12 Hex-Ziffern) -> IP.
pub fn discover() -> HashMap<String, String> {
    let mut found = HashMap::new();
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return found;
    };
    let _ = socket.set_broadcast(true);
    let _ = socket.set_read_timeout(Some(Duration::from_millis(250)));
    let targets = search_targets();
    let frame = kasa_udp_frame(KASA_SYSINFO_REQUEST);
    let start = Instant::now();
    let mut sent = 0;
    let mut buffer = [0u8; 4096];
    while start.elapsed() < DISCOVERY_TIME {
        // Zweimal senden (jetzt und nach einer Sekunde): UDP kann Pakete verlieren.
        if sent == 0 || (sent == 1 && start.elapsed() > Duration::from_millis(1000)) {
            for target in &targets {
                let _ = socket.send_to(&frame, target);
            }
            sent += 1;
        }
        if let Ok((len, from)) = socket.recv_from(&mut buffer) {
            let reply = String::from_utf8_lossy(&kasa_decrypt(&buffer[..len])).to_string();
            if let Some(info) = kasa_parse_sysinfo(&reply) {
                found.insert(info.mac, from.ip().to_string());
            }
        }
    }
    found
}

/// Die bekannte IP eines Geräts: eingetragene IP, sonst die zuletzt gefundene.
fn known_ip(device: &KasaDevice) -> Option<String> {
    if let Ok(ip) = device.ip.trim().parse::<Ipv4Addr>() {
        return Some(ip.to_string());
    }
    cached(&normalize_mac(&device.mac))
}

/// Sucht im Netz und merkt sich alle gefundenen Geräte.
fn search_network() {
    for (mac, ip) in discover() {
        remember(&mac, &ip);
    }
}

/// Eine Anfrage an ein Gerät über TCP.
fn exchange(ip: &str, json: &str) -> Result<String, String> {
    let address: SocketAddr = (ip, port())
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "keine Adresse".to_string())?;
    let mut stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let _ = stream.set_write_timeout(Some(READ_TIMEOUT));
    stream.write_all(&kasa_tcp_frame(json)).map_err(|e| e.to_string())?;
    let mut header = [0u8; 4];
    stream.read_exact(&mut header).map_err(|e| e.to_string())?;
    let len = kasa_tcp_body_len(header).ok_or_else(|| "unsinnige Antwort".to_string())?;
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&kasa_decrypt(&body)).to_string())
}

/// Schickt den Schaltbefehl an `ip`. `true`, wenn das Gerät ihn angenommen hat.
fn try_switch(ip: &str, on: bool) -> bool {
    match exchange(ip, &kasa_relay_request(on)) {
        Ok(reply) if kasa_relay_ok(&reply) => {
            crate::selftest_log::line(&format!("Kasa: {ip} {}", if on { "an" } else { "aus" }));
            true
        }
        _ => false,
    }
}

/// Schaltet eine Steckdose. Eine gemerkte IP, die nicht mehr antwortet (neue Adresse vom Router),
/// wird verworfen und das Gerät einmal neu gesucht, außer die Suche lief gerade eben schon
/// (`searched`). Eine fest eingetragene IP wird nie ersetzt.
fn switch_one(device: &KasaDevice, on: bool, searched: bool) -> bool {
    let mac = normalize_mac(&device.mac);
    if device.ip.trim().parse::<Ipv4Addr>().is_err() && mac.len() != 12 {
        return false;
    }
    let manual = device.ip.trim().parse::<Ipv4Addr>().is_ok();
    if let Some(ip) = known_ip(device) {
        if try_switch(&ip, on) {
            return true;
        }
        if manual {
            return false;
        }
        forget(&mac);
    }
    if searched {
        return false;
    }
    search_network();
    match cached(&mac) {
        Some(ip) => {
            crate::selftest_log::line(&format!("Kasa: Gerät gefunden unter {ip}"));
            try_switch(&ip, on)
        }
        None => false,
    }
}

/// Schaltet die Steckdosen `devices` gleichzeitig. Liefert die Positionen der nicht erreichten.
pub fn switch(devices: &[KasaDevice], on: bool) -> Vec<usize> {
    // Eine gemeinsame Suche im Netz für alle Geräte ohne bekannte IP, statt dass jedes selbst sucht.
    let searched = devices.iter().any(|d| known_ip(d).is_none());
    if searched {
        search_network();
        for device in devices.iter().filter(|d| cached(&normalize_mac(&d.mac)).is_some()) {
            crate::selftest_log::line(&format!(
                "Kasa: Gerät gefunden unter {}",
                known_ip(device).unwrap_or_default()
            ));
        }
    }
    let handles: Vec<_> = devices
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, device)| std::thread::spawn(move || (index, switch_one(&device, on, searched))))
        .collect();
    handles
        .into_iter()
        .filter_map(|h| h.join().ok())
        .filter(|(_, ok)| !ok)
        .map(|(index, _)| index)
        .collect()
}
