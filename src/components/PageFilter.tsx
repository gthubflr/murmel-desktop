import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Input } from "./ui/Input";

interface PageFilterProps {
  /** Ohne Filter (z. B. bei der Modelltabelle, die selbst scrollt). */
  enabled?: boolean;
  children: React.ReactNode;
}

/**
 * Suchfeld über dem Inhalt einer Einstellungsseite. Es blendet in allen `SettingsGroup`s die
 * Zeilen aus, die nicht zu den Suchwörtern passen (alle Wörter müssen vorkommen, Groß- und
 * Kleinschreibung egal). Passt der Titel einer Gruppe, bleibt sie ganz sichtbar.
 */
export const PageFilter: React.FC<PageFilterProps> = ({ enabled = true, children }) => {
  const { t } = useTranslation();
  const [filter, setFilter] = useState("");
  const [empty, setEmpty] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const root = rootRef.current;
    if (!root || !enabled) return;
    const words = filter.trim().toLowerCase().split(/\s+/).filter(Boolean);

    const apply = () => {
      const groups = root.querySelectorAll<HTMLElement>("[data-sgroup]");
      let anyVisible = false;
      groups.forEach((group) => {
        const body = group.querySelector<HTMLElement>("[data-sgroup-body]");
        const items = body ? (Array.from(body.children) as HTMLElement[]) : [];
        const title = (group.querySelector("h2")?.textContent ?? "").toLowerCase();
        const matches = (text: string) => words.every((word) => text.includes(word));
        const groupMatches = words.length > 0 && matches(title);
        let visible = 0;
        items.forEach((item) => {
          const show =
            words.length === 0 ||
            groupMatches ||
            matches(`${title} ${(item.textContent ?? "").toLowerCase()}`);
          item.style.display = show ? "" : "none";
          if (show) visible += 1;
        });
        const showGroup = words.length === 0 || visible > 0;
        group.style.display = showGroup ? "" : "none";
        if (showGroup) anyVisible = true;
      });
      setEmpty(words.length > 0 && groups.length > 0 && !anyVisible);
    };

    apply();
    // Die Seite lädt Inhalte nach (Listen, Geräte): bei jeder Änderung neu anwenden.
    let frame = 0;
    const observer = new MutationObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(apply);
    });
    observer.observe(root, { childList: true, subtree: true, characterData: true });
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, [filter, enabled]);

  if (!enabled) return <>{children}</>;

  return (
    <div className="w-full flex flex-col items-center gap-4">
      <div className="max-w-3xl w-full mx-auto">
        <Input
          type="search"
          className="w-full"
          placeholder={t("settings.filter.placeholder")}
          aria-label={t("settings.filter.placeholder")}
          value={filter}
          autoComplete="off"
          spellCheck={false}
          onChange={(e) => setFilter(e.target.value)}
        />
      </div>
      <div ref={rootRef} className="w-full flex flex-col items-center gap-4">
        {children}
        {empty && (
          <p className="max-w-3xl w-full mx-auto px-4 text-sm text-ink-3">
            {t("settings.filter.empty")}
          </p>
        )}
      </div>
    </div>
  );
};
