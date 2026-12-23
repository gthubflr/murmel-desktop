// Kleine Meldungsblase für Sprachbefehle: grün = verstanden, gelb = bitte wiederholen,
// rot = nicht ausführbar. Das Fenster zeigt und versteckt Rust (`win/bubble.rs`).
import { listen } from "@tauri-apps/api/event";

interface BubblePayload {
  kind: "ok" | "repeat" | "fail" | "danger";
  text: string;
}

const element = document.getElementById("bubble");

void listen<BubblePayload>("murmel-bubble", (event) => {
  if (!element) return;
  element.textContent = event.payload.text;
  element.className = `bubble ${event.payload.kind}`;
});
