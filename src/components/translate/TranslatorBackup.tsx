import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useModelStore } from "@/stores/modelStore";
import { translateLabels } from "./labels";
import "./translate.css";

interface NamedModel {
  id: string;
  name: string;
  downloaded: boolean;
}

/** Sichern und Zurückspielen aller heruntergeladenen Modelle (Erkennungsmodelle, Textübersetzer, OCR) als ZIP-Datei. */
export function TranslatorBackup({ language }: { language: string }) {
  const L = translateLabels(language);
  const asrModels = useModelStore((s) => s.models);
  const [translators, setTranslators] = useState<NamedModel[]>([]);
  const [ocrModels, setOcrModels] = useState<NamedModel[]>([]);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [tr, ocr] = await Promise.all([
        invoke<NamedModel[]>("translator_list").catch(() => [] as NamedModel[]),
        invoke<NamedModel[]>("ocr_list").catch(() => [] as NamedModel[]),
      ]);
      setTranslators(tr);
      setOcrModels(ocr);
    } catch {}
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const installedNames = [
    ...asrModels.filter((m) => m.is_downloaded).map((m) => m.name),
    ...translators.filter((m) => m.downloaded).map((m) => m.name),
    ...ocrModels.filter((m) => m.downloaded).map((m) => m.name),
  ];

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
        await Promise.all([
          useModelStore.getState().loadModels(),
          refresh(),
        ]);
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
      {installedNames.length > 0 ? (
        <div className="tr-note" style={{ fontSize: "0.85em" }}>
          <strong>{L.backupIncluded}</strong>{" "}
          {installedNames.join(" • ")}
        </div>
      ) : (
        <p className="tr-note">{L.backupNone}</p>
      )}
      <div className="tr-row">
        <button disabled={busy || installedNames.length === 0} onClick={() => void run("export")}>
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
