//! Programme und Verknüpfungen für „öffne …“: aus eigenen Verknüpfungen und den installierten
//! Programmen das passende wählen, Windows-Einstellungsseiten benennen und den Browser für
//! „öffne URL … in Firefox“ bestimmen.

use crate::commands::{best_app_match, SettingsPage};

/// Etwas, das sich starten lässt: Anzeigename und Ziel (Pfad, `shell:AppsFolder\…`, URL).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchEntry {
    pub label: String,
    pub target: String,
}

/// Wählt zu einem gesprochenen Namen den passenden Eintrag. Eigene Verknüpfungen haben
/// Vorrang vor installierten Programmen (sonst würde „Arbeit“ ein Programm gleichen Namens treffen).
pub fn pick_launch(
    spoken: &str,
    links: &[LaunchEntry],
    apps: &[LaunchEntry],
) -> Option<LaunchEntry> {
    let pick = |entries: &[LaunchEntry]| -> Option<LaunchEntry> {
        let labels: Vec<String> = entries.iter().map(|e| e.label.clone()).collect();
        best_app_match(spoken, &labels).map(|i| entries[i].clone())
    };
    pick(links).or_else(|| pick(apps))
}

/// Liest die Ausgabe von `Get-StartApps | ConvertTo-Json`. Bei genau einem Programm liefert
/// PowerShell ein Objekt statt einer Liste. Ungültiges ergibt eine leere Liste.
pub fn parse_start_apps(json: &str) -> Vec<LaunchEntry> {
    #[derive(serde::Deserialize)]
    struct StartApp {
        #[serde(rename = "Name")]
        name: String,
        #[serde(rename = "AppID")]
        app_id: String,
    }
    let json = json.trim().trim_start_matches('\u{feff}');
    if json.is_empty() {
        return Vec::new();
    }
    let apps: Vec<StartApp> = serde_json::from_str::<Vec<StartApp>>(json)
        .or_else(|_| serde_json::from_str::<StartApp>(json).map(|one| vec![one]))
        .unwrap_or_default();
    apps.into_iter()
        .filter(|a| !a.name.trim().is_empty() && !a.app_id.trim().is_empty())
        .map(|a| LaunchEntry {
            label: a.name,
            target: format!("shell:AppsFolder\\{}", a.app_id),
        })
        .collect()
}

/// Adresse der Windows-Einstellungsseite.
pub fn settings_uri(page: SettingsPage) -> &'static str {
    match page {
        SettingsPage::General => "ms-settings:",
        SettingsPage::Wifi => "ms-settings:network-wifi",
        SettingsPage::Bluetooth => "ms-settings:bluetooth",
    }
}

/// Programmname für `ShellExecute` zu einem gesprochenen Browsernamen („edge“ -> `msedge`).
/// `None` bei unbekanntem Browser.
pub fn browser_command(spoken: &str) -> Option<&'static str> {
    const BROWSERS: &[(&str, &str)] = &[
        ("firefox", "firefox"),
        ("chrome", "chrome"),
        ("google chrome", "chrome"),
        ("edge", "msedge"),
        ("microsoft edge", "msedge"),
        ("brave", "brave"),
        ("opera", "opera"),
        ("vivaldi", "vivaldi"),
    ];
    let names: Vec<String> = BROWSERS.iter().map(|(name, _)| name.to_string()).collect();
    best_app_match(spoken, &names).map(|i| BROWSERS[i].1)
}

/// Suchadresse für einen Browser, der nicht schon läuft (Google; sonst gibt es die Suche über die
/// Adressleiste mit der eigenen Standardsuchmaschine).
pub fn search_url(query: &str) -> String {
    let mut out = String::from("https://www.google.com/search?q=");
    for byte in query.trim().bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_url_encodes_umlauts_and_specials() {
        assert_eq!(super::search_url("Wetter Berlin"), "https://www.google.com/search?q=Wetter+Berlin");
        assert_eq!(super::search_url("Äpfel & Birnen"), "https://www.google.com/search?q=%C3%84pfel+%26+Birnen");
        assert_eq!(super::search_url("  a "), "https://www.google.com/search?q=a");
    }

    use super::*;

    fn entry(label: &str, target: &str) -> LaunchEntry {
        LaunchEntry { label: label.into(), target: target.into() }
    }

    fn apps() -> Vec<LaunchEntry> {
        vec![
            entry("Rechner", "shell:AppsFolder\\calc"),
            entry("Arbeit Notizen", "shell:AppsFolder\\notes"),
            entry("Firefox", "shell:AppsFolder\\firefox"),
        ]
    }

    #[test]
    fn start_apps_json_with_several_entries() {
        let json = r#"[{"Name":"Rechner","AppID":"Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"},{"Name":"Firefox","AppID":"C:\\Firefox\\firefox.exe"}]"#;
        let apps = parse_start_apps(json);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].label, "Rechner");
        assert_eq!(
            apps[0].target,
            "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
        );
    }

    #[test]
    fn start_apps_json_with_a_single_object() {
        assert_eq!(parse_start_apps(r#"{"Name":"Rechner","AppID":"calc"}"#).len(), 1);
    }

    #[test]
    fn start_apps_json_that_is_broken_or_empty() {
        assert!(parse_start_apps("").is_empty());
        assert!(parse_start_apps("kein json").is_empty());
        assert!(parse_start_apps(r#"[{"Name":"","AppID":"x"}]"#).is_empty());
        assert_eq!(parse_start_apps("\u{feff}[{\"Name\":\"A\",\"AppID\":\"b\"}]").len(), 1);
    }

    #[test]
    fn own_links_win_over_installed_apps() {
        let links = vec![entry("Arbeit", "D:\\Arbeit.lnk")];
        let picked = pick_launch("arbeit", &links, &apps()).unwrap();
        assert_eq!(picked.target, "D:\\Arbeit.lnk");
    }

    #[test]
    fn installed_apps_are_used_without_a_link() {
        let picked = pick_launch("rechner", &[], &apps()).unwrap();
        assert_eq!(picked.label, "Rechner");
        let picked = pick_launch("firefox", &[], &apps()).unwrap();
        assert_eq!(picked.label, "Firefox");
    }

    #[test]
    fn names_may_be_approximate() {
        let links = vec![entry("Workspace Entwicklung", "D:\\dev.lnk")];
        let picked = pick_launch("workspace entwicklung", &links, &[]).unwrap();
        assert_eq!(picked.target, "D:\\dev.lnk");
        assert!(pick_launch("rechnr", &[], &apps()).is_some());
    }

    #[test]
    fn unknown_names_and_empty_input_find_nothing() {
        assert_eq!(pick_launch("tanzen", &[], &apps()), None);
        assert_eq!(pick_launch("", &[], &apps()), None);
        assert_eq!(pick_launch("rechner", &[], &[]), None);
    }

    #[test]
    fn settings_pages_have_windows_uris() {
        assert_eq!(settings_uri(SettingsPage::General), "ms-settings:");
        assert_eq!(settings_uri(SettingsPage::Wifi), "ms-settings:network-wifi");
        assert_eq!(settings_uri(SettingsPage::Bluetooth), "ms-settings:bluetooth");
    }

    #[test]
    fn browser_names_map_to_programs() {
        assert_eq!(browser_command("firefox"), Some("firefox"));
        assert_eq!(browser_command("chrome"), Some("chrome"));
        assert_eq!(browser_command("google chrome"), Some("chrome"));
        assert_eq!(browser_command("edge"), Some("msedge"));
        assert_eq!(browser_command("brave"), Some("brave"));
        assert_eq!(browser_command("netscape"), None);
    }
}
