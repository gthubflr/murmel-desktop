import React from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingContainer } from "../../ui/SettingContainer";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { Slider } from "../../ui/Slider";
import { Input } from "../../ui/Input";
import { Button } from "../../ui/Button";
import { Alert } from "../../ui/Alert";
import { Select } from "../../ui/Select";
import { ShortcutInput } from "../ShortcutInput";
import {
  type FeedbackMode,
  type KasaDevice,
  type LinkEntry,
  type ShellyDevice,
  useMurmelSettings,
} from "@/lib/murmel";

/** Kleine Texteingabe, die beim Verlassen speichert. */
const Field: React.FC<{
  value: string;
  placeholder: string;
  onChange: (value: string) => void;
  onBlur: () => void;
  type?: string;
  className?: string;
}> = ({ value, placeholder, onChange, onBlur, type = "text", className }) => (
  <Input
    variant="compact"
    type={type}
    className={className ?? "flex-1 min-w-0"}
    placeholder={placeholder}
    aria-label={placeholder}
    value={value}
    autoComplete="off"
    spellCheck={false}
    onChange={(e) => onChange(e.target.value)}
    onBlur={onBlur}
  />
);

export const CommandsSettings: React.FC = () => {
  const { t } = useTranslation();
  const { settings, error, change, edit, save } = useMurmelSettings();
  const [voices, setVoices] = React.useState<string[]>([]);
  const [report, setReport] = React.useState<string[] | null>(null);
  const [checking, setChecking] = React.useState(false);
  const runCheck = async () => {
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

  React.useEffect(() => {
    invoke<string[]>("list_speech_voices")
      .then(setVoices)
      .catch(() => setVoices([]));
  }, []);

  if (!settings) {
    return (
      <div className="max-w-3xl w-full mx-auto space-y-6">
        {error && <Alert variant="error">{error}</Alert>}
      </div>
    );
  }

  const voiceOptions = voices.map((name) => ({ value: name, label: name }));

  const feedbackOptions: { value: FeedbackMode; label: string }[] = [
    { value: "off", label: t("settings.commands.feedback.modeOff") },
    { value: "tones", label: t("settings.commands.feedback.modeTones") },
    { value: "voice", label: t("settings.commands.feedback.modeVoice") },
  ];

  const updateLink = (index: number, patch: Partial<LinkEntry>) =>
    edit({
      links: settings.links.map((l, i) => (i === index ? { ...l, ...patch } : l)),
    });

  const updateKeyLink = (index: number, patch: Partial<LinkEntry>) =>
    edit({
      key_links: settings.key_links.map((l, i) => (i === index ? { ...l, ...patch } : l)),
    });

  const updateKasa = (index: number, patch: Partial<KasaDevice>) =>
    edit({
      kasas: settings.kasas.map((d, i) => (i === index ? { ...d, ...patch } : d)),
    });

  const updateLight = (index: number, patch: Partial<ShellyDevice>) =>
    edit({
      shellys: settings.shellys.map((d, i) =>
        i === index ? { ...d, ...patch } : d,
      ),
    });

  const testFeedback = (kind: string) =>
    void invoke("feedback_test", { kind }).catch(() => undefined);

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      {error && <Alert variant="error">{error}</Alert>}

      <SettingsGroup title={t("settings.commands.title")}>
        <ToggleSwitch
          checked={settings.commands_enabled}
          onChange={(enabled) => void change({ commands_enabled: enabled })}
          label={t("settings.commands.enable.label")}
          description={t("settings.commands.enable.description")}
          descriptionMode="tooltip"
          grouped={true}
        />
        {settings.commands_enabled && (
          <>
            <ToggleSwitch
              checked={settings.cmd_longpress}
              onChange={(enabled) => void change({ cmd_longpress: enabled })}
              label={t("settings.commands.hotkey.label")}
              description={t("settings.commands.hotkey.description")}
              descriptionMode="tooltip"
              grouped={true}
            />
            {settings.cmd_longpress && (
              <ShortcutInput shortcutId="transcribe_command" grouped={true} />
            )}
            <ToggleSwitch
              checked={settings.cmd_keyword}
              onChange={(enabled) => void change({ cmd_keyword: enabled })}
              label={t("settings.commands.keyword.label")}
              description={t("settings.commands.keyword.description")}
              descriptionMode="tooltip"
              grouped={true}
            />
            {settings.cmd_keyword && (
              <SettingContainer
                title={t("settings.commands.keyword.word")}
                description={t("settings.commands.keyword.wordDescription")}
                grouped={true}
              >
                <Field
                  value={settings.keyword}
                  placeholder={t("settings.commands.keyword.word")}
                  onChange={(keyword) => edit({ keyword })}
                  onBlur={() => void save()}
                  className="w-48"
                />
              </SettingContainer>
            )}
          </>
        )}
      </SettingsGroup>

      {settings.commands_enabled && (
        <>
          <SettingsGroup title={t("settings.commands.feedback.title")}>
            <SettingContainer
              title={t("settings.commands.feedback.mode")}
              description={t("settings.commands.feedback.modeDescription")}
              grouped={true}
            >
              <Select
                className="w-64"
                value={settings.feedback}
                options={feedbackOptions}
                isClearable={false}
                onChange={(value) =>
                  value && void change({ feedback: value as FeedbackMode })
                }
              />
            </SettingContainer>
            {settings.feedback === "voice" && (
              <>
                <SettingContainer
                  title={t("settings.commands.feedback.voice")}
                  description={t("settings.commands.feedback.voiceDescription")}
                  descriptionMode="tooltip"
                  grouped={true}
                >
                  <Select
                    className="w-64"
                    value={settings.speech_voice || null}
                    options={voiceOptions}
                    isClearable={true}
                    placeholder={t("settings.commands.feedback.voiceDefault")}
                    onChange={(value) => void change({ speech_voice: value ?? "" })}
                  />
                </SettingContainer>
                <Slider
                  value={settings.speech_rate}
                  onChange={(speech_rate) => edit({ speech_rate })}
                  min={0.5}
                  max={2}
                  step={0.1}
                  label={t("settings.commands.feedback.rate")}
                  description={t("settings.commands.feedback.rateDescription")}
                  formatValue={(v) => v.toFixed(1)}
                  grouped={true}
                />
                <Slider
                  value={settings.speech_pitch}
                  onChange={(speech_pitch) => edit({ speech_pitch })}
                  min={0.5}
                  max={2}
                  step={0.1}
                  label={t("settings.commands.feedback.pitch")}
                  description={t("settings.commands.feedback.pitchDescription")}
                  formatValue={(v) => v.toFixed(1)}
                  grouped={true}
                />
                <div className="px-4 pb-2 flex justify-end">
                  <Button variant="secondary" size="sm" onClick={() => void save()}>
                    {t("settings.commands.feedback.applyVoice")}
                  </Button>
                </div>
              </>
            )}
            <SettingContainer
              title={t("settings.commands.feedback.test")}
              description={t("settings.commands.feedback.testDescription")}
              grouped={true}
            >
              <div className="flex gap-2">
                <Button variant="secondary" size="sm" onClick={() => testFeedback("ok")}>
                  {t("settings.commands.feedback.testOk")}
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => testFeedback("repeat")}
                >
                  {t("settings.commands.feedback.testRepeat")}
                </Button>
                <Button variant="secondary" size="sm" onClick={() => testFeedback("fail")}>
                  {t("settings.commands.feedback.testFail")}
                </Button>
              </div>
            </SettingContainer>
          </SettingsGroup>

          <SettingsGroup
            title={t("settings.commands.links.title")}
            description={t("settings.commands.links.description")}
          >
            {settings.links.map((link, index) => (
              <div key={index} className="flex gap-2 items-center px-4 py-2">
                <Field
                  value={link.name}
                  placeholder={t("settings.commands.links.name")}
                  onChange={(name) => updateLink(index, { name })}
                  onBlur={() => void save()}
                  className="w-40"
                />
                <Field
                  value={link.target}
                  placeholder={t("settings.commands.links.target")}
                  onChange={(target) => updateLink(index, { target })}
                  onBlur={() => void save()}
                />
                <Button
                  variant="danger-ghost"
                  size="sm"
                  onClick={() =>
                    void change({ links: settings.links.filter((_, i) => i !== index) })
                  }
                >
                  {t("settings.commands.remove")}
                </Button>
              </div>
            ))}
            <div className="px-4 py-2">
              <Button
                variant="secondary"
                size="sm"
                onClick={() =>
                  edit({ links: [...settings.links, { name: "", target: "" }] })
                }
              >
                {t("settings.commands.links.add")}
              </Button>
            </div>
          </SettingsGroup>

          <SettingsGroup
            title={t("settings.commands.keyLinks.title")}
            description={t("settings.commands.keyLinks.description")}
          >
            {settings.key_links.map((link, index) => (
              <div key={index} className="flex gap-2 items-center px-4 py-2">
                <Field
                  value={link.name}
                  placeholder={t("settings.commands.keyLinks.name")}
                  onChange={(name) => updateKeyLink(index, { name })}
                  onBlur={() => void save()}
                  className="w-40"
                />
                <Field
                  value={link.target}
                  placeholder={t("settings.commands.keyLinks.keys")}
                  onChange={(target) => updateKeyLink(index, { target })}
                  onBlur={() => void save()}
                />
                <Button
                  variant="danger-ghost"
                  size="sm"
                  onClick={() =>
                    void change({
                      key_links: settings.key_links.filter((_, i) => i !== index),
                    })
                  }
                >
                  {t("settings.commands.remove")}
                </Button>
              </div>
            ))}
            <div className="px-4 py-2">
              <Button
                variant="secondary"
                size="sm"
                onClick={() =>
                  edit({ key_links: [...settings.key_links, { name: "", target: "" }] })
                }
              >
                {t("settings.commands.keyLinks.add")}
              </Button>
            </div>
          </SettingsGroup>

          <SettingsGroup
            title={t("settings.commands.kasas.title")}
            description={t("settings.commands.kasas.description")}
          >
            {settings.kasas.map((device, index) => (
              <div key={index} className="flex gap-2 items-center px-4 py-2 flex-wrap">
                <Field
                  value={device.name}
                  placeholder={t("settings.commands.kasas.name")}
                  onChange={(name) => updateKasa(index, { name })}
                  onBlur={() => void save()}
                  className="w-44"
                />
                <Field
                  value={device.mac}
                  placeholder={t("settings.commands.kasas.mac")}
                  onChange={(mac) => updateKasa(index, { mac })}
                  onBlur={() => void save()}
                  className="w-48"
                />
                <Field
                  value={device.ip}
                  placeholder={t("settings.commands.kasas.ip")}
                  onChange={(ip) => updateKasa(index, { ip })}
                  onBlur={() => void save()}
                  className="w-40"
                />
                <Button
                  variant="danger-ghost"
                  size="sm"
                  onClick={() =>
                    void change({
                      kasas: settings.kasas.filter((_, i) => i !== index),
                    })
                  }
                >
                  {t("settings.commands.remove")}
                </Button>
              </div>
            ))}
            <div className="px-4 py-2 flex gap-2 items-center flex-wrap">
              <Field
                value={settings.kasa_auth}
                placeholder={t("settings.commands.kasas.auth")}
                onChange={(kasa_auth) => edit({ kasa_auth })}
                onBlur={() => void save()}
                className="w-72"
              />
              <span className="text-xs text-ink-3">
                {t("settings.commands.kasas.authHint")}
              </span>
            </div>
            <div className="px-4 py-2 flex gap-2 items-center flex-wrap">
              <Field
                value={settings.tapo_email}
                placeholder={t("settings.commands.kasas.tapoEmail")}
                onChange={(tapo_email) => edit({ tapo_email })}
                onBlur={() => void save()}
                className="w-64"
              />
              <Field
                type="password"
                value={settings.tapo_password}
                placeholder={t("settings.commands.kasas.tapoPassword")}
                onChange={(tapo_password) => edit({ tapo_password })}
                onBlur={() => void save()}
                className="w-48"
              />
              <span className="text-xs text-ink-3">
                {t("settings.commands.kasas.tapoHint")}
              </span>
            </div>
            <div className="px-4 py-2 space-y-2">
              <Button
                variant="secondary"
                size="sm"
                onClick={() =>
                  edit({ kasas: [...settings.kasas, { name: "", mac: "", ip: "" }] })
                }
              >
                {t("settings.commands.kasas.add")}
              </Button>
              <p className="text-xs text-ink-3">{t("settings.commands.kasas.note")}</p>
            </div>
          </SettingsGroup>

          <SettingsGroup
            title={t("settings.commands.calendar.title")}
            description={t("settings.commands.calendar.description")}
          >
            <div className="px-4 py-2 space-y-2">
              <Field
                value={String(settings.calendar_read_count)}
                placeholder={t("settings.commands.calendar.readCount")}
                onChange={(value) =>
                  edit({ calendar_read_count: Math.max(0, Math.min(50, Number(value.replace(/\D/g, "")) || 0)) })
                }
                onBlur={() => void save()}
                className="w-24"
              />
              <p className="text-xs text-ink-3">{t("settings.commands.calendar.readCountHint")}</p>
            </div>
          </SettingsGroup>

          <SettingsGroup
            title={t("settings.commands.search.title")}
            description={t("settings.commands.search.description")}
          >
            <div className="px-4 py-2 space-y-2">
              <Field
                value={settings.search_net}
                placeholder={t("settings.commands.kasas.searchNet")}
                onChange={(search_net) => edit({ search_net })}
                onBlur={() => void save()}
                className="w-72"
              />
              <p className="text-xs text-ink-3">{t("settings.commands.kasas.searchNetHint")}</p>
              <Field
                value={settings.host_suffix}
                placeholder={t("settings.commands.kasas.hostSuffix")}
                onChange={(host_suffix) => edit({ host_suffix })}
                onBlur={() => void save()}
                className="w-72"
              />
              <p className="text-xs text-ink-3">{t("settings.commands.kasas.hostSuffixHint")}</p>
              <Button variant="secondary" size="sm" disabled={checking} onClick={() => void runCheck()}>
                {checking
                  ? t("settings.commands.kasas.checking")
                  : t("settings.commands.kasas.check")}
              </Button>
              {report && (
                <pre className="text-xs text-ink-3 whitespace-pre-wrap">{report.join("\n")}</pre>
              )}
            </div>
          </SettingsGroup>

          <SettingsGroup
            title={t("settings.commands.lights.title")}
            description={t("settings.commands.lights.description")}
          >
            {settings.shellys.map((device, index) => (
              <div key={index} className="flex gap-2 items-center px-4 py-2 flex-wrap">
                <Field
                  value={device.name}
                  placeholder={t("settings.commands.lights.name")}
                  onChange={(name) => updateLight(index, { name })}
                  onBlur={() => void save()}
                  className="w-44"
                />
                <Field
                  value={device.id}
                  placeholder={t("settings.commands.lights.id")}
                  onChange={(id) => updateLight(index, { id })}
                  onBlur={() => void save()}
                />
                <Field
                  type="password"
                  value={device.password}
                  placeholder={t("settings.commands.lights.password")}
                  onChange={(password) => updateLight(index, { password })}
                  onBlur={() => void save()}
                  className="w-40"
                />
                <Button
                  variant="danger-ghost"
                  size="sm"
                  onClick={() =>
                    void change({
                      shellys: settings.shellys.filter((_, i) => i !== index),
                    })
                  }
                >
                  {t("settings.commands.remove")}
                </Button>
              </div>
            ))}
            <div className="px-4 py-2 space-y-2">
              <Button
                variant="secondary"
                size="sm"
                onClick={() =>
                  edit({
                    shellys: [...settings.shellys, { id: "", name: "", password: "" }],
                  })
                }
              >
                {t("settings.commands.lights.add")}
              </Button>
              <p className="text-xs text-ink-3">
                {t("settings.commands.lights.passwordNote")}
              </p>
            </div>
          </SettingsGroup>
        </>
      )}
    </div>
  );
};
