import { useMemo, useState } from "react";

export interface PickerItem {
  code: string;
  label: string;
}

/** Sprachauswahl mit Suchfeld: Liste alphabetisch nach Namen, Filter nach Name oder Code. */
export function LanguagePicker({
  label,
  value,
  items,
  onChange,
  filterPlaceholder,
  noMatch,
  ui,
}: {
  label: string;
  value: string;
  items: PickerItem[];
  onChange: (code: string) => void;
  filterPlaceholder: string;
  noMatch: string;
  ui: string;
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const current = items.find((i) => i.code === value);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return items
      .filter((i) => !q || i.label.toLowerCase().includes(q) || i.code.toLowerCase().includes(q))
      .sort((a, b) => a.label.localeCompare(b.label, ui));
  }, [items, query, ui]);

  return (
    <div className="tr-field tr-picker">
      <span>{label}</span>
      <button
        type="button"
        className="tr-picker-btn"
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => {
          setQuery("");
          setOpen(!open);
        }}
      >
        <span>{current?.label ?? value}</span>
        <span aria-hidden="true">▾</span>
      </button>
      {open && (
        <>
          <div className="tr-picker-backdrop" onClick={() => setOpen(false)} />
          <div className="tr-picker-pop">
            <input
              autoFocus
              type="search"
              value={query}
              placeholder={filterPlaceholder}
              aria-label={filterPlaceholder}
              onChange={(e) => setQuery(e.target.value)}
            />
            <ul role="listbox">
              {shown.map((i) => (
                <li key={i.code}>
                  <button
                    type="button"
                    role="option"
                    aria-selected={i.code === value}
                    className={i.code === value ? "on" : ""}
                    onClick={() => {
                      onChange(i.code);
                      setOpen(false);
                    }}
                  >
                    {i.label}
                  </button>
                </li>
              ))}
              {shown.length === 0 && <li className="tr-note">{noMatch}</li>}
            </ul>
          </div>
        </>
      )}
    </div>
  );
}
