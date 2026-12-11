// External workers (RFC-033).
import type { TranslationValue } from "..";
import type { workers as en } from "../en/workers";

export const workers: Record<keyof typeof en, TranslationValue> = {
  "workers.panel": "Workers",
  "workers.detail":
    "Programas que ejecuta junto al servidor, cada uno con su propio token. Registrar uno solo le permite presentarse: lo que puede hacer en una biblioteca lo conceden sus propietarios.",
  "workers.off":
    "WAVEFLOW_WORKERS está desactivado: se pueden registrar workers, pero ninguno puede conectarse hasta que se active.",
  "workers.name": "Nombre del worker",
  "workers.description": "Para qué sirve (opcional)",
  "workers.register": "Registrar",
  "workers.nameTaken": "Otro worker ya tiene ese nombre.",
  "workers.error": "No se pudo guardar el worker.",
  "workers.tokenOnce":
    "Copie ahora el token de {name}. Solo se muestra una vez:",
  "workers.none": "Ningún worker registrado.",
  "workers.disabled": "desactivado",
  "workers.neverSeen": "Nunca conectado",
  "workers.lastSeen": "Última conexión {when}",
  "workers.noProtocol": "no habla ningún protocolo que conozca este servidor",
  "workers.notSinceToken": "sin conexión desde su nuevo token",
  "workers.capabilities": "Reconocidas: {list}",
  "workers.rotate": "Nuevo token",
  "workers.delete": "Eliminar",
  "workers.deleteConfirm": "Eliminar {name} definitivamente",
};
