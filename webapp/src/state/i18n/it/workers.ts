// External workers (RFC-033).
import type { TranslationValue } from "..";
import type { workers as en } from "../en/workers";

export const workers: Record<keyof typeof en, TranslationValue> = {
  "workers.panel": "Worker",
  "workers.detail":
    "Programmi che esegui accanto al server, ognuno con il proprio token. Registrarne uno gli permette solo di presentarsi: ciò che può fare in una libreria lo concedono i suoi proprietari.",
  "workers.off":
    "WAVEFLOW_WORKERS è disattivato: i worker si possono registrare, ma nessuno può connettersi finché non viene attivato.",
  "workers.name": "Nome del worker",
  "workers.description": "A cosa serve (facoltativo)",
  "workers.register": "Registra",
  "workers.nameTaken": "Un altro worker ha già questo nome.",
  "workers.error": "Impossibile salvare il worker.",
  "workers.tokenOnce":
    "Copia ora il token di {name}. Viene mostrato una sola volta:",
  "workers.none": "Nessun worker registrato.",
  "workers.disabled": "disattivato",
  "workers.neverSeen": "Mai connesso",
  "workers.lastSeen": "Ultima connessione {when}",
  "workers.noProtocol": "non parla alcun protocollo noto a questo server",
  "workers.notSinceToken": "non connesso dal nuovo token",
  "workers.capabilities": "Riconosciute: {list}",
  "workers.rotate": "Nuovo token",
  "workers.delete": "Elimina",
  "workers.deleteConfirm": "Elimina {name} definitivamente",
};
