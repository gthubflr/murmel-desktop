//! „Licht an/aus“ für Shelly-Lichter und Kasa-Steckdosen gemeinsam. Beide stehen in einer Liste
//! von Bezeichnungen, ein Sprachbefehl kann also beide treffen („alle Lichter aus“).
//! Für Windows und Android; nur das Schalten der Shellys unterscheidet sich (`shelly_switch`).

use crate::murmel_settings::MurmelSettings;
use murmel_logic::match_devices;

/// Schaltet Shellys (Kennung, Passwort) und liefert die Kennungen, die nicht erreicht wurden.
pub type ShellySwitch<'a> = &'a dyn Fn(&[(String, String)], bool) -> Result<Vec<String>, String>;

/// Befehl „Licht an/aus“: passende Lichter und Steckdosen wählen, schalten, Ergebnis beschreiben.
pub fn run(
    settings: &MurmelSettings,
    target: &str,
    on: bool,
    authorized: bool,
    shelly_switch: ShellySwitch<'_>,
) -> Result<String, String> {
    let shelly_count = settings.shellys.len();
    let mut names: Vec<String> = settings.shellys.iter().map(|d| d.name.clone()).collect();
    names.extend(settings.kasas.iter().map(|d| d.name.clone()));
    let matched = match_devices(target, &names);
    if matched.is_empty() {
        return Err(if names.is_empty() {
            "Keine Lichter eingetragen".to_string()
        } else {
            format!("Welches Licht? (gehört: {target})")
        });
    }
    let shelly_index: Vec<usize> = matched.iter().copied().filter(|&i| i < shelly_count).collect();
    let mut kasa_index: Vec<usize> =
        matched.iter().copied().filter(|&i| i >= shelly_count).map(|i| i - shelly_count).collect();
    // Steckdosen schalten oft Wichtiges: nur mit dem Autorisierungswort im selben Satz.
    let mut skipped_sockets = false;
    if !authorized && !kasa_index.is_empty() {
        if shelly_index.is_empty() {
            return Err(if settings.kasa_auth.trim().is_empty() {
                "Steckdosen: Autorisierungswort in den Einstellungen festlegen".to_string()
            } else {
                "Steckdose braucht das Autorisierungswort im selben Satz".to_string()
            });
        }
        kasa_index.clear();
        skipped_sockets = true;
    }

    let mut unreachable: Vec<String> = Vec::new();
    if !shelly_index.is_empty() {
        let devices: Vec<(String, String)> = shelly_index
            .iter()
            .map(|&i| (settings.shellys[i].id.clone(), settings.shellys[i].password.clone()))
            .collect();
        let failed = shelly_switch(&devices, on)?;
        unreachable.extend(
            shelly_index
                .iter()
                .map(|&i| &settings.shellys[i])
                .filter(|d| failed.contains(&d.id))
                .map(|d| d.name.clone()),
        );
    }
    if !kasa_index.is_empty() {
        let devices: Vec<_> = kasa_index.iter().map(|&i| settings.kasas[i].clone()).collect();
        let failed = crate::kasa::switch(&devices, on);
        unreachable.extend(failed.into_iter().map(|position| devices[position].name.clone()));
    }
    if !unreachable.is_empty() {
        return Err(format!("{} nicht erreichbar", unreachable.join(", ")));
    }
    let state = if on { "an" } else { "aus" };
    let switched = shelly_index.len() + kasa_index.len();
    let mut message = if switched == 1 {
        let name = shelly_index
            .first()
            .map(|&i| names[i].clone())
            .or_else(|| kasa_index.first().map(|&i| names[shelly_count + i].clone()))
            .unwrap_or_default();
        format!("{name} {state}")
    } else {
        format!("{switched} Lichter {state}")
    };
    if skipped_sockets {
        message.push_str(" (Steckdosen nur mit Autorisierungswort)");
    }
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::murmel_settings::{KasaDevice, ShellyDevice};

    fn settings(auth: &str) -> MurmelSettings {
        let mut s = MurmelSettings::default();
        s.shellys = vec![ShellyDevice { id: "shelly-x".into(), name: "Flur".into(), password: String::new() }];
        s.kasas = vec![KasaDevice { name: "Stehlampe".into(), mac: "AA:BB:CC:DD:EE:FF".into(), ip: "127.0.0.1".into() }];
        s.kasa_auth = auth.to_string();
        s
    }

    fn no_shelly(_: &[(String, String)], _: bool) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    #[test]
    fn a_socket_without_the_authorization_phrase_is_refused_and_not_switched() {
        let result = run(&settings("Ebene 10 Autorisation"), "Stehlampe", true, false, &no_shelly);
        assert_eq!(result, Err("Steckdose braucht das Autorisierungswort im selben Satz".to_string()));
    }

    #[test]
    fn without_a_configured_phrase_sockets_cannot_be_switched_at_all() {
        // Die Freigabe entsteht nur aus dem Satz (route); ohne eingestelltes Wort gibt es sie nie.
        let unauthorized = run(&settings(""), "Stehlampe", true, false, &no_shelly);
        assert_eq!(unauthorized, Err("Steckdosen: Autorisierungswort in den Einstellungen festlegen".to_string()));
    }

    #[test]
    fn all_lights_switch_the_shellys_but_skip_the_sockets_without_authorization() {
        let result = run(&settings("Ebene 10 Autorisation"), "alle Lichter", false, false, &no_shelly).unwrap();
        assert_eq!(result, "Flur aus (Steckdosen nur mit Autorisierungswort)");
    }
}
