import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { translateLabels } from "./labels";
import "./translate.css";

/** Sichern und Zurückspielen der heruntergeladenen Übersetzungsmodelle (ZIP-Datei). */
export function TranslatorBackup({ language }: { language: string }) {
  const L = translateLabels(language);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);

  const explain = (e: unknown): string => {
    const m = String(e);
    if (m.includes("none_installed")) return L.backupNone;
    if (m.includes("not_a_backup")) return L.backupBad;
    if (m.includes("no_models_in_file")) return L.backupEmpty;
    return m;
  };

  const run = async (kind: "export" | "import") => {
    setBusy(true);
    setMessage(null);
    try {
      if (kind === "export") {
        const n = await invoke<number>("translator_backup_export");
        setMessage({ ok: true, text: `${L.backupExported} ${n} ${L.models}` });
      } else {
        const ids = await invoke<string[]>("translator_backup_import");
        setMessage({ ok: true, text: `${L.backupImported} ${ids.length} ${L.models}` });
      }
    } catch (e) {
      setMessage({ ok: false, text: explain(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="tr-root">
      <h3>{L.backupTitle}</h3>
      <p className="tr-note">{L.backupHint}</p>
      <div className="tr-row">
        <button disabled={busy} onClick={() => void run("export")}>
          {L.backupExport}
        </button>
        <button disabled={busy} onClick={() => void run("import")}>
          {L.backupImport}
        </button>
      </div>
      {message && <div className={message.ok ? "tr-ok" : "tr-error"}>{message.text}</div>}
    </div>
  );
}
