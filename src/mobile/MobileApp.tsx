import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ModelInfo } from "@/bindings";
import { useModelStore } from "@/stores/modelStore";
import { S } from "./strings";
import { TranslationPanel } from "@/components/translate/TranslationPanel";
import { TranslatorBackup } from "@/components/translate/TranslatorBackup";
import { translateLabels } from "@/components/translate/labels";
import { COMMANDS } from "./commandsHelp";
import androidConf from "../../src-tauri/tauri.android.conf.json";

// Die Android-Version steht in tauri.android.conf.json (der Desktop hat eine eigene Version).
const APP_VERSION: string = androidConf.version;
import "./mobile.css";

/** Murmel-Logo: lila Kreis, weißes Mikrofon mit Schallwellen. */
export function Logo({ size = 40 }: { size?: number }) {
  return (
    <svg
      className="m-logo"
      width={size}
      height={size}
      viewBox="0 0 96 96"
      role="img"
      aria-label={S.appName}
    >
      <defs>
        <linearGradient id="murmel-g" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#8b5cf6" />
          <stop offset="1" stopColor="#3b1a78" />
        </linearGradient>
      </defs>
      <circle cx="48" cy="48" r="46" fill="url(#murmel-g)" />
      <rect x="39" y="22" width="18" height="34" rx="9" fill="#ede7f6" />
      <path
        d="M30 46v2a18 18 0 0 0 36 0v-2M48 66v10M38 76h20"
        fill="none"
        stroke="#ede7f6"
        strokeWidth="4.5"
        strokeLinecap="round"
      />
      <path
        d="M20 40q-4 8 0 16M12 36q-7 12 0 24M76 40q4 8 0 16M84 36q7 12 0 24"
        fill="none"
        stroke="#c9b6f5"
        strokeWidth="3.5"
        strokeLinecap="round"
        opacity="0.8"
      />
    </svg>
  );
}

const MAX_SUITABLE_MB = 1000;

function formatSize(mb: number): string {
  return mb >= 1000 ? `${(mb / 1000).toFixed(1)} ${S.gb}` : `${mb} ${S.mb}`;
}

interface SpeedResult {
  text: string;
  audio_secs: number;
  load_ms: number;
  transcribe_ms: number;
  realtime_factor: number;
  backend: string | null;
}

const speedKey = (modelId: string) => `murmel.speed.${modelId}`;

/** Letzte gemessene Wartezeit (Sekunden für 10 s Sprache) oder null. */
function loadWait10(modelId: string): number | null {
  const raw = window.localStorage.getItem(speedKey(modelId));
  const value = raw === null ? NaN : Number(raw);
  return Number.isFinite(value) ? value : null;
}

/** Woher ein Modell geladen wird, als Text für die Karte. */
function sourceLabel(model: ModelInfo): string | null {
  const source = model.source;
  if (typeof source !== "object") return null;
  if ("HuggingFace" in source) {
    return `${S.sourceHf} · ${source.HuggingFace.repo_id}`;
  }
  if ("Url" in source) {
    try {
      return `${S.sourceUrl} · ${new URL(source.Url.url).host}`;
    } catch {
      return null;
    }
  }
  return null;
}

/** Misst das Modell mit dem eingebauten Testaudio (Rust: speed_test). */
function SpeedTest({
  modelId,
  onMeasured,
}: {
  modelId: string;
  onMeasured: (wait10: number) => void;
}) {
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<SpeedResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const run = async () => {
    setRunning(true);
    setResult(null);
    setError(null);
    try {
      const r = await invoke<SpeedResult>("speed_test", { modelId });
      setResult(r);
      const wait10 = 10 / Math.max(r.realtime_factor, 0.001);
      window.localStorage.setItem(speedKey(modelId), String(wait10));
      onMeasured(wait10);
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  };

  const wait10 = result ? 10 / Math.max(result.realtime_factor, 0.001) : 0;
  return (
    <>
      <button className="m-btn ghost m-speed" disabled={running} onClick={run}>
        {running ? S.measuring : S.speedTest}
      </button>
      {error && (
        <div className="m-result bad">
          {S.speedFail}: {error}
        </div>
      )}
      {result && (
        <div className="m-result">
          <strong>
            {S.waitFor10s}: ca. {wait10.toFixed(1)} s
          </strong>
          <span>
            {result.audio_secs.toFixed(0)} s Audio in{" "}
            {(result.transcribe_ms / 1000).toFixed(1)} s · {S.factor}{" "}
            {result.realtime_factor.toFixed(2)} · {S.loadTime}{" "}
            {(result.load_ms / 1000).toFixed(1)} s
          </span>
          <em>{result.text}</em>
        </div>
      )}
    </>
  );
}

function ModelCard({ model }: { model: ModelInfo }) {
  const currentModel = useModelStore((s) => s.currentModel);
  const downloading = useModelStore((s) => !!s.downloadingModels[model.id]);
  const verifying = useModelStore((s) => !!s.verifyingModels[model.id]);
  const progress = useModelStore((s) => s.downloadProgress[model.id]);
  const { downloadModel, cancelDownload, selectModel, deleteModel } =
    useModelStore.getState();
  const [saving, setSaving] = useState(false);
  const [saveMsg, setSaveMsg] = useState<{ ok: boolean; text: string } | null>(null);

  const saveCopy = async () => {
    setSaving(true);
    setSaveMsg(null);
    try {
      await invoke("export_model", { modelId: model.id });
      setSaveMsg({ ok: true, text: S.modelSaved });
    } catch (e) {
      setSaveMsg({ ok: false, text: String(e) });
    } finally {
      setSaving(false);
    }
  };

  const [wait10, setWait10] = useState<number | null>(() =>
    loadWait10(model.id),
  );
  const source = sourceLabel(model);
  const isActive = currentModel === model.id;
  const percent = Math.max(0, Math.min(100, progress?.percentage ?? 0));
  const languages = model.supported_languages ?? [];
  const hasGerman = languages.includes("de");

  return (
    <div className={`m-card${isActive ? " is-active" : ""}`}>
      <div className="m-card-top">
        <h3>{model.name}</h3>
        <span className="m-size">{formatSize(model.size_mb)}</span>
      </div>
      {model.description && <p className="m-desc">{model.description}</p>}
      <div className="m-chips">
        {isActive && <span className="m-chip rec">{S.active}</span>}
        {hasGerman && <span className="m-chip de">{S.german}</span>}
        {wait10 !== null && model.is_downloaded && (
          <span className="m-chip rec">
            {S.measured} {wait10.toFixed(1)} s / 10 s
          </span>
        )}
        {languages.length > 1 && !hasGerman && (
          <span className="m-chip">{languages.length} Sprachen</span>
        )}
      </div>

      {source && <p className="m-source">{source}</p>}

      {(downloading || verifying) && (
        <>
          <div className="m-progress">
            <i style={{ width: `${verifying ? 100 : percent}%` }} />
          </div>
          <div className="m-progress-text">
            {verifying ? S.verifying : `${S.downloading} ${Math.round(percent)} %`}
          </div>
        </>
      )}

      <div className="m-actions">
        {downloading && (
          <button
            className="m-btn ghost"
            onClick={() => void cancelDownload(model.id)}
          >
            {S.cancel}
          </button>
        )}
        {!downloading && !verifying && !model.is_downloaded && (
          <button
            className="m-btn primary"
            onClick={() => void downloadModel(model.id)}
          >
            {S.download}
          </button>
        )}
        {!downloading && !verifying && model.is_downloaded && !isActive && (
          <button
            className="m-btn primary"
            onClick={() => void selectModel(model.id)}
          >
            {S.select}
          </button>
        )}
        {!downloading && !verifying && model.is_downloaded && (
          <button
            className="m-btn ghost"
            disabled={saving}
            onClick={() => void saveCopy()}
          >
            {saving ? S.modelSaving : S.modelSave}
          </button>
        )}
        {!downloading && !verifying && model.is_downloaded && (
          <button
            className="m-btn danger"
            onClick={() => {
              if (window.confirm(S.deleteConfirm)) void deleteModel(model.id);
            }}
          >
            {S.delete}
          </button>
        )}
      </div>
      {saveMsg && (
        <div className={`m-result${saveMsg.ok ? "" : " bad"}`}>{saveMsg.text}</div>
      )}
      {model.is_downloaded && !downloading && !verifying && (
        <SpeedTest modelId={model.id} onMeasured={setWait10} />
      )}
    </div>
  );
}

function ModelsTab() {
  const models = useModelStore((s) => s.models);
  const loading = useModelStore((s) => s.loading);
  const currentModel = useModelStore((s) => s.currentModel);
  const [showAll, setShowAll] = useState(false);
  const [query, setQuery] = useState("");
  const [importing, setImporting] = useState(false);
  const [importMsg, setImportMsg] = useState<{ ok: boolean; text: string } | null>(
    null,
  );

  const importModel = async () => {
    setImporting(true);
    setImportMsg(null);
    try {
      const text = await invoke<string>("import_model");
      setImportMsg({ ok: true, text });
    } catch (e) {
      setImportMsg({ ok: false, text: String(e) });
    } finally {
      setImporting(false);
    }
  };

  const active = models.find((m) => m.id === currentModel);
  const searching = query.trim().length > 0;

  const list = useMemo(() => {
    // Suche: über alle Modelle, nach Name, Beschreibung und Sprachen (auch "deutsch").
    if (searching) {
      const words = query.toLowerCase().split(/\s+/).filter(Boolean);
      return models
        .filter((m) => {
          const langs = m.supported_languages ?? [];
          const haystack = `${m.name} ${m.description} ${langs.join(" ")} ${
            langs.includes("de") ? "deutsch german" : ""
          }`.toLowerCase();
          return words.every((w) => haystack.includes(w));
        })
        .sort((a, b) => a.size_mb - b.size_mb);
    }
    // Alte Handy-Einträge (feste URL, z. B. "Whisper Small 465 MB") doppeln die
    // neuen Katalog-Modelle; nur zeigen, wenn sie schon installiert sind.
    const isLegacy = (m: ModelInfo) =>
      typeof m.source === "object" && "Url" in m.source;
    const visible = models.filter(
      (m) =>
        (!isLegacy(m) || m.is_downloaded || m.is_downloading) &&
        (showAll ||
          m.is_downloaded ||
          m.is_downloading ||
          m.size_mb <= MAX_SUITABLE_MB),
    );
    // Installierte zuerst, dann Modelle mit Deutsch, dann klein vor groß.
    // (Handys "Empfohlen" gilt für Desktop-Rechner, nicht für dieses Handy.)
    const german = (m: ModelInfo) =>
      Number((m.supported_languages ?? []).includes("de"));
    return [...visible].sort(
      (a, b) =>
        Number(b.is_downloaded) - Number(a.is_downloaded) ||
        german(b) - german(a) ||
        a.size_mb - b.size_mb,
    );
  }, [models, showAll, query, searching]);

  return (
    <>
      <div className="m-active">
        <small>{S.activeModel}</small>
        <strong>{active ? active.name : S.noModelSelected}</strong>
        {!active && <p>{S.chooseModelHint}</p>}
      </div>
      <input
        className="m-search"
        type="search"
        placeholder={S.searchPlaceholder}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
      />
      <p className="m-note">
        {searching ? S.searchAllNote : showAll ? S.allNote : S.suitableNote}
      </p>
      {loading && models.length === 0 && <p className="m-note">{S.loading}</p>}
      {searching && list.length === 0 && <p className="m-note">{S.noResults}</p>}
      {list.map((m) => (
        <ModelCard key={m.id} model={m} />
      ))}
      {!searching && (
        <button
          className="m-btn ghost m-toggle"
          onClick={() => setShowAll((v) => !v)}
        >
          {showAll ? S.showSuitable : S.showAll}
        </button>
      )}
      <div className="m-card">
        <h3>{S.modelImportTitle}</h3>
        <p className="m-note">{S.modelImportHint}</p>
        <button
          className="m-btn ghost"
          disabled={importing}
          onClick={() => void importModel()}
        >
          {importing ? S.modelImporting : S.modelImport}
        </button>
        {importMsg && (
          <div className={`m-result${importMsg.ok ? "" : " bad"}`}>{importMsg.text}</div>
        )}
      </div>
    </>
  );
}

interface ShellyDevice {
  id: string;
  name: string;
  password: string;
}

interface KasaDevice {
  name: string;
  mac: string;
  ip: string;
}

interface MurmelSettings {
  clock_app: string;
  calendar_app: string;
  calendar_shift: boolean;
  mute_listening: boolean;
  calendar_read_count: number;
  search_net: string;
  host_suffix: string;
  phone_app: string;
  shellys: ShellyDevice[];
  kasas: KasaDevice[];
  kasa_auth: string;
  tapo_email: string;
  tapo_password: string;
  auto_stop: boolean;
  silence_secs: number;
  commands_enabled: boolean;
  cmd_longpress: boolean;
  cmd_keyword: boolean;
  keyword: string;
  feedback: "off" | "tones" | "voice";
  vibrate: boolean;
  speech_rate: number;
  speech_pitch: number;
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

function SettingsTab() {
  const [settings, setSettings] = useState<MurmelSettings | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<MurmelSettings>("get_murmel_settings")
      .then(setSettings)
      .catch((e) => setError(String(e)));
  }, []);

  // Suche: blendet alle Karten aus, in deren Text der Suchbegriff nicht vorkommt.
  const [filter, setFilter] = useState("");
  const [report, setReport] = useState<string[] | null>(null);
  const [checking, setChecking] = useState(false);
  const checkDevices = async () => {
    setChecking(true);
    setReport(null);
    try {
      setReport(await invoke<string[]>("check_devices"));
    } catch (e) {
      setReport([String(e)]);
    } finally {
      setChecking(false);
    }
  };
  const listRef = useRef<HTMLDivElement>(null);
  const [noMatch, setNoMatch] = useState(false);
  useEffect(() => {
    const root = listRef.current;
    if (!root) return;
    const needle = filter.trim().toLowerCase();
    let shown = 0;
    const cards = Array.from(root.querySelectorAll<HTMLElement>(":scope > .m-card"));
    for (const card of cards) {
      const hit = !needle || (card.textContent ?? "").toLowerCase().includes(needle);
      card.style.display = hit ? "" : "none";
      if (hit) shown += 1;
    }
    setNoMatch(needle !== "" && shown === 0);
  });

  const [backupPw, setBackupPw] = useState("");
  const [backupPw2, setBackupPw2] = useState("");
  const [backupBusy, setBackupBusy] = useState(false);
  const [backupMsg, setBackupMsg] = useState<{ ok: boolean; text: string } | null>(
    null,
  );

  const exportBackup = async () => {
    if (backupPw !== backupPw2) {
      setBackupMsg({ ok: false, text: S.backupMismatch });
      return;
    }
    setBackupBusy(true);
    setBackupMsg(null);
    try {
      await invoke("export_backup", { password: backupPw });
      setBackupMsg({ ok: true, text: S.backupSaved });
    } catch (e) {
      setBackupMsg({ ok: false, text: String(e) });
    } finally {
      setBackupBusy(false);
    }
  };

  const importBackup = async () => {
    setBackupBusy(true);
    setBackupMsg(null);
    try {
      const result = await invoke<{ settings: MurmelSettings; note: string | null }>(
        "import_backup",
        { password: backupPw },
      );
      setSettings(result.settings);
      setBackupMsg({
        ok: true,
        text: result.note ? `${S.backupLoaded}. ${result.note}` : S.backupLoaded,
      });
    } catch (e) {
      setBackupMsg({ ok: false, text: String(e) });
    } finally {
      setBackupBusy(false);
    }
  };

  const [calendarApps, setCalendarApps] = useState<[string, string][]>([]);
  const [phoneApps, setPhoneApps] = useState<[string, string][]>([]);
  useEffect(() => {
    invoke<[string, string][]>("android_intent_apps", { kind: "calendar" })
      .then(setCalendarApps)
      .catch(() => undefined);
    invoke<[string, string][]>("android_intent_apps", { kind: "phone" })
      .then(setPhoneApps)
      .catch(() => undefined);
  }, []);
  const [clockApps, setClockApps] = useState<[string, string][]>([]);
  useEffect(() => {
    invoke<[string, string][]>("android_clock_apps")
      .then(setClockApps)
      .catch(() => undefined);
  }, []);

  const save = async (next: MurmelSettings) => {
    setSettings(next);
    setError(null);
    try {
      const saved = await invoke<MurmelSettings>("set_murmel_settings", {
        settings: next,
      });
      // Die Geräteliste bleibt wie getippt, damit halb ausgefüllte Zeilen nicht verschwinden.
      setSettings({
        ...saved,
        shellys: next.shellys,
        kasas: next.kasas,
        kasa_auth: next.kasa_auth,
        tapo_email: next.tapo_email,
        tapo_password: next.tapo_password,
      });
    } catch (e) {
      setError(`${S.saveFailed}: ${String(e)}`);
    }
  };

  if (!settings) return error ? <div className="m-result bad">{error}</div> : null;

  return (
    <>
      <input
        className="m-search"
        type="search"
        placeholder={S.settingsSearchPlaceholder}
        value={filter}
        onChange={(e) => setFilter(e.target.value)}
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
      />
      {noMatch && <p className="m-note">{S.settingsNoMatch}</p>}
      <div ref={listRef}>
      <div className="m-card">
        <h3>{S.modeTitle}</h3>
        <label className={`m-choice${!settings.auto_stop ? " on" : ""}`}>
          <input
            type="radio"
            name="mode"
            checked={!settings.auto_stop}
            onChange={() => void save({ ...settings, auto_stop: false })}
          />
          <span>
            <strong>{S.modeManual}</strong>
            <small>{S.modeManualHint}</small>
          </span>
        </label>
        <label className={`m-choice${settings.auto_stop ? " on" : ""}`}>
          <input
            type="radio"
            name="mode"
            checked={settings.auto_stop}
            onChange={() => void save({ ...settings, auto_stop: true })}
          />
          <span>
            <strong>{S.modeAuto}</strong>
            <small>{S.modeAutoHint}</small>
          </span>
        </label>
      </div>

      {settings.auto_stop && (
        <div className="m-card">
          <h3>
            {S.silenceLabel}: {settings.silence_secs.toFixed(1)} {S.seconds}
          </h3>
          <input
            className="m-range"
            type="range"
            min={0.5}
            max={10}
            step={0.5}
            value={settings.silence_secs}
            onChange={(e) =>
              setSettings({ ...settings, silence_secs: Number(e.target.value) })
            }
            onPointerUp={() => void save(settings)}
            onKeyUp={() => void save(settings)}
          />
          <p className="m-note">{S.silenceHint}</p>
        </div>
      )}
      <div className="m-card">
        <h3>{S.muteTitle}</h3>
        <label className="m-choice">
          <input
            type="checkbox"
            checked={settings.mute_listening}
            onChange={(e) => void save({ ...settings, mute_listening: e.target.checked })}
          />
          <span>
            <strong>{S.muteListening}</strong>
            <small>{S.muteListeningHint}</small>
          </span>
        </label>
      </div>
      <div className="m-card">
        <h3>{S.cmdTitle}</h3>
        <label className="m-choice">
          <input
            type="checkbox"
            checked={settings.commands_enabled}
            onChange={(e) =>
              void save({ ...settings, commands_enabled: e.target.checked })
            }
          />
          <span>
            <strong>{S.cmdEnable}</strong>
            <small>{S.cmdEnableHint}</small>
          </span>
        </label>
        {settings.commands_enabled && (
          <>
            <label className="m-choice">
              <input
                type="checkbox"
                checked={settings.cmd_longpress}
                onChange={(e) =>
                  void save({ ...settings, cmd_longpress: e.target.checked })
                }
              />
              <span>
                <strong>{S.cmdLongpress}</strong>
                <small>{S.cmdLongpressHint}</small>
              </span>
            </label>
            <label className="m-choice">
              <input
                type="checkbox"
                checked={settings.cmd_keyword}
                onChange={(e) =>
                  void save({ ...settings, cmd_keyword: e.target.checked })
                }
              />
              <span>
                <strong>{S.cmdKeyword}</strong>
                <small>{S.cmdKeywordHint}</small>
              </span>
            </label>
            {settings.cmd_keyword && (
              <input
                className="m-search"
                type="text"
                aria-label={S.cmdKeywordLabel}
                placeholder={S.cmdKeywordLabel}
                value={settings.keyword}
                onChange={(e) =>
                  setSettings({ ...settings, keyword: e.target.value })
                }
                onBlur={() => void save(settings)}
              />
            )}
            <p className="m-note">{S.cmdExamples}</p>
          </>
        )}
      </div>

      {settings.commands_enabled && (
        <div className="m-card">
          <h3>{S.clockTitle}</h3>
          <p className="m-note">{S.clockHint}</p>
          {[
            { pkg: "", name: S.clockAuto },
            ...clockApps.map(([name, pkg]) => ({ pkg, name })),
          ].map((option) => (
            <label
              key={option.pkg || "auto"}
              className={`m-choice${settings.clock_app === option.pkg ? " on" : ""}`}
            >
              <input
                type="radio"
                name="clock"
                checked={settings.clock_app === option.pkg}
                onChange={() => void save({ ...settings, clock_app: option.pkg })}
              />
              <span>
                <strong>{option.name}</strong>
              </span>
            </label>
          ))}
        </div>
      )}

      {settings.commands_enabled && (
        <div className="m-card">
          <h3>{S.calendarAppTitle}</h3>
          <p className="m-note">{S.calendarAppHint}</p>
          {[
            { pkg: "", name: S.appDefault },
            ...calendarApps.map(([name, pkg]) => ({ pkg, name })),
          ].map((option) => (
            <label
              key={option.pkg || "auto"}
              className={`m-choice${settings.calendar_app === option.pkg ? " on" : ""}`}
            >
              <input
                type="radio"
                name="calendar"
                checked={settings.calendar_app === option.pkg}
                onChange={() => void save({ ...settings, calendar_app: option.pkg })}
              />
              <span>
                <strong>{option.name}</strong>
              </span>
            </label>
          ))}
          <label className="m-choice">
            <input
              type="checkbox"
              checked={settings.calendar_shift}
              onChange={(e) =>
                void save({ ...settings, calendar_shift: e.target.checked })
              }
            />
            <span>
              <strong>{S.calendarShift}</strong>
              <small>{S.calendarShiftHint}</small>
            </span>
          </label>
          <input
            className="m-search"
            type="number"
            min={0}
            max={50}
            inputMode="numeric"
            placeholder={S.calendarReadCount}
            aria-label={S.calendarReadCount}
            value={settings.calendar_read_count}
            onChange={(e) =>
              setSettings({
                ...settings,
                calendar_read_count: Math.max(0, Math.min(50, Number(e.target.value) || 0)),
              })
            }
            onBlur={() => void save(settings)}
          />
          <p className="m-note">{S.calendarReadCountHint}</p>
        </div>
      )}

      {settings.commands_enabled && (
        <div className="m-card">
          <h3>{S.phoneAppTitle}</h3>
          <p className="m-note">{S.phoneAppHint}</p>
          {[
            { pkg: "", name: S.appDefault },
            ...phoneApps.map(([name, pkg]) => ({ pkg, name })),
          ].map((option) => (
            <label
              key={option.pkg || "auto"}
              className={`m-choice${settings.phone_app === option.pkg ? " on" : ""}`}
            >
              <input
                type="radio"
                name="phone"
                checked={settings.phone_app === option.pkg}
                onChange={() => void save({ ...settings, phone_app: option.pkg })}
              />
              <span>
                <strong>{option.name}</strong>
              </span>
            </label>
          ))}
        </div>
      )}

      {settings.commands_enabled && (
        <div className="m-card">
          <h3>{S.shellyTitle}</h3>
          <p className="m-note">{S.shellyHint}</p>
          {settings.shellys.map((d, i) => {
            const update = (patch: Partial<ShellyDevice>) =>
              setSettings({
                ...settings,
                shellys: settings.shellys.map((x, j) =>
                  j === i ? { ...x, ...patch } : x,
                ),
              });
            return (
              <div className="m-device" key={i}>
                <input
                  className="m-search"
                  type="text"
                  placeholder={S.shellyName}
                  aria-label={S.shellyName}
                  value={d.name}
                  onChange={(e) => update({ name: e.target.value })}
                  onBlur={() => void save(settings)}
                />
                <input
                  className="m-search"
                  type="text"
                  placeholder={S.shellyId}
                  aria-label={S.shellyId}
                  autoCapitalize="none"
                  value={d.id}
                  onChange={(e) => update({ id: e.target.value })}
                  onBlur={() => void save(settings)}
                />
                <input
                  className="m-search"
                  type="password"
                  placeholder={S.shellyPassword}
                  aria-label={S.shellyPassword}
                  value={d.password}
                  onChange={(e) => update({ password: e.target.value })}
                  onBlur={() => void save(settings)}
                />
                <button
                  className="m-btn ghost"
                  onClick={() =>
                    void save({
                      ...settings,
                      shellys: settings.shellys.filter((_, j) => j !== i),
                    })
                  }
                >
                  {S.shellyRemove}
                </button>
              </div>
            );
          })}
          <button
            className="m-btn ghost"
            onClick={() =>
              setSettings({
                ...settings,
                shellys: [...settings.shellys, { id: "", name: "", password: "" }],
              })
            }
          >
            {S.shellyAdd}
          </button>
          <p className="m-note">{S.shellyPasswordNote}</p>
        </div>
      )}

      {settings.commands_enabled && (
        <div className="m-card">
          <h3>{S.kasaTitle}</h3>
          <p className="m-note">{S.kasaHint}</p>
          {settings.kasas.map((d, i) => {
            const update = (patch: Partial<KasaDevice>) =>
              setSettings({
                ...settings,
                kasas: settings.kasas.map((x, j) => (j === i ? { ...x, ...patch } : x)),
              });
            return (
              <div className="m-device" key={i}>
                <input
                  className="m-search"
                  type="text"
                  placeholder={S.kasaName}
                  aria-label={S.kasaName}
                  value={d.name}
                  onChange={(e) => update({ name: e.target.value })}
                  onBlur={() => void save(settings)}
                />
                <input
                  className="m-search"
                  type="text"
                  placeholder={S.kasaMac}
                  aria-label={S.kasaMac}
                  autoCapitalize="none"
                  value={d.mac}
                  onChange={(e) => update({ mac: e.target.value })}
                  onBlur={() => void save(settings)}
                />
                <input
                  className="m-search"
                  type="text"
                  inputMode="decimal"
                  placeholder={S.kasaIp}
                  aria-label={S.kasaIp}
                  value={d.ip}
                  onChange={(e) => update({ ip: e.target.value })}
                  onBlur={() => void save(settings)}
                />
                <button
                  className="m-btn ghost"
                  onClick={() =>
                    void save({
                      ...settings,
                      kasas: settings.kasas.filter((_, j) => j !== i),
                    })
                  }
                >
                  {S.shellyRemove}
                </button>
              </div>
            );
          })}
          <button
            className="m-btn ghost"
            onClick={() =>
              setSettings({
                ...settings,
                kasas: [...settings.kasas, { name: "", mac: "", ip: "" }],
              })
            }
          >
            {S.kasaAdd}
          </button>
          <input
            className="m-search"
            type="text"
            placeholder={S.kasaAuth}
            aria-label={S.kasaAuth}
            value={settings.kasa_auth}
            onChange={(e) => setSettings({ ...settings, kasa_auth: e.target.value })}
            onBlur={() => void save(settings)}
          />
          <p className="m-note">{S.kasaAuthHint}</p>
          <input
            className="m-search"
            type="text"
            autoComplete="off"
            placeholder={S.tapoEmail}
            aria-label={S.tapoEmail}
            value={settings.tapo_email}
            onChange={(e) => setSettings({ ...settings, tapo_email: e.target.value })}
            onBlur={() => void save(settings)}
          />
          <input
            className="m-search"
            type="password"
            autoComplete="off"
            placeholder={S.tapoPassword}
            aria-label={S.tapoPassword}
            value={settings.tapo_password}
            onChange={(e) => setSettings({ ...settings, tapo_password: e.target.value })}
            onBlur={() => void save(settings)}
          />
          <p className="m-note">{S.tapoHint}</p>
          <p className="m-note">{S.kasaNote}</p>
        </div>
      )}

      {settings.commands_enabled && (
        <div className="m-card">
          <h3>{S.searchNetTitle}</h3>
          <input
            className="m-search"
            type="text"
            placeholder={S.searchNet}
            aria-label={S.searchNet}
            inputMode="decimal"
            autoCapitalize="none"
            value={settings.search_net}
            onChange={(e) => setSettings({ ...settings, search_net: e.target.value })}
            onBlur={() => void save(settings)}
          />
          <p className="m-note">{S.searchNetHint}</p>
          <input
            className="m-search"
            type="text"
            placeholder={S.hostSuffix}
            aria-label={S.hostSuffix}
            autoCapitalize="none"
            value={settings.host_suffix}
            onChange={(e) => setSettings({ ...settings, host_suffix: e.target.value })}
            onBlur={() => void save(settings)}
          />
          <p className="m-note">{S.hostSuffixHint}</p>
          <button className="m-btn" disabled={checking} onClick={() => void checkDevices()}>
            {checking ? S.checkRunning : S.checkDevices}
          </button>
          {report && (
            <pre className="m-note" style={{ whiteSpace: "pre-wrap" }}>
              {report.join("\n")}
            </pre>
          )}
        </div>
      )}

      {settings.commands_enabled && (
        <div className="m-card">
          <h3>{S.fbTitle}</h3>
          {(
            [
              ["off", S.fbOff],
              ["tones", S.fbTones],
              ["voice", S.fbVoice],
            ] as const
          ).map(([value, label]) => (
            <label
              key={value}
              className={`m-choice${settings.feedback === value ? " on" : ""}`}
            >
              <input
                type="radio"
                name="feedback"
                checked={settings.feedback === value}
                onChange={() => void save({ ...settings, feedback: value })}
              />
              <span>
                <strong>{label}</strong>
              </span>
            </label>
          ))}
          <label className="m-choice">
            <input
              type="checkbox"
              checked={settings.vibrate}
              onChange={(e) =>
                void save({ ...settings, vibrate: e.target.checked })
              }
            />
            <span>
              <strong>{S.fbVibrate}</strong>
            </span>
          </label>
          {settings.feedback === "voice" && (
            <>
              <h3>
                {S.fbRate}: {settings.speech_rate.toFixed(1)}
              </h3>
              <input
                className="m-range"
                type="range"
                min={0.5}
                max={2}
                step={0.1}
                value={settings.speech_rate}
                onChange={(e) =>
                  setSettings({ ...settings, speech_rate: Number(e.target.value) })
                }
                onPointerUp={() => void save(settings)}
                onKeyUp={() => void save(settings)}
              />
              <h3>
                {S.fbPitch}: {settings.speech_pitch.toFixed(1)}
              </h3>
              <input
                className="m-range"
                type="range"
                min={0.5}
                max={2}
                step={0.1}
                value={settings.speech_pitch}
                onChange={(e) =>
                  setSettings({ ...settings, speech_pitch: Number(e.target.value) })
                }
                onPointerUp={() => void save(settings)}
                onKeyUp={() => void save(settings)}
              />
            </>
          )}
          <p className="m-note">{S.fbBubbleNote}</p>
          {(
            [
              ["ok", S.fbTestOk],
              ["repeat", S.fbTestRepeat],
              ["fail", S.fbTestFail],
            ] as const
          ).map(([kind, label]) => (
            <button
              key={kind}
              className="m-btn ghost"
              onClick={() => void invoke("android_feedback_test", { kind })}
            >
              {label}
            </button>
          ))}
        </div>
      )}
      <div className="m-card">
        <h3>{S.backupTitle}</h3>
        <p className="m-note">{S.backupHint}</p>
        <input
          className="m-search"
          type="password"
          placeholder={S.backupPassword}
          aria-label={S.backupPassword}
          value={backupPw}
          onChange={(e) => setBackupPw(e.target.value)}
        />
        <input
          className="m-search"
          type="password"
          placeholder={S.backupPasswordAgain}
          aria-label={S.backupPasswordAgain}
          value={backupPw2}
          onChange={(e) => setBackupPw2(e.target.value)}
        />
        <button
          className="m-btn ghost"
          disabled={backupBusy}
          onClick={() => void exportBackup()}
        >
          {S.backupExport}
        </button>
        <button
          className="m-btn ghost"
          disabled={backupBusy}
          onClick={() => void importBackup()}
        >
          {S.backupImport}
        </button>
        {backupMsg && (
          <div className={`m-result${backupMsg.ok ? "" : " bad"}`}>
            {backupMsg.text}
          </div>
        )}
      </div>
      <div className="m-card">
        <TranslatorBackup language="de" />
      </div>
      <SingleModelBackupCard />
      </div>
      {error && <div className="m-result bad">{error}</div>}
    </>
  );
}

function SingleModelBackupCard() {
  const L = translateLabels("de");
  const models = useModelStore((s) => s.models);
  const downloaded = useMemo(
    () => models.filter((m) => m.is_downloaded).sort((a, b) => a.name.localeCompare(b.name)),
    [models],
  );
  const [modelId, setModelId] = useState("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);

  const selected = downloaded.some((m) => m.id === modelId)
    ? modelId
    : (downloaded[0]?.id ?? "");

  const saveOne = async () => {
    if (!selected) return;
    setBusy(true);
    setMsg(null);
    try {
      await invoke("export_model", { modelId: selected });
      setMsg({ ok: true, text: L.backupSingleSaved });
    } catch (e) {
      setMsg({ ok: false, text: String(e) });
    } finally {
      setBusy(false);
    }
  };

  const importOne = async () => {
    setBusy(true);
    setMsg(null);
    try {
      const text = await invoke<string>("import_model");
      await useModelStore.getState().loadModels();
      setMsg({ ok: true, text });
    } catch (e) {
      setMsg({ ok: false, text: String(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="m-card">
      <h3>{L.backupSingleTitle}</h3>
      <p className="m-note">{L.backupSingleHint}</p>
      {downloaded.length > 0 && (
        <>
          <select
            className="m-search"
            value={selected}
            onChange={(e) => setModelId(e.target.value)}
          >
            {downloaded.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name}
              </option>
            ))}
          </select>
          <button
            className="m-btn ghost"
            disabled={busy || !selected}
            onClick={() => void saveOne()}
          >
            {L.backupSingleSave}
          </button>
        </>
      )}
      <button
        className="m-btn ghost"
        disabled={busy}
        onClick={() => void importOne()}
      >
        {L.backupSingleImport}
      </button>
      {msg && (
        <div className={`m-result${msg.ok ? "" : " bad"}`}>{msg.text}</div>
      )}
    </div>
  );
}

interface AndroidStatus {
  microphone: boolean;
  notifications: boolean;
  overlay: boolean;
  accessibility: boolean;
  battery: boolean;
  media_access?: boolean;
  calls?: boolean;
  calendar?: boolean;
  running: boolean;
  last_insert?: string | null;
}

const OVERLAY_WANTED = "murmel.overlay";

function StepRow({
  title,
  hint,
  ok,
  kind,
  optional,
  onRequest,
}: {
  title: string;
  hint: string;
  ok: boolean;
  kind: string;
  optional?: boolean;
  onRequest: (kind: string) => void;
}) {
  return (
    <div className={`m-step${ok ? " ok" : ""}`}>
      <div className="m-step-text">
        <strong>
          {title}
          {optional && !ok && <span className="m-chip rec">{S.optional}</span>}
        </strong>
        <small>{hint}</small>
      </div>
      {ok ? (
        <span className="m-chip de">{S.done}</span>
      ) : (
        <button className="m-btn primary m-step-btn" onClick={() => onRequest(kind)}>
          {kind === "accessibility" || kind === "overlay" || kind === "battery" || kind === "media_access"
            ? S.openSettings
            : S.allow}
        </button>
      )}
    </div>
  );
}

function StartTab() {
  const [status, setStatus] = useState<AndroidStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const currentModel = useModelStore((s) => s.currentModel);

  const refresh = async () => {
    try {
      setStatus(await invoke<AndroidStatus>("android_status"));
    } catch (e) {
      setError(String(e));
    }
  };

  // Der Status ändert sich in den Android-Einstellungen; deshalb regelmäßig prüfen.
  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), 1500);
    return () => window.clearInterval(timer);
  }, []);

  const request = async (kind: string) => {
    try {
      await invoke("android_request", { kind });
    } catch (e) {
      setError(String(e));
    }
    void refresh();
  };

  const setOverlay = async (enabled: boolean) => {
    setError(null);
    try {
      await invoke("android_overlay", { enabled });
      window.localStorage.setItem(OVERLAY_WANTED, enabled ? "1" : "0");
    } catch (e) {
      setError(String(e));
    }
    void refresh();
  };

  const ready = !!status && status.microphone && status.overlay;

  return (
    <>
      <div className="m-card">
        <h3>{S.startTitle}</h3>
        <p className="m-desc">{S.startHow}</p>
        {!currentModel && <p className="m-warn">{S.noModelWarning}</p>}
        {status?.running ? (
          <>
            <p className="m-ok">{S.buttonRunning}</p>
            <button className="m-btn ghost" onClick={() => void setOverlay(false)}>
              {S.buttonOff}
            </button>
          </>
        ) : (
          <>
            <button
              className="m-btn primary"
              disabled={!ready}
              onClick={() => void setOverlay(true)}
            >
              {S.buttonOn}
            </button>
            {!ready && <p className="m-note">{S.buttonNeedsSetup}</p>}
          </>
        )}
        {status?.last_insert && (
          <p className="m-note">
            {S.lastInsert}: {status.last_insert}
          </p>
        )}
        {error && <div className="m-result bad">{error}</div>}
      </div>

      {status && (
        <div className="m-card">
          <h3>{S.stepsTitle}</h3>
          <StepRow
            title={S.permMicrophone}
            hint={S.permMicrophoneHint}
            ok={status.microphone}
            kind="microphone"
            onRequest={request}
          />
          <StepRow
            title={S.permOverlay}
            hint={S.permOverlayHint}
            ok={status.overlay}
            kind="overlay"
            onRequest={request}
          />
          <StepRow
            title={S.permAccessibility}
            hint={S.permAccessibilityHint}
            ok={status.accessibility}
            kind="accessibility"
            onRequest={request}
          />
          <StepRow
            title={S.permNotifications}
            hint={S.permNotificationsHint}
            ok={status.notifications}
            kind="notifications"
            onRequest={request}
          />
          <StepRow
            title={S.permCalls}
            hint={S.permCallsHint}
            ok={!!status.calls}
            kind="calls"
            optional
            onRequest={request}
          />
          <StepRow
            title={S.permCalendar}
            hint={S.permCalendarHint}
            ok={!!status.calendar}
            kind="calendar"
            optional
            onRequest={request}
          />
          <StepRow
            title={S.permMediaAccess}
            hint={S.permMediaAccessHint}
            ok={!!status.media_access}
            kind="media_access"
            optional
            onRequest={request}
          />
          <StepRow
            title={S.permBattery}
            hint={S.permBatteryHint}
            ok={status.battery}
            kind="battery"
            optional
            onRequest={request}
          />
        </div>
      )}
    </>
  );
}

function InfoTab() {
  const [filter, setFilter] = useState("");
  const needle = filter.trim().toLowerCase();
  const matches = (...texts: string[]) =>
    !needle || texts.some((t) => t.toLowerCase().includes(needle));

  const infoCards = [
    [S.infoTitle, [S.infoText, S.infoNext]],
    [S.infoSourcesTitle, [S.infoSources]],
    [S.infoStorageTitle, [S.infoStorage]],
    [S.infoPrivacyTitle, [S.infoPrivacy]],
  ] as const;
  const shownCards = infoCards.filter(([title, texts]) =>
    matches(title, ...texts),
  );
  const shownCommands = COMMANDS.filter((c) =>
    matches(c.group, c.what, ...c.say),
  );

  return (
    <div className="m-info">
      <div className="m-card">
        <strong>
          {S.appName} {S.versionLabel} {APP_VERSION}
        </strong>
      </div>
      <input
        className="m-search"
        type="text"
        placeholder={S.infoFilter}
        aria-label={S.infoFilter}
        value={filter}
        onChange={(e) => setFilter(e.target.value)}
      />
      {shownCards.map(([title, texts]) => (
        <div className="m-card" key={title}>
          <h3>{title}</h3>
          {texts.map((t) => (
            <p key={t}>{t}</p>
          ))}
        </div>
      ))}
      {shownCommands.length > 0 && (
        <div className="m-card">
          <h3>{S.cmdListTitle}</h3>
          <p>{S.cmdListIntro}</p>
          {shownCommands.map((c) => (
            <p key={c.say[0]}>
              <strong>{c.say.map((s) => `„${s}“`).join(", ")}</strong>
              <br />
              {c.group}: {c.what}
            </p>
          ))}
        </div>
      )}
      {shownCards.length === 0 && shownCommands.length === 0 && (
        <p className="m-note">{S.noResults}</p>
      )}
    </div>
  );
}

type Tab = "start" | "models" | "translate" | "settings" | "info";

export default function MobileApp() {
  const [tab, setTab] = useState<Tab>("start");

  // Der Knopf soll nach dem Öffnen der App wieder da sein, wenn er an war.
  useEffect(() => {
    if (window.localStorage.getItem(OVERLAY_WANTED) !== "1") return;
    invoke<AndroidStatus>("android_status")
      .then((s) => {
        if (s.microphone && s.overlay && !s.running) {
          return invoke("android_overlay", { enabled: true });
        }
      })
      .catch(() => undefined);
  }, []);

  const tabs: [Tab, string][] = [
    ["start", S.tabStart],
    ["models", S.tabModels],
    ["translate", S.tabTranslate],
    ["settings", S.tabSettings],
    ["info", S.tabInfo],
  ];
  return (
    <div className="m-app">
      <header className="m-header">
        <Logo />
        <h1>{S.appName}</h1>
      </header>
      <main className="m-main">
        {tab === "start" && <StartTab />}
        {tab === "models" && <ModelsTab />}
        {tab === "translate" && <TranslationPanel language="de" />}
        {tab === "settings" && <SettingsTab />}
        {tab === "info" && <InfoTab />}
      </main>
      <nav className="m-tabs">
        {tabs.map(([id, label]) => (
          <button
            key={id}
            className={`m-tab${tab === id ? " on" : ""}`}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </nav>
    </div>
  );
}
