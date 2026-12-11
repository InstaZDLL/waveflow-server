// External workers (RFC-033).
import type { TranslationValue } from "..";
import type { workers as en } from "../en/workers";

export const workers: Record<keyof typeof en, TranslationValue> = {
  "workers.panel": "Worker",
  "workers.detail":
    "Programme, die Sie neben dem Server betreiben, jedes mit einem eigenen Token. Die Registrierung erlaubt ihm nur, sich vorzustellen: Was es in einer Bibliothek darf, gewähren deren Eigentümer.",
  "workers.off":
    "WAVEFLOW_WORKERS ist aus: Worker lassen sich registrieren, aber keiner kann sich verbinden, bis es eingeschaltet ist.",
  "workers.name": "Name des Workers",
  "workers.description": "Wofür er dient (optional)",
  "workers.register": "Registrieren",
  "workers.nameTaken": "Ein anderer Worker trägt diesen Namen bereits.",
  "workers.error": "Der Worker konnte nicht gespeichert werden.",
  "workers.tokenOnce":
    "Kopieren Sie jetzt das Token von {name}. Es wird nur einmal angezeigt:",
  "workers.none": "Kein Worker registriert.",
  "workers.disabled": "deaktiviert",
  "workers.neverSeen": "Nie verbunden",
  "workers.lastSeen": "Zuletzt verbunden {when}",
  "workers.noProtocol": "spricht kein Protokoll, das dieser Server kennt",
  "workers.notSinceToken": "seit dem neuen Token nicht verbunden",
  "workers.capabilities": "Erkannt: {list}",
  "workers.rotate": "Neues Token",
  "workers.delete": "Löschen",
  "workers.deleteConfirm": "{name} endgültig löschen",
};
