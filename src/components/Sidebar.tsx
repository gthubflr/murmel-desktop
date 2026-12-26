import React from "react";
import { useTranslation } from "react-i18next";
import {
  AlarmClock,
  Archive,
  Cog,
  FlaskConical,
  History,
  Info,
  Languages,
  Mic,
  SlidersHorizontal,
  Sparkles,
  Cpu,
} from "lucide-react";
import { type as osType } from "@tauri-apps/plugin-os";
import MurmelLogo from "./icons/MurmelLogo";
import { useSettings } from "../hooks/useSettings";
import {
  GeneralSettings,
  AdvancedSettings,
  HistorySettings,
  AboutSettings,
  PostProcessingSettings,
  ModelsSettings,
} from "./settings";
import { CommandsSettings } from "./settings/commands/CommandsSettings";
import { BackupSettings } from "./settings/backup/BackupSettings";
import { TimersSettings } from "./settings/timers/TimersSettings";
import { TranslateSettings } from "./settings/translate/TranslateSettings";

export type SidebarSection = keyof typeof SECTIONS_CONFIG;

interface IconProps {
  width?: number | string;
  height?: number | string;
  size?: number | string;
  className?: string;
  [key: string]: any;
}

interface SectionConfig {
  labelKey: string;
  icon: React.ComponentType<IconProps>;
  /** `null` when App renders the section itself (Debug, with its handlers). */
  component: React.ComponentType | null;
  enabled: (settings: any) => boolean;
}

export const SECTIONS_CONFIG = {
  general: {
    labelKey: "sidebar.general",
    icon: SlidersHorizontal,
    component: GeneralSettings,
    enabled: () => true,
  },
  history: {
    labelKey: "sidebar.history",
    icon: History,
    component: HistorySettings,
    enabled: () => true,
  },
  models: {
    labelKey: "sidebar.models",
    icon: Cpu,
    component: ModelsSettings,
    enabled: () => true,
  },
  commands: {
    labelKey: "sidebar.commands",
    icon: Mic,
    component: CommandsSettings,
    // Sprachbefehle gibt es nur unter Windows (und in der Android-App).
    enabled: () => osType() === "windows",
  },
  translate: {
    labelKey: "sidebar.translate",
    icon: Languages,
    component: TranslateSettings,
    // Übersetzung (Sprache und Text) gibt es unter Windows und in der Android-App.
    enabled: () => osType() === "windows",
  },
  timers: {
    labelKey: "sidebar.timers",
    icon: AlarmClock,
    component: TimersSettings,
    // Timer und Wecker verwaltet Murmel selbst nur unter Windows.
    enabled: () => osType() === "windows",
  },
  backup: {
    labelKey: "sidebar.backup",
    icon: Archive,
    component: BackupSettings,
    enabled: () => true,
  },
  advanced: {
    labelKey: "sidebar.advanced",
    icon: Cog,
    component: AdvancedSettings,
    enabled: () => true,
  },
  postprocessing: {
    labelKey: "sidebar.postProcessing",
    icon: Sparkles,
    component: PostProcessingSettings,
    enabled: (settings) => settings?.post_process_enabled ?? false,
  },
  debug: {
    labelKey: "sidebar.debug",
    icon: FlaskConical,
    component: null,
    enabled: (settings) => settings?.debug_mode ?? false,
  },
  about: {
    labelKey: "sidebar.about",
    icon: Info,
    component: AboutSettings,
    enabled: () => true,
  },
} as const satisfies Record<string, SectionConfig>;

interface SidebarProps {
  activeSection: SidebarSection;
  onSectionChange: (section: SidebarSection) => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeSection,
  onSectionChange,
}) => {
  const { t } = useTranslation();
  const { settings } = useSettings();

  const availableSections = Object.entries(SECTIONS_CONFIG)
    .filter(([_, config]) => config.enabled(settings))
    .map(([id, config]) => ({ id: id as SidebarSection, ...config }));

  return (
    <div className="flex flex-col w-40 h-full border-e border-line items-center px-2">
      <MurmelLogo width={120} className="m-4" />
      <div className="flex flex-col w-full items-center gap-1 pt-2 border-t border-line">
        {availableSections.map((section) => {
          const Icon = section.icon;
          const isActive = activeSection === section.id;

          return (
            <div
              key={section.id}
              className={`flex gap-2 items-center p-2 w-full rounded-lg cursor-pointer transition-colors ${
                isActive
                  ? "bg-logo-primary/80"
                  : "hover:bg-line hover:opacity-100 opacity-85"
              }`}
              onClick={() => onSectionChange(section.id)}
            >
              <Icon width={24} height={24} className="shrink-0" />
              <p
                className="text-sm font-medium truncate"
                title={t(section.labelKey)}
              >
                {t(section.labelKey)}
              </p>
            </div>
          );
        })}
      </div>
    </div>
  );
};
