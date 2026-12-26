// Murmel-eigene Einstellungen (Sprachbefehle, Rückmeldung, Verknüpfungen, Lichter). Sie liegen
// getrennt von Handys Einstellungen in `murmel-settings.json` und werden über eigene Befehle
// gelesen und geschrieben (src-tauri/src/murmel_settings.rs).
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export interface ShellyDevice {
  id: string;
  name: string;
  password: string;
}

export interface KasaDevice {
  name: string;
  mac: string;
  ip: string;
}

export interface LinkEntry {
  name: string;
  target: string;
}

export type FeedbackMode = "off" | "tones" | "voice";
export type RingSound = "beep" | "voice" | "file";

export interface MurmelSettings {
  links: LinkEntry[];
  clock_app: string;
  calendar_app: string;
  calendar_shift: boolean;
  mute_listening: boolean;
  calendar_read_count: number;
  search_net: string;
  host_suffix: string;
  phone_app: string;
  shellys: ShellyDevice[];
  auto_stop: boolean;
  silence_secs: number;
  commands_enabled: boolean;
  cmd_longpress: boolean;
  cmd_keyword: boolean;
  keyword: string;
  feedback: FeedbackMode;
  vibrate: boolean;
  speech_rate: number;
  speech_pitch: number;
  speech_voice: string;
  ring_sound: RingSound;
  ring_file: string;
  ring_repeats: number;
  ring_gap_secs: number;
  key_links: LinkEntry[];
  kasas: KasaDevice[];
  kasa_auth: string;
  tapo_email: string;
  tapo_password: string;
  translate_stt_model: string;
  translate_source: string;
  translate_target: string;
  conv_lang_a: string;
  conv_lang_b: string;
  translate_speak: boolean;
  translate_force_text: boolean;
  translate_keep_loaded: boolean;
  translate_voices: { lang: string; voice: string }[];
}

export interface UseMurmelSettings {
  settings: MurmelSettings | null;
  error: string | null;
  /** Ändert Werte und speichert sofort (Schalter, Auswahl). */
  change: (patch: Partial<MurmelSettings>) => Promise<void>;
  /** Ändert Werte nur lokal (Eingabefelder, Regler beim Ziehen); danach `save`. */
  edit: (patch: Partial<MurmelSettings>) => void;
  save: () => Promise<void>;
  /** Setzt die Einstellungen von außen (z. B. nach dem Import einer Sicherung). */
  replace: (next: MurmelSettings) => void;
}

/**
 * Gespeicherte Einstellungen für die Anzeige: Rust bereinigt die Listen beim Speichern (Zeilen
 * ohne alle Pflichtfelder fallen weg). Die Listen bleiben deshalb, wie getippt, sonst verschwindet
 * eine halb ausgefüllte Zeile, sobald man das Feld verlässt.
 */
export function withTypedLists(
  saved: MurmelSettings,
  typed: MurmelSettings,
): MurmelSettings {
  return {
    ...saved,
    links: typed.links,
    key_links: typed.key_links,
    shellys: typed.shellys,
    kasas: typed.kasas,
  };
}

export function useMurmelSettings(): UseMurmelSettings {
  const [settings, setSettings] = useState<MurmelSettings | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<MurmelSettings>("get_murmel_settings")
      .then(setSettings)
      .catch((e) => setError(String(e)));
  }, []);

  const persist = useCallback(async (next: MurmelSettings) => {
    setError(null);
    try {
      const saved = await invoke<MurmelSettings>("set_murmel_settings", {
        settings: next,
      });
      setSettings(withTypedLists(saved, next));
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const change = useCallback(
    async (patch: Partial<MurmelSettings>) => {
      if (!settings) return;
      const next = { ...settings, ...patch };
      setSettings(next);
      await persist(next);
    },
    [settings, persist],
  );

  const edit = useCallback((patch: Partial<MurmelSettings>) => {
    setSettings((current) => (current ? { ...current, ...patch } : current));
  }, []);

  const save = useCallback(async () => {
    if (settings) await persist(settings);
  }, [settings, persist]);

  const replace = useCallback((next: MurmelSettings) => setSettings(next), []);

  return { settings, error, change, edit, save, replace };
}
