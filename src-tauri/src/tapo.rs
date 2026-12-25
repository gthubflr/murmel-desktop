//! Tapo-Steckdosen (P110, P115) schalten: HTTP-Verbindung zum Gerät. Das Protokoll (Handshake,
//! Verschlüsselung) steckt in `murmel-logic`. Ohne Cloud, nur im Heimnetz. E-Mail und Passwort des
//! TP-Link-Kontos kommen aus den Einstellungen; sie werden nur an die Steckdose im eigenen Netz
//! gebunden (als Hash), nie im Klartext gesendet. Gemeinsam für Windows und Android.
//! Gebaut nach der veröffentlichten Beschreibung des Protokolls, noch nicht an einem echten Gerät erprobt.

use murmel_logic::{
    tapo_match_handshake1, tapo_new_seed, tapo_parse_info, tapo_response_ok, tapo_switch_request, TapoSession, TAPO_INFO_REQUEST,
    TAPO_PORT,
};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_millis(2500);
const READ_TIMEOUT: Duration = Duration::from_millis(4000);

/// Für Tests: `MURMEL_TAPO_HOST=127.0.0.1:18080` richtet alle Verbindungen auf diesen Anschluss.
fn host_override() -> Option<(String, u16)> {
    let value = crate::selftest_log::test_env("MURMEL_TAPO_HOST")?;
    let (host, port) = value.rsplit_once(':')?;
    Some((host.to_string(), port.parse().ok()?))
}

/// Antwort auf eine HTTP-Anfrage.
struct Reply {
    status: u16,
    cookie: Option<String>,
    body: Vec<u8>,
}

/// Eine HTTP/1.1-Verbindung mit Keep-Alive (alle Schritte gehören zu einer Sitzung).
struct Http {
    stream: TcpStream,
    host: String,
    cookie: Option<String>,
}

impl Http {
    fn connect(ip: &str) -> Result<Self, String> {
        let (host, port) = host_override().unwrap_or_else(|| (ip.to_string(), TAPO_PORT));
        let address: SocketAddr =
            (host.as_str(), port).to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("keine Adresse")?;
        let stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).map_err(|e| e.to_string())?;
        let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
        let _ = stream.set_write_timeout(Some(READ_TIMEOUT));
        let _ = stream.set_nodelay(true);
        Ok(Self { stream, host: format!("{host}:{port}"), cookie: None })
    }

    fn post(&mut self, path: &str, body: &[u8]) -> Result<Reply, String> {
        let mut head = format!(
            "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: keep-alive\r\n",
            self.host,
            body.len()
        );
        if let Some(cookie) = &self.cookie {
            head.push_str(&format!("Cookie: {cookie}\r\n"));
        }
        head.push_str("\r\n");
        let mut data = head.into_bytes();
        data.extend_from_slice(body);
        self.stream.write_all(&data).map_err(|e| e.to_string())?;
        let reply = read_reply(&mut self.stream)?;
        if let Some(cookie) = &reply.cookie {
            self.cookie = Some(cookie.clone());
        }
        Ok(reply)
    }
}

fn read_reply(stream: &mut TcpStream) -> Result<Reply, String> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 2048];
    let head_end = loop {
        if let Some(i) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buffer.len() > 16 * 1024 {
            return Err("unsinnige Antwort".into());
        }
        let n = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Verbindung vom Gerät beendet".into());
        }
        buffer.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).to_string();
    let mut lines = head.lines();
    let status: u16 = lines.next().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).ok_or("keine HTTP-Antwort")?;
    let mut length = 0usize;
    let mut cookie = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap_or(0),
            // „TP_SESSIONID=abc;TIMEOUT=1440“: nur der erste Teil gehört in den Cookie-Kopf.
            "set-cookie" if cookie.is_none() => cookie = value.trim().split(';').next().map(str::to_string),
            _ => {}
        }
    }
    if length > 64 * 1024 {
        return Err("unsinnige Antwort".into());
    }
    let mut body = buffer[head_end + 4..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Antwort abgebrochen".into());
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    Ok(Reply { status, cookie, body })
}

/// Meldet sich am Gerät an. Fehlertext, wenn es kein Tapo-Gerät ist oder die Daten nicht stimmen.
fn login(ip: &str, email: &str, password: &str) -> Result<(Http, TapoSession), String> {
    let mut http = Http::connect(ip)?;
    let local = tapo_new_seed();
    let first = http.post("/app/handshake1", &local)?;
    if first.status != 200 {
        return Err(format!("kein Tapo-Gerät oder neuere Firmware (Antwort {})", first.status));
    }
    let matched = tapo_match_handshake1(&first.body, &local, email, password)
        .ok_or("TP-Link-Anmeldedaten stimmen nicht mit der Steckdose überein")?;
    let second = http.post("/app/handshake2", &matched.handshake2)?;
    if second.status != 200 {
        return Err(format!("Anmeldung abgelehnt (Antwort {})", second.status));
    }
    Ok((http, TapoSession::new(&local, &matched)))
}

fn request(http: &mut Http, session: &mut TapoSession, json: &str) -> Result<String, String> {
    let (seq, body) = session.encrypt(json.as_bytes());
    let reply = http.post(&format!("/app/request?seq={seq}"), &body)?;
    if reply.status != 200 {
        return Err(format!("Befehl abgelehnt (Antwort {})", reply.status));
    }
    let plain = session.decrypt(seq, &reply.body).ok_or("Antwort nicht lesbar")?;
    Ok(String::from_utf8_lossy(&plain).to_string())
}

/// Schaltet die Steckdose unter `ip`.
pub fn switch(ip: &str, email: &str, password: &str, on: bool) -> Result<(), String> {
    let (mut http, mut session) = login(ip, email, password)?;
    let reply = request(&mut http, &mut session, &tapo_switch_request(on))?;
    if tapo_response_ok(&reply) {
        crate::selftest_log::line(&format!("Tapo: {ip} {}", if on { "an" } else { "aus" }));
        Ok(())
    } else {
        Err("das Gerät hat den Befehl nicht angenommen".into())
    }
}

/// Prüft die Verbindung und liefert das Modell (z. B. „P110“).
pub fn probe(ip: &str, email: &str, password: &str) -> Result<String, String> {
    let (mut http, mut session) = login(ip, email, password)?;
    let reply = request(&mut http, &mut session, TAPO_INFO_REQUEST)?;
    Ok(tapo_parse_info(&reply).map(|(model, _)| model).filter(|m| !m.is_empty()).unwrap_or_else(|| "Tapo".into()))
}

/// Sind E-Mail und Passwort eingetragen?
pub fn configured(email: &str, password: &str) -> bool {
    !email.trim().is_empty() && !password.is_empty()
}
