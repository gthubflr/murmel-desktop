import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { COMMANDS } from "@/lib/commandsHelp";

/** Liste der Sprachbefehle mit Filter (Name, Beispiel oder Wirkung). */
export const CommandList: React.FC = () => {
  const { t } = useTranslation();
  const shown = COMMANDS;

  return (
    <SettingsGroup
      title={t("settings.about.commandList.title")}
      description={t("settings.about.commandList.description")}
    >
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
