//! Kasa-Steckdosen HS100/HS110 im Heimnetz schalten. Das Protokoll (Verschlüsselung, Nachrichten)
//! steckt in `murmel-logic`. Hier liegen das Netzwerk: die IP-Adresse über die MAC-Adresse
//! finden (UDP-Suche im Heimnetz, auf Windows wie auf Android) und die TCP-Verbindung.
//! Ohne Cloud und ohne Anmeldung (ältere Firmware). Gemeinsam für Windows und Android.

use crate::murmel_settings::KasaDevice;
use murmel_logic::{
    kasa_decrypt, kasa_directed_broadcast, parse_search_net, search_net_hosts, kasa_is_search_address, kasa_parse_sysinfo, kasa_relay_ok, kasa_relay_request, kasa_tcp_body_len,
    kasa_tcp_frame, kasa_udp_frame, normalize_mac, tapo_discovery_query, tapo_parse_discovery, TapoFound, KASA_PORT,
    KASA_SYSINFO_REQUEST, TAPO_DISCOVERY_PORTS,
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

/// Zuletzt gefundene Tapo-Geräte: IP -> Angaben aus der Suche (für die Prüfung).
static TAPO_FOUND: Mutex<Option<HashMap<String, TapoFound>>> = Mutex::new(None);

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

/// Ein Netz, in dem das Gerät selbst eine Adresse hat: eigene IP und Broadcast-Adresse.
#[derive(Clone, Copy, Debug)]
struct LocalNet {
    ip: Ipv4Addr,
    broadcast: Ipv4Addr,
}

/// Die Netze des Geräts, gelesen von den Netzwerkschnittstellen (WLAN, LAN, auch VPN). Es wird
/// nichts gesendet und kein Server im Internet gefragt: die Suche braucht keine Route ins Internet
/// und hängt nicht von der Standardroute ab (die bei einem VPN die falsche Adresse liefert).
fn local_nets() -> Vec<LocalNet> {
    let Ok(interfaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };
    let mut nets = Vec::new();
    for interface in interfaces {
        if let if_addrs::IfAddr::V4(v4) = interface.addr {
            if kasa_is_search_address(v4.ip) {
                nets.push(LocalNet { ip: v4.ip, broadcast: kasa_directed_broadcast(v4.ip, v4.netmask) });
            }
        }
    }
    nets
}

/// Ziele der Suche für ein Netz: der Broadcast des Netzes und der allgemeine Broadcast.
fn search_targets(net: &LocalNet) -> Vec<SocketAddr> {
    let mut targets = vec![
        SocketAddr::from((net.broadcast, KASA_PORT)),
        SocketAddr::from((Ipv4Addr::BROADCAST, KASA_PORT)),
    ];
    // Tapo-Geräte antworten auf eine eigene Suche (Port 20002/20004).
    for port in TAPO_DISCOVERY_PORTS {
        targets.push(SocketAddr::from((net.broadcast, port)));
        targets.push(SocketAddr::from((Ipv4Addr::BROADCAST, port)));
    }
    targets
}

/// Das eingestellte Suchnetz (Netzadresse, Maskenlänge), falls eines gesetzt und lesbar ist.
pub fn configured_net() -> Option<(Ipv4Addr, u8)> {
    parse_search_net(&crate::murmel_settings::current().search_net)
}

/// Netze für die Einzelabfrage-Suche (Shelly): das eingestellte Suchnetz und je Schnittstelle das
/// /24-Netz um die eigene Adresse. Ohne doppelte, höchstens vier.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn search_networks() -> Vec<(Ipv4Addr, u8)> {
    let mut nets: Vec<(Ipv4Addr, u8)> = Vec::new();
    if let Some(net) = configured_net() {
        nets.push(net);
    }
    for net in local_nets() {
        let [a, b, c, _] = net.ip.octets();
        let own = (Ipv4Addr::new(a, b, c, 0), 24);
        if !nets.contains(&own) {
            nets.push(own);
        }
    }
    nets.truncate(4);
    nets
}

/// Sucht Kasa-Geräte im Heimnetz: schickt die verschlüsselte Geräteabfrage an alle und liest die
/// Antworten. Von jeder Netzwerkschnittstelle aus (ein Socket je Netz, an dessen Adresse gebunden),
/// damit die Abfrage ins WLAN geht und nicht nur über die Standardroute. Liefert MAC-Adresse
/// (12 Hex-Ziffern) -> IP.
pub fn discover() -> HashMap<String, String> {
    let mut found = HashMap::new();
    // Je Netz ein Socket mit seinen Zielen. Ohne erkannte Netze: ein Socket, nur allgemeiner Broadcast.
    let mut sockets: Vec<(UdpSocket, Vec<SocketAddr>)> = Vec::new();
    if let Some((host, port)) = host_override() {
        if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
            let targets = (host.as_str(), port).to_socket_addrs().map(|a| a.collect()).unwrap_or_default();
            sockets.push((socket, targets));
        }
    } else {
        for net in local_nets() {
            if let Ok(socket) = UdpSocket::bind((net.ip, 0)) {
                sockets.push((socket, search_targets(&net)));
            }
        }
        // Eingestelltes Suchnetz: Broadcast und jede Adresse einzeln ansprechen (manche Router
        // reichen Broadcasts nicht zwischen den WLANs weiter, Einzelabfragen schon).
        if let Some((network, prefix)) = configured_net() {
            if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
                let broadcast = kasa_directed_broadcast(network, std::net::Ipv4Addr::from(u32::MAX << (32 - u32::from(prefix))));
                let mut targets = Vec::new();
                for port in std::iter::once(KASA_PORT).chain(TAPO_DISCOVERY_PORTS) {
                    targets.push(SocketAddr::from((broadcast, port)));
                }
                targets.extend(
                    search_net_hosts(network, prefix)
                        .into_iter()
                        .flat_map(|ip| std::iter::once(KASA_PORT).chain(TAPO_DISCOVERY_PORTS).map(move |port| SocketAddr::from((ip, port)))),
                );
                sockets.push((socket, targets));
            }
        }
        if sockets.is_empty() {
            if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
                let targets = std::iter::once(KASA_PORT).chain(TAPO_DISCOVERY_PORTS).map(|port| SocketAddr::from((Ipv4Addr::BROADCAST, port))).collect();
                sockets.push((socket, targets));
            }
        }
    }
    for (socket, _) in &sockets {
        let _ = socket.set_broadcast(true);
        let _ = socket.set_read_timeout(Some(Duration::from_millis(60)));
    }
    let frame = kasa_udp_frame(KASA_SYSINFO_REQUEST);
    let tapo_frame = tapo_discovery_query(std::process::id());
    let start = Instant::now();
    let mut sent = 0;
    let mut buffer = [0u8; 4096];
    while start.elapsed() < DISCOVERY_TIME {
        // Zweimal senden (jetzt und nach einer Sekunde): UDP kann Pakete verlieren.
        if sent == 0 || (sent == 1 && start.elapsed() > Duration::from_millis(1000)) {
            for (socket, targets) in &sockets {
                for target in targets {
                    let payload = if TAPO_DISCOVERY_PORTS.contains(&target.port()) { &tapo_frame } else { &frame };
                    let _ = socket.send_to(payload, target);
                }
            }
            sent += 1;
        }
        for (socket, _) in &sockets {
            if let Ok((len, from)) = socket.recv_from(&mut buffer) {
                if TAPO_DISCOVERY_PORTS.contains(&from.port()) {
                    if let Some(tapo) = tapo_parse_discovery(&buffer[..len]) {
                        found.insert(tapo.mac.clone(), from.ip().to_string());
                        if let Ok(mut map) = TAPO_FOUND.lock() {
                            map.get_or_insert_with(HashMap::new).insert(from.ip().to_string(), tapo);
                        }
                    }
                    continue;
                }
                let reply = String::from_utf8_lossy(&kasa_decrypt(&buffer[..len])).to_string();
                if let Some(info) = kasa_parse_sysinfo(&reply) {
                    found.insert(info.mac, from.ip().to_string());
                }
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

/// Versucht es als Tapo-Steckdose (P110/P115), falls ein TP-Link-Konto eingetragen ist.
fn try_tapo(ip: &str, on: bool) -> bool {
    let settings = crate::murmel_settings::current();
    if !crate::tapo::configured(&settings.tapo_email, &settings.tapo_password) {
        return false;
    }
    match crate::tapo::switch(ip, &settings.tapo_email, &settings.tapo_password, on) {
        Ok(()) => true,
        Err(error) => {
            crate::selftest_log::line(&format!("Tapo: {ip}: {error}"));
            false
        }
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
        if try_switch(&ip, on) || try_tapo(&ip, on) {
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
            try_switch(&ip, on) || try_tapo(&ip, on)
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

/// Prüfbericht für den Knopf „Geräte suchen und prüfen“: welche Netze benutzt werden, was die
/// Suche findet und ob sich jede Steckdose erreichen lässt. Merkt sich dabei die gefundenen
/// Adressen. Jede Zeile ist ein Satz für die Anzeige.
pub fn diagnose(devices: &[KasaDevice]) -> Vec<String> {
    let mut lines = Vec::new();
    let nets = local_nets();
    if nets.is_empty() {
        lines.push("Kasa: kein Heimnetz an den Schnittstellen gefunden (nur allgemeiner Broadcast).".to_string());
    }
    for net in &nets {
        lines.push(format!("Kasa: Netz {} (Broadcast {})", net.ip, net.broadcast));
    }
    match configured_net() {
        Some((network, prefix)) => lines.push(format!("Kasa: Suchnetz {network}/{prefix} (Einzelabfragen)")),
        None => lines.push("Kasa: Suchnetz automatisch".to_string()),
    }
    let started = Instant::now();
    let found = discover();
    lines.push(format!(
        "Kasa: Suche in {} ms, {} Gerät(e) gefunden",
        started.elapsed().as_millis(),
        found.len()
    ));
    for (mac, ip) in &found {
        remember(mac, ip);
        let tapo = TAPO_FOUND.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(ip).cloned()));
        match tapo {
            Some(t) if t.https || (!t.encrypt_type.is_empty() && !t.encrypt_type.eq_ignore_ascii_case("KLAP")) => lines.push(format!(
                "  gefunden: {mac} unter {ip} (Tapo {}, Verschlüsselung {}{}: von Murmel nicht unterstützt, nur KLAP)",
                t.model,
                t.encrypt_type,
                if t.https { ", HTTPS" } else { "" }
            )),
            Some(t) => lines.push(format!("  gefunden: {mac} unter {ip} (Tapo {})", t.model)),
            None => lines.push(format!("  gefunden: {mac} unter {ip}")),
        }
    }
    for device in devices {
        let mac = normalize_mac(&device.mac);
        let manual = device.ip.trim().parse::<Ipv4Addr>().ok();
        let (ip, how) = match (manual, found.get(&mac)) {
            (Some(ip), _) => (Some(ip.to_string()), "eingetragene Adresse"),
            (None, Some(ip)) => (Some(ip.clone()), "über die MAC-Adresse gefunden"),
            (None, None) => (None, ""),
        };
        let name = &device.name;
        match ip {
            None if mac.len() != 12 => {
                lines.push(format!("{name}: MAC-Adresse unlesbar (12 Ziffern oder Buchstaben a-f nötig)"));
            }
            None => lines.push(format!(
                "{name}: nicht gefunden. Die Abfrage im Netz blieb ohne Antwort. (Bei einer Tapo-Steckdose hilft eine feste IP in der Zeile, falls die Suche sie nicht findet.)"
            )),
            Some(ip) => {
                let started = Instant::now();
                match exchange(&ip, KASA_SYSINFO_REQUEST) {
                    Ok(_) => lines.push(format!(
                        "{name}: erreichbar unter {ip} ({how}, {} ms)",
                        started.elapsed().as_millis()
                    )),
                    Err(e) => {
                        let settings = crate::murmel_settings::current();
                        if !crate::tapo::configured(&settings.tapo_email, &settings.tapo_password) {
                            lines.push(format!(
                                "{name}: {ip} ({how}) nicht erreichbar: {e}. Eine Tapo-Steckdose (P110/P115) braucht das TP-Link-Konto in den Einstellungen."
                            ));
                        } else {
                            match crate::tapo::probe(&ip, &settings.tapo_email, &settings.tapo_password) {
                                Ok(model) => lines.push(format!(
                                    "{name}: Tapo {model} erreichbar unter {ip} ({how}, {} ms)",
                                    started.elapsed().as_millis()
                                )),
                                Err(tapo_error) => lines.push(format!(
                                    "{name}: {ip} ({how}) nicht erreichbar (Kasa: {e}; Tapo: {tapo_error})"
                                )),
                            }
                        }
                    }
                }
            }
        }
    }
    lines
}
