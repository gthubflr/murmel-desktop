import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { Input } from "../../ui/Input";
import { COMMANDS } from "@/lib/commandsHelp";

/** Liste der Sprachbefehle mit Filter (Name, Beispiel oder Wirkung). */
export const CommandList: React.FC = () => {
  const { t } = useTranslation();
  const [filter, setFilter] = useState("");
  const needle = filter.trim().toLowerCase();
  const shown = COMMANDS.filter(
    (c) =>
      !needle ||
      [c.group, c.what, ...c.say].some((text) => text.toLowerCase().includes(needle)),
  );

  return (
    <SettingsGroup
      title={t("settings.about.commandList.title")}
      description={t("settings.about.commandList.description")}
    >
      <div className="px-4 py-3">
        <Input
          type="text"
          className="w-full"
          placeholder={t("settings.about.commandList.filter")}
          aria-label={t("settings.about.commandList.filter")}
          value={filter}
          autoComplete="off"
          spellCheck={false}
          onChange={(e) => setFilter(e.target.value)}
        />
      </div>
      {shown.length === 0 && (
        <p className="px-4 pb-3 text-sm text-ink-3">
          {t("settings.about.commandList.empty")}
        </p>
      )}
      {shown.map((c) => (
        <div key={c.say[0]} className="px-4 py-2">
          <p className="text-sm font-semibold">
            {c.say.map((s) => `„${s}“`).join(", ")}
          </p>
          <p className="text-xs text-ink-3">
            {c.group}: {c.what}
          </p>
        </div>
      ))}
    </SettingsGroup>
  );
};
