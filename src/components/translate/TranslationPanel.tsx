import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useModelStore } from "@/stores/modelStore";
import { translateLabels } from "./labels";
import { LanguagePicker } from "./LanguagePicker";
import { open } from "@tauri-apps/plugin-dialog";
import { readFile } from "@tauri-apps/plugin-fs";
import "./translate.css";

interface Settings {
  translate_stt_model: string;
  translate_source: string;
  translate_target: string;
  conv_lang_a: string;
  conv_lang_b: string;
  translate_speak: boolean;
  translate_force_text: boolean;
  translate_keep_loaded: boolean;
  translate_voices: { lang: string; voice: string }[];
  speech_rate: number;
  speech_pitch: number;
  [key: string]: unknown;
}
interface SttCapsInfo {
  model: string;
  model_name: string;
  downloaded: boolean;
}
interface OptionsInfo {
  sources: string[];
  auto_ok: boolean;
  targets: string[];
}
interface PlanInfo {
  plan: "dictate" | "direct" | "two_step" | "impossible";
  reason: string | null;
  missing: string[];
  missing_mb: number;
  missing_names: string[];
}
interface TranslatorInfo {
  id: string;
  name: string;
  kind: string;
  source: string | null;
  target: string | null;
  license: string;
  size_mb: number;
  downloaded: boolean;
}
interface Output {
  original: string;
  translated: string;
  source: string | null;
  mode: string;
}
interface Turn {
  speaker: "a" | "b";
  original: string;
  translated: string;
  from: string;
  to: string;
}

const AUTO = "auto";
const isAndroid = /android/i.test(navigator.userAgent);

// Manche Web-Ansichten kennen diese Namen nicht und zeigen nur den Code.
const FALLBACK_NAMES: Record<string, { de: string; en: string }> = {
  ga: { de: "Irisch", en: "Irish" },
  mt: { de: "Maltesisch", en: "Maltese" },
};

function languageName(code: string, ui: string): string {
  try {
    const name = new Intl.DisplayNames([ui], { type: "language" }).of(code);
    if (name && name !== code) return name;
  } catch {
    /* unbekannter Code */
  }
  const fb = FALLBACK_NAMES[code];
  return fb ? (ui.toLowerCase().startsWith("de") ? fb.de : fb.en) : code;
}

/** Liest mit der Systemstimme des Geräts vor (nativ, nicht mit der Stimme der Web-Ansicht). */
function speak(text: string, lang: string, onError: (message: string) => void) {
  if (!text.trim()) return;
  invoke("translate_speak", { text, lang }).catch((e) => onError(String(e)));
}

/** Der Bereich „Übersetzung“: gleiche Oberfläche unter Windows (Seitenleiste) und Android (Reiter). */
export function TranslationPanel({ language }: { language: string }) {
  const L = translateLabels(language);
  const ui = language || "en";
  const models = useModelStore((s) => s.models);

  const [settings, setSettings] = useState<Settings | null>(null);
  const [options, setOptions] = useState<OptionsInfo | null>(null);
  const [caps, setCaps] = useState<SttCapsInfo | null>(null);
  const modelDownloading = useModelStore((s) => (caps ? !!s.downloadingModels[caps.model] : false));
  const modelProgress = useModelStore((s) => (caps ? s.downloadProgress[caps.model] : undefined));
  const [plan, setPlan] = useState<PlanInfo | null>(null);
  const [translators, setTranslators] = useState<TranslatorInfo[]>([]);
  const [loadingModel, setLoadingModel] = useState(false);
  const [busy, setBusy] = useState(false);
  const [recording, setRecording] = useState<null | "single" | "a" | "b">(null);
  const [mode, setMode] = useState<"single" | "conversation">("single");
  const [input, setInput] = useState("");
  const [output, setOutput] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [history, setHistory] = useState<Turn[]>([]);
  const [progress, setProgress] = useState<Record<string, number>>({});
  const [voices, setVoices] = useState<string[]>([]);
  const [ocrModels, setOcrModels] = useState<Array<{ id: string; name: string; size_mb: number; downloaded: boolean }>>([]);
  const [ocrModel, setOcrModel] = useState("ppocrv6-tiny");
  const [ocrBusy, setOcrBusy] = useState(false);
  const [ocrError, setOcrError] = useState<string | null>(null);

  const refreshOcrModels = useCallback(async () => {
    try {
      setOcrModels(await invoke<Array<{ id: string; name: string; size_mb: number; downloaded: boolean }>>("ocr_list"));
    } catch {}
  }, []);

  useEffect(() => {
    void refreshOcrModels();
  }, [refreshOcrModels]);

  const downloadOcr = async (id: string) => {
    setOcrBusy(true);
    setOcrError(null);
    try {
      await invoke("ocr_download", { id });
      await refreshOcrModels();
    } catch (e) {
      setOcrError(String(e));
    } finally {
      setOcrBusy(false);
    }
  };

  const recognizeImage = async (useCamera: boolean = false) => {
    setOcrError(null);
    try {
      setOcrBusy(true);
      let bytes: number[] = [];
      if (isAndroid) {
        bytes = await invoke<number[]>(useCamera ? "android_capture_image" : "android_pick_image");
      } else {
        const selected = await open({
          multiple: false,
          filters: [{ name: "Bilder", extensions: ["png", "jpg", "jpeg", "webp", "bmp", "tiff"] }],
        });
        if (!selected) {
          setOcrBusy(false);
          return;
        }
        const path = typeof selected === "string" ? selected : (Array.isArray(selected) ? selected[0] : (selected as any)?.path);
        const fileBytes = await readFile(path);
        bytes = Array.from(fileBytes);
      }
      const lines = await invoke<string[]>("ocr_recognize", { imageBytes: bytes, modelId: ocrModel });
      const text = lines.join("\n");
      if (!text.trim()) {
        setOcrError(L.ocrEmpty);
      } else {
        setInput((prev) => (prev ? prev + "\n" + text : text));
      }
    } catch (e) {
      setOcrError(String(e));
    } finally {
      setOcrBusy(false);
    }
  };
  const keepRef = useRef(false);

  const refreshTranslators = useCallback(async () => {
    setTranslators(await invoke<TranslatorInfo[]>("translator_list"));
  }, []);

  // Einstellungen laden.
  useEffect(() => {
    invoke<Settings>("get_murmel_settings")
      .then(setSettings)
      .catch((e) => setError(String(e)));
    void refreshTranslators();
  }, [refreshTranslators]);

  // Fortschritt der Downloads.
  useEffect(() => {
    const un = listen<{ id: string; done: number; total: number }>("translator-progress", (e) => {
      const { id, done, total } = e.payload;
      setProgress((p) => ({ ...p, [id]: total > 0 ? done / total : 0 }));
    });
    return () => void un.then((f) => f());
  }, []);

  const save = useCallback(
    async (patch: Partial<Settings>) => {
      if (!settings) return;
      const next = { ...settings, ...patch };
      setSettings(next);
      try {
        setSettings(await invoke<Settings>("set_murmel_settings", { settings: next }));
      } catch (e) {
        setError(String(e));
      }
    },
    [settings],
  );

  keepRef.current = settings?.translate_keep_loaded ?? false;
  const sttModel = settings?.translate_stt_model ?? "";
  const source = settings?.translate_source ?? "de";
  const target = settings?.translate_target ?? "en";
  const forceText = settings?.translate_force_text ?? false;
  const srcArg = source === AUTO ? null : source;

  // Welches Erkennungsmodell gilt (Standard oder Wahl) und ob es auf dem Gerät ist.
  useEffect(() => {
    if (!settings) return;
    invoke<SttCapsInfo>("translate_stt_caps", { modelIdSetting: sttModel })
      .then(setCaps)
      .catch((e) => setError(String(e)));
  }, [settings === null, sttModel, models]); // eslint-disable-line react-hooks/exhaustive-deps

  // Das Erkennungsmodell dieses Bereichs laden; beim Verlassen kommt das Befehlsmodell zurück.
  const modelReady = caps?.downloaded ?? false;
  useEffect(() => {
    if (!settings || !modelReady) return;
    let alive = true;
    setLoadingModel(true);
    invoke("translate_begin", { modelIdSetting: sttModel })
      .then(() => alive && setError(null))
      .catch((e) => alive && setError(`${L.loadFailed}: ${String(e)}`))
      .finally(() => alive && setLoadingModel(false));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settings === null, sttModel, modelReady]);
  useEffect(
    () => () => {
      void invoke("translate_end", { keepLoaded: keepRef.current }).catch(() => undefined);
    },
    [],
  );

  // Wählbare Sprachen zum Modell.
  useEffect(() => {
    if (!settings) return;
    invoke<OptionsInfo>("translate_options", { modelIdSetting: sttModel, source: srcArg })
      .then(setOptions)
      .catch((e) => setError(String(e)));
  }, [settings === null, sttModel, source]); // eslint-disable-line react-hooks/exhaustive-deps

  // Passt die Auswahl nicht zum Modell, wird sie ersetzt.
  useEffect(() => {
    if (!settings || !options) return;
    const patch: Partial<Settings> = {};
    if (source !== AUTO && !options.sources.includes(source)) patch.translate_source = options.sources[0];
    if (source === AUTO && !options.auto_ok) patch.translate_source = options.sources[0];
    if (!options.targets.includes(target) && options.targets.length) patch.translate_target = options.targets[0];
    if (Object.keys(patch).length) void save(patch);
  }, [options]); // eslint-disable-line react-hooks/exhaustive-deps

  // Weg und fehlende Modelle für die aktuelle Wahl.
  const checkPair = useCallback(
    (src: string | null, tgt: string) =>
      invoke<PlanInfo>("translate_check", { modelIdSetting: sttModel, source: src, target: tgt, forceText }),
    [sttModel, forceText],
  );
  useEffect(() => {
    if (!settings) return;
    checkPair(srcArg, target)
      .then(setPlan)
      .catch((e) => setError(String(e)));
  }, [settings === null, sttModel, source, target, forceText, translators]); // eslint-disable-line react-hooks/exhaustive-deps

  // Installierte Stimmen für die Zielsprache (für das Stimmenmenü).
  useEffect(() => {
    if (!settings) return;
    invoke<string[]>("translate_voices", { lang: target })
      .then(setVoices)
      .catch(() => setVoices([]));
  }, [settings === null, target]); // eslint-disable-line react-hooks/exhaustive-deps

  const downloadMissing = async (ids: string[]) => {
    for (const id of ids) {
      try {
        await invoke("translator_download", { id });
      } catch (e) {
        setError(String(e));
        break;
      }
    }
    await refreshTranslators();
  };

  const reasonText = (r: string | null): string => {
    switch (r) {
      case "need_source_language":
        return L.needsSource;
      case "source_not_supported":
        return L.sourceNotSupported;
      case "need_text_translator":
        return L.needTextTranslator;
      default:
        return L.languageNotSupported;
    }
  };

  const downloadedAsr = useMemo(
    () => models.filter((m) => m.is_downloaded).sort((a, b) => a.name.localeCompare(b.name)),
    [models],
  );

  // Aufnahme: ein Tipp startet, der nächste beendet und übersetzt.
  const toggleRecord = async (who: "single" | "a" | "b") => {
    if (!settings) return;
    setError(null);
    if (recording) {
      if (recording !== who) return;
      setRecording(null);
      setBusy(true);
      try {
        const [src, tgt] =
          who === "single"
            ? [srcArg, target]
            : who === "a"
              ? [settings.conv_lang_a, settings.conv_lang_b]
              : [settings.conv_lang_b, settings.conv_lang_a];
        const r = await invoke<Output>("translate_record_stop", {
          modelIdSetting: sttModel,
          source: src,
          target: tgt,
          forceText,
        });
        if (who === "single") {
          setInput(r.original || input);
          setOutput(r.translated);
        } else {
          const turn: Turn = {
            speaker: who,
            original: r.original,
            translated: r.translated,
            from: src ?? "",
            to: tgt,
          };
          setHistory((h) => [turn, ...h]);
          setOutput(r.translated);
        }
        if (settings.translate_speak) speak(r.translated, tgt, setError);
      } catch (e) {
        const msg = String(e);
        setError(
          ["need_source_language", "source_not_supported", "need_text_translator", "language_not_supported"].includes(msg)
            ? reasonText(msg)
            : msg,
        );
      } finally {
        setBusy(false);
      }
      return;
    }
    try {
      await invoke("translate_record_start");
      setRecording(who);
    } catch (e) {
      setError(String(e));
    }
  };

  const translateText = async () => {
    if (!input.trim()) return;
    if (!srcArg) {
      setError(L.noSourceForText);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const out = await invoke<string>("translate_text", { text: input, source: srcArg, target });
      setOutput(out);
      if (settings?.translate_speak) speak(out, target, setError);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(output);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      /* Zwischenablage nicht verfügbar */
    }
  };

  if (!settings) return error ? <div className="tr-error">{error}</div> : null;

  const name = (c: string) => languageName(c, ui);
  const langSelect = (value: string, onChange: (v: string) => void, list: string[], withAuto: boolean, label: string) => (
    <LanguagePicker
      label={label}
      value={value}
      ui={ui}
      filterPlaceholder={L.filter}
      noMatch={L.noMatch}
      onChange={onChange}
      items={[
        ...(withAuto && options?.auto_ok ? [{ code: AUTO, label: L.auto }] : []),
        ...list.map((c) => ({ code: c, label: name(c) })),
      ]}
    />
  );

  const swap = () => {
    if (source === AUTO || !options?.sources.includes(target)) return;
    void save({ translate_source: target, translate_target: source });
    setInput(output);
    setOutput(input);
  };

  const missing = plan?.missing.length ? plan : null;
  const planOk = plan && plan.plan !== "impossible";

  return (
    <div className="tr-root">
      <h2>{L.title}</h2>
      <p className="tr-note">{L.intro}</p>

      <div className="tr-need" style={{ background: "rgba(124, 58, 237, 0.08)", borderColor: "#7c3aed" }}>
        <div style={{ display: "flex", flexDirection: "column", gap: "6px", width: "100%" }}>
          <strong style={{ fontSize: "0.95em" }}>{L.ocrTitle}</strong>
          <div className="tr-row" style={{ gap: "8px", flexWrap: "wrap", alignItems: "center" }}>
            <select value={ocrModel} onChange={(e) => setOcrModel(e.target.value)} style={{ padding: "6px", fontSize: "13px", borderRadius: "4px", flex: 1, minWidth: "140px" }}>
              {ocrModels.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({Math.round(m.size_mb)} {L.ocrMb}) {!m.downloaded ? `[${L.ocrNotInstalled}]` : ""}
                </option>
              ))}
            </select>
            {ocrModels.find((m) => m.id === ocrModel)?.downloaded ? (
              <>
                <button disabled={ocrBusy} onClick={() => void recognizeImage(false)} style={{ background: "#7c3aed", color: "#fff", fontWeight: 600 }}>
                  {ocrBusy ? L.ocrRecognizing : `📁 ${L.ocrFile}`}
                </button>
                {isAndroid && (
                  <button disabled={ocrBusy} onClick={() => void recognizeImage(true)} style={{ background: "#2563eb", color: "#fff", fontWeight: 600 }}>
                    {ocrBusy ? L.ocrRecognizing : `📷 ${L.ocrCamera}`}
                  </button>
                )}
              </>
            ) : (
              <button disabled={ocrBusy} onClick={() => void downloadOcr(ocrModel)}>
                {ocrBusy ? L.loading : L.ocrDownload}
              </button>
            )}
            {ocrModels.find((m) => m.id === ocrModel)?.downloaded && (
              <button disabled={ocrBusy} onClick={() => void invoke("ocr_delete", { id: ocrModel }).then(refreshOcrModels)} title={L.ocrDelete}>
                🗑
              </button>
            )}
          </div>
          {ocrError && <div className="tr-error" style={{ fontSize: "12px" }}>{ocrError}</div>}
        </div>
      </div>
      <details className="tr-help-box">
        <summary>{L.helpTitle}</summary>
        <p>{L.helpIntro}</p>
        <table className="tr-table">
          <thead>
            <tr>
              <th>{L.helpColWay}</th>
              <th>{L.helpColHow}</th>
              <th>{L.helpColNeed}</th>
            </tr>
          </thead>
          <tbody>
            {[L.helpRowEn, L.helpRowFr, L.helpRowIt].map((row) => (
              <tr key={row[0]}>
                {row.map((cell) => (
                  <td key={cell}>{cell}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
        <p>{L.helpItalian}</p>
        <p>{L.helpNllb}</p>
        <p>{L.helpSettings}</p>
      </details>

      <label className="tr-field">
        <span>{L.model}</span>
        <select value={sttModel} onChange={(e) => void save({ translate_stt_model: e.target.value })}>
          <option value="">{L.modelDefault}</option>
          {downloadedAsr.map((m) => (
            <option key={m.id} value={m.id}>
              {m.name}
            </option>
          ))}
        </select>
      </label>
      {caps && !caps.downloaded && (
        <div className="tr-need">
          <span>
            {L.modelMissing}: {caps.model_name || caps.model}
          </span>
          <button
            disabled={modelDownloading}
            onClick={() => void useModelStore.getState().downloadModel(caps.model)}
          >
            {modelDownloading ? `${Math.round(modelProgress?.percentage ?? 0)} %` : L.download}
          </button>
        </div>
      )}
      {loadingModel && <p className="tr-note">{L.loading}</p>}

      <div className="tr-tabs">
        <button className={mode === "single" ? "on" : ""} onClick={() => setMode("single")}>
          {L.modeSingle}
        </button>
        <button className={mode === "conversation" ? "on" : ""} onClick={() => setMode("conversation")}>
          {L.modeConversation}
        </button>
      </div>

      {mode === "single" ? (
        <>
          <div className="tr-langs">
            {langSelect(source, (v) => void save({ translate_source: v }), options?.sources ?? [], true, L.from)}
            <button className="tr-swap" title={L.swap} aria-label={L.swap} onClick={swap}>
              ⇄
            </button>
            {langSelect(target, (v) => void save({ translate_target: v }), options?.targets ?? [], false, L.to)}
          </div>

          {plan?.plan === "impossible" && <p className="tr-warn">{reasonText(plan.reason)}</p>}
          {planOk && <p className="tr-note">{plan.plan === "direct" ? L.direct : plan.plan === "two_step" ? L.viaText : ""}</p>}
          {missing && (
            <div className="tr-need">
              <span>
                {L.needs}: {missing.missing_names.join(", ")} ({Math.round(missing.missing_mb)} {L.mb})
              </span>
              <button disabled={missing.missing.some((id) => progress[id] > 0 && progress[id] < 1)} onClick={() => void downloadMissing(missing.missing)}>
                {L.download}
              </button>
              {missing.missing.map((id) => progress[id] > 0 && progress[id] < 1 && <progress key={id} value={progress[id]} max={1} />)}
            </div>
          )}



          <label className="tr-field">
            <span>{L.input}</span>
            <textarea
              value={input}
              placeholder={L.inputPlaceholder}
              onChange={(e) => setInput(e.target.value)}
              rows={4}
            />
          </label>
          <div className="tr-row">
            <button
              className={`tr-mic${recording === "single" ? " rec" : ""}`}
              disabled={loadingModel || busy || (recording !== null && recording !== "single")}
              onClick={() => void toggleRecord("single")}
            >
              {recording === "single" ? `■ ${L.micStop}` : `● ${L.micStart}`}
            </button>
            <button disabled={busy || !input.trim()} onClick={() => void translateText()}>
              {L.translate}
            </button>
            {busy && <span className="tr-note">{L.working}</span>}
          </div>

          <div style={{ display: "flex", justifyContent: "center" }}>
            <button
              type="button"
              className="tr-swap"
              title={L.swapText}
              aria-label={L.swapText}
              disabled={!input && !output}
              onClick={() => {
                const prevInput = input;
                setInput(output);
                setOutput(prevInput);
              }}
            >
              ⇅
            </button>
          </div>

          <label className="tr-field">
            <span>{L.output}</span>
            <textarea
              value={output}
              placeholder={L.outputPlaceholder}
              onChange={(e) => setOutput(e.target.value)}
              rows={4}
            />
          </label>
          <div className="tr-row">
            <button disabled={!output} onClick={() => void copy()}>
              {copied ? L.copied : L.copy}
            </button>
            <button disabled={!output} onClick={() => speak(output, target, setError)}>
              {L.speak}
            </button>
          </div>
        </>
      ) : (
        <>
          <div className="tr-langs">
            {langSelect(settings.conv_lang_a, (v) => void save({ conv_lang_a: v }), options?.sources ?? [], false, "A")}
            {langSelect(settings.conv_lang_b, (v) => void save({ conv_lang_b: v }), options?.targets ?? [], false, "B")}
          </div>
          <div className="tr-conv">
            <button
              className={`tr-mic big${recording === "a" ? " rec" : ""}`}
              disabled={loadingModel || busy || (recording !== null && recording !== "a")}
              onClick={() => void toggleRecord("a")}
            >
              {recording === "a" ? `■ ${L.micStop}` : `● ${name(settings.conv_lang_a)}`}
            </button>
            <button
              className={`tr-mic big${recording === "b" ? " rec" : ""}`}
              disabled={loadingModel || busy || (recording !== null && recording !== "b")}
              onClick={() => void toggleRecord("b")}
            >
              {recording === "b" ? `■ ${L.micStop}` : `● ${name(settings.conv_lang_b)}`}
            </button>
          </div>
          {busy && <p className="tr-note">{L.working}</p>}
          {history.length > 0 && (
            <div className="tr-history">
              <div className="tr-row">
                <strong>{L.history}</strong>
                <button onClick={() => setHistory([])}>{L.clearHistory}</button>
              </div>
              {history.map((t, i) => (
                <div key={i} className={`tr-turn ${t.speaker}`}>
                  {t.original && <div className="tr-orig">{t.original}</div>}
                  <div className="tr-trans">{t.translated}</div>
                  <button onClick={() => speak(t.translated, t.to, setError)}>{L.speak}</button>
                </div>
              ))}
            </div>
          )}
        </>
      )}

      {error && <div className="tr-error">{error}</div>}

      <h3>{L.voice}</h3>
      <label className="tr-field">
        <span>
          {L.voiceFor} {name(target)}
        </span>
        <select
          value={settings.translate_voices.find((v) => v.lang === target)?.voice ?? ""}
          onChange={(e) =>
            void save({
              translate_voices: [
                ...settings.translate_voices.filter((v) => v.lang !== target),
                ...(e.target.value ? [{ lang: target, voice: e.target.value }] : []),
              ],
            })
          }
        >
          <option value="">{L.voiceDefault}</option>
          {voices.map((v) => (
            <option key={v} value={v}>
              {v}
            </option>
          ))}
        </select>
      </label>
      {voices.length === 0 && <p className="tr-warn">{L.voiceNone}</p>}
      <div className="tr-row">
        <button onClick={() => void invoke("translate_open_voice_settings").catch((e) => setError(String(e)))}>
          {L.voiceInstall}
        </button>
      </div>
      <p className="tr-help">{isAndroid ? L.voiceHelpAndroid : L.voiceHelpWindows}</p>
      <label className="tr-field">
        <span>{L.rate}</span>
        <div className="tr-slider">
          <input
            type="range"
            min={0.5}
            max={2}
            step={0.1}
            value={settings.speech_rate}
            onChange={(e) => setSettings({ ...settings, speech_rate: Number(e.target.value) })}
            onPointerUp={() => void save({ speech_rate: settings.speech_rate })}
            onKeyUp={() => void save({ speech_rate: settings.speech_rate })}
          />
          <span>{settings.speech_rate.toFixed(1)}</span>
        </div>
      </label>
      <label className="tr-field">
        <span>{L.pitch}</span>
        <div className="tr-slider">
          <input
            type="range"
            min={0.5}
            max={2}
            step={0.1}
            value={settings.speech_pitch}
            onChange={(e) => setSettings({ ...settings, speech_pitch: Number(e.target.value) })}
            onPointerUp={() => void save({ speech_pitch: settings.speech_pitch })}
            onKeyUp={() => void save({ speech_pitch: settings.speech_pitch })}
          />
          <span>{settings.speech_pitch.toFixed(1)}</span>
        </div>
      </label>
      <p className="tr-help">{L.voiceShared}</p>



      <h3>{L.textTranslators}</h3>
      <ul className="tr-models">
        {translators.filter((m) => m.downloaded).length === 0 && <li className="tr-note">{L.none}</li>}
        {translators
          .filter((m) => m.downloaded)
          .map((m) => (
            <li key={m.id}>
              <span>
                {m.name} ({Math.round(m.size_mb)} {L.mb})
                {m.kind === "nllb" && <em> {L.nllbLicense}</em>}
              </span>
              <button
                onClick={() =>
                  void invoke("translator_delete", { id: m.id }).then(refreshTranslators)
                }
              >
                {L.deleteModel}
              </button>
            </li>
          ))}
      </ul>

      <label className="tr-check">
        <input
          type="checkbox"
          checked={settings.translate_speak}
          onChange={(e) => void save({ translate_speak: e.target.checked })}
        />
        <span>{L.speakOption}</span>
      </label>
      <label className="tr-check">
        <input type="checkbox" checked={forceText} onChange={(e) => void save({ translate_force_text: e.target.checked })} />
        <span>
          {L.forceText}
          <small>{L.forceTextHint}</small>
        </span>
      </label>
      <label className="tr-check">
        <input
          type="checkbox"
          checked={settings.translate_keep_loaded}
          onChange={(e) => void save({ translate_keep_loaded: e.target.checked })}
        />
        <span>
          {L.keepLoaded}
          <small>{L.keepLoadedHint}</small>
        </span>
      </label>
    </div>
  );
}
