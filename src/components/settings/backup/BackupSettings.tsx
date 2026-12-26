import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingContainer } from "../../ui/SettingContainer";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import { Alert } from "../../ui/Alert";
import { Select } from "../../ui/Select";
import { useModelStore } from "@/stores/modelStore";
import { TranslatorBackup } from "@/components/translate/TranslatorBackup";
import { translateLabels } from "@/components/translate/labels";

interface Message {
  ok: boolean;
  text: string;
}

export const BackupSettings: React.FC = () => {
  const { t, i18n } = useTranslation();
  const models = useModelStore((s) => s.models);
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<Message | null>(null);
  const [modelId, setModelId] = useState<string | null>(null);
  const [modelMessage, setModelMessage] = useState<Message | null>(null);

  const downloaded = models.filter((m) => m.is_downloaded);

  const run = async (
    action: () => Promise<string>,
    setter: (m: Message) => void,
  ) => {
    setBusy(true);
    try {
      setter({ ok: true, text: await action() });
    } catch (e) {
      setter({ ok: false, text: String(e) });
    } finally {
      setBusy(false);
    }
  };

  const exportSettings = () => {
    if (password !== again) {
      setMessage({ ok: false, text: t("settings.backup.mismatch") });
      return;
    }
    void run(async () => {
      await invoke("export_backup", { password });
      return t("settings.backup.saved");
    }, setMessage);
  };

  const importSettings = () =>
    void run(async () => {
      const result = await invoke<{ note: string | null }>("import_backup", {
        password,
      });
      const text = t("settings.backup.loaded");
      return result.note ? `${text} ${result.note}` : text;
    }, setMessage);

  const exportModel = () =>
    void run(async () => {
      if (!modelId) throw new Error(t("settings.backup.models.choose"));
      await invoke("export_model", { modelId });
      return t("settings.backup.models.saved");
    }, setModelMessage);

  const importModel = () =>
    void run(() => invoke<string>("import_model"), setModelMessage);

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup
        title={t("settings.backup.title")}
        description={t("settings.backup.hint")}
      >
        <SettingContainer
          title={t("settings.backup.password")}
          description={t("settings.backup.passwordDescription")}
          grouped={true}
        >
          <Input
            variant="compact"
            type="password"
            className="w-56"
            value={password}
            autoComplete="off"
            aria-label={t("settings.backup.password")}
            onChange={(e) => setPassword(e.target.value)}
          />
        </SettingContainer>
        <SettingContainer
          title={t("settings.backup.passwordAgain")}
          description={t("settings.backup.passwordAgainDescription")}
          grouped={true}
        >
          <Input
            variant="compact"
            type="password"
            className="w-56"
            value={again}
            autoComplete="off"
            aria-label={t("settings.backup.passwordAgain")}
            onChange={(e) => setAgain(e.target.value)}
          />
        </SettingContainer>
        <div className="px-4 py-3 flex gap-2 items-center flex-wrap">
          <Button variant="primary" size="md" disabled={busy} onClick={exportSettings}>
            {t("settings.backup.export")}
          </Button>
          <Button variant="secondary" size="md" disabled={busy} onClick={importSettings}>
            {t("settings.backup.import")}
          </Button>
        </div>
        {message && (
          <div className="px-4 pb-3">
            <Alert variant={message.ok ? "success" : "error"}>{message.text}</Alert>
          </div>
        )}
      </SettingsGroup>

      <SettingsGroup
        title={t("settings.backup.models.title")}
        description={t("settings.backup.models.hint")}
      >
        <SettingContainer
          title={t("settings.backup.models.save")}
          description={t("settings.backup.models.saveDescription")}
          grouped={true}
        >
          <div className="flex gap-2 items-center">
            <Select
              className="w-72"
              value={modelId}
              options={downloaded.map((m) => ({ value: m.id, label: m.name }))}
              placeholder={t("settings.backup.models.choose")}
              isClearable={false}
              onChange={(value) => setModelId(value)}
            />
            <Button variant="secondary" size="md" disabled={busy || !modelId} onClick={exportModel}>
              {t("settings.backup.models.saveButton")}
            </Button>
          </div>
        </SettingContainer>
        <SettingContainer
          title={t("settings.backup.models.import")}
          description={t("settings.backup.models.importDescription")}
          grouped={true}
        >
          <Button variant="secondary" size="md" disabled={busy} onClick={importModel}>
            {t("settings.backup.models.importButton")}
          </Button>
        </SettingContainer>
        {modelMessage && (
          <div className="px-4 pb-3">
            <Alert variant={modelMessage.ok ? "success" : "error"}>
              {modelMessage.text}
            </Alert>
          </div>
        )}
      </SettingsGroup>

      <SettingsGroup title={translateLabels(i18n.language).backupTitle}>
        <div className="px-4 py-3">
          <TranslatorBackup language={i18n.language} />
        </div>
      </SettingsGroup>
    </div>
  );
};
