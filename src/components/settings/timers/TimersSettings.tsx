import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingContainer } from "../../ui/SettingContainer";
import { Slider } from "../../ui/Slider";
import { Button } from "../../ui/Button";
import { Select } from "../../ui/Select";
import { useMurmelSettings, type RingSound } from "@/lib/murmel";

interface ScheduleEntry {
  id: number;
  kind: "timer" | "alarm";
  label: string;
  remaining_secs: number;
  paused: boolean;
}

/** 3725 -> "1:02:05", 150 -> "2:30". */
function clock(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  const two = (n: number) => n.toString().padStart(2, "0");
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}

export const TimersSettings: React.FC = () => {
  const { t } = useTranslation();
  const { settings, change, edit } = useMurmelSettings();
  const [entries, setEntries] = useState<ScheduleEntry[]>([]);
  const saveTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const refresh = useCallback(() => {
    invoke<ScheduleEntry[]>("list_schedule")
      .then(setEntries)
      .catch(() => setEntries([]));
  }, []);

  useEffect(() => {
    refresh();
    const id = setInterval(refresh, 1000);
    return () => clearInterval(id);
  }, [refresh]);

  if (!settings) return null;

  const remove = async (id: number) => {
    await invoke("delete_schedule_item", { id });
    refresh();
  };

  const clearAll = async () => {
    await invoke("clear_schedule");
    refresh();
  };

  // Beim Ziehen sofort anzeigen, gespeichert wird kurz nach der letzten Änderung.
  const changeLater = (patch: { ring_repeats?: number; ring_gap_secs?: number }) => {
    edit(patch);
    if (saveTimer.current) clearTimeout(saveTimer.current);
    saveTimer.current = setTimeout(() => void change(patch), 400);
  };

  const pickFile = async () => {
    const selected = await open({
      multiple: false,
      filters: [
        {
          name: t("settings.timers.ring.fileFilter"),
          extensions: ["wav", "mp3", "flac", "ogg"],
        },
      ],
    });
    if (typeof selected === "string") {
      void change({ ring_file: selected, ring_sound: "file" });
    }
  };

  const soundOptions: { value: RingSound; label: string }[] = [
    { value: "beep", label: t("settings.timers.ring.beep") },
    { value: "voice", label: t("settings.timers.ring.voice") },
    { value: "file", label: t("settings.timers.ring.file") },
  ];

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup
        title={t("settings.timers.running.title")}
        description={t("settings.timers.running.description")}
      >
        {entries.length === 0 && (
          <div className="px-4 py-3 text-sm text-ink-3">
            {t("settings.timers.running.empty")}
          </div>
        )}
        {entries.map((entry) => (
          <div key={entry.id} className="flex items-center gap-3 px-4 py-2">
            <span className="flex-1 text-sm">
              {entry.kind === "timer"
                ? t("settings.timers.running.timer", {
                    time: clock(entry.remaining_secs),
                  })
                : entry.label}
              {entry.paused ? ` (${t("settings.timers.running.paused")})` : ""}
            </span>
            {entry.kind === "alarm" && (
              <span className="text-xs text-ink-3">
                {t("settings.timers.running.in", {
                  time: clock(entry.remaining_secs),
                })}
              </span>
            )}
            <Button
              variant="danger-ghost"
              size="sm"
              onClick={() => void remove(entry.id)}
            >
              {t("settings.commands.remove")}
            </Button>
          </div>
        ))}
        <div className="flex gap-2 px-4 py-2">
          <Button
            variant="secondary"
            size="sm"
            disabled={entries.length === 0}
            onClick={() => void clearAll()}
          >
            {t("settings.timers.running.clearAll")}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void invoke("stop_ringing")}
          >
            {t("settings.timers.running.stopRinging")}
          </Button>
        </div>
      </SettingsGroup>

      <SettingsGroup
        title={t("settings.timers.ring.title")}
        description={t("settings.timers.ring.description")}
      >
        <SettingContainer
          title={t("settings.timers.ring.sound")}
          description={t("settings.timers.ring.soundDescription")}
          descriptionMode="tooltip"
          grouped={true}
        >
          <Select
            className="w-64"
            value={settings.ring_sound}
            options={soundOptions}
            isClearable={false}
            onChange={(value) =>
              value && void change({ ring_sound: value as RingSound })
            }
          />
        </SettingContainer>
        {settings.ring_sound === "file" && (
          <SettingContainer
            title={t("settings.timers.ring.fileLabel")}
            description={t("settings.timers.ring.fileDescription")}
            descriptionMode="tooltip"
            grouped={true}
          >
            <div className="flex items-center gap-2">
              <span className="text-xs text-ink-3 max-w-60 truncate">
                {settings.ring_file || t("settings.timers.ring.noFile")}
              </span>
              <Button variant="secondary" size="sm" onClick={() => void pickFile()}>
                {t("settings.timers.ring.chooseFile")}
              </Button>
            </div>
          </SettingContainer>
        )}
        <Slider
          value={settings.ring_repeats}
          onChange={(ring_repeats) => changeLater({ ring_repeats })}
          min={1}
          max={20}
          step={1}
          label={t("settings.timers.ring.repeats")}
          description={t("settings.timers.ring.repeatsDescription")}
          formatValue={(v) => `${v}×`}
          grouped={true}
        />
        <Slider
          value={settings.ring_gap_secs}
          onChange={(ring_gap_secs) => changeLater({ ring_gap_secs })}
          min={1}
          max={30}
          step={1}
          label={t("settings.timers.ring.gap")}
          description={t("settings.timers.ring.gapDescription")}
          formatValue={(v) => `${v} s`}
          grouped={true}
        />
        <div className="px-4 py-2">
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void invoke("test_ring")}
          >
            {t("settings.timers.ring.test")}
          </Button>
        </div>
      </SettingsGroup>
    </div>
  );
};
