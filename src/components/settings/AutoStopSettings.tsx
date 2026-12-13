import React, { useRef } from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../ui/SettingsGroup";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { Slider } from "../ui/Slider";
import { useMurmelSettings } from "@/lib/murmel";

/** Aufnahme endet automatisch nach einer Sprechpause (Murmel). */
export const AutoStopSettings: React.FC = () => {
  const { t } = useTranslation();
  const { settings, change, edit } = useMurmelSettings();
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  if (!settings) return null;

  // Beim Ziehen sofort anzeigen, gespeichert wird erst kurz nach der letzten Änderung.
  const changeSilence = (silence_secs: number) => {
    edit({ silence_secs });
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => void change({ silence_secs }), 400);
  };

  return (
    <SettingsGroup title={t("settings.autoStop.title")}>
      <ToggleSwitch
        checked={settings.auto_stop}
        onChange={(enabled) => void change({ auto_stop: enabled })}
        label={t("settings.autoStop.label")}
        description={t("settings.autoStop.description")}
        descriptionMode="tooltip"
        grouped={true}
      />
      {settings.auto_stop && (
        <Slider
          value={settings.silence_secs}
          onChange={changeSilence}
          min={0.5}
          max={10}
          step={0.5}
          label={t("settings.autoStop.silence")}
          description={t("settings.autoStop.silenceDescription")}
          formatValue={(v) => `${v.toFixed(1)} s`}
          grouped={true}
          onReset={() => changeSilence(2)}
        />
      )}
    </SettingsGroup>
  );
};
