import assert from "node:assert/strict";
import { withTypedLists, type MurmelSettings } from "./murmel";

// Beim Speichern bereinigt Rust die Listen (halb ausgefüllte Zeilen fallen weg). Die Oberfläche muss
// die Listen aber so zeigen, wie getippt wurde, sonst verschwindet eine Zeile, sobald man vom
// Namensfeld ins nächste Feld wechselt.
const saved = {
  links: [],
  key_links: [],
  shellys: [],
  kasas: [],
  kasa_auth: "Wort",
  keyword: "Computer",
} as unknown as MurmelSettings;

const typed = {
  ...saved,
  links: [{ name: "Arbeit", target: "" }],
  key_links: [{ name: "Equalizer", target: "" }],
  shellys: [{ id: "", name: "Flur", password: "" }],
  kasas: [{ name: "Stehlampe", mac: "", ip: "" }],
  kasa_auth: "Wort ",
} as unknown as MurmelSettings;

const shown = withTypedLists(saved, typed);

assert.deepEqual(shown.kasas, typed.kasas, "halb ausgefüllte Steckdose bleibt");
assert.deepEqual(shown.shellys, typed.shellys, "halb ausgefülltes Licht bleibt");
assert.deepEqual(shown.links, typed.links, "halbe Verknüpfung bleibt");
assert.deepEqual(shown.key_links, typed.key_links, "halbes Tastenkürzel bleibt");
// Einfache Werte kommen bereinigt zurück.
assert.equal(shown.kasa_auth, "Wort");
assert.equal(shown.keyword, "Computer");

console.log("murmel.test.ts: ok");
