// What a member asks a library for (RFC-033).
import type { TranslationValue } from "..";
import type { requests as en } from "../en/requests";

export const requests: Record<keyof typeof en, TranslationValue> = {
  "requests.title": "Mis solicitudes",
  "requests.detail":
    "Los discos que pediste a este servidor y qué fue de cada solicitud.",
  "requests.section": "¿No está en tu biblioteca?",
  "requests.sectionDetail":
    "Busca un disco en MusicBrainz por su título, y por su artista para acotar, y pide a la biblioteca uno que no tenga.",
  "requests.look": "Buscar en MusicBrainz",
  "requests.recordTitle": "Título del disco",
  "requests.recordArtist": "Artista (opcional)",
  "requests.setAside": {
    one: "{count} disco se parece a uno que la biblioteca ya tiene y no se lista.",
    other:
      "{count} discos se parecen a otros que la biblioteca ya tiene y no se listan.",
  },
  "requests.showAll": "Listarlos de todos modos",
  "requests.libraryUnread":
    "No se pudo preguntar a la biblioteca qué tiene ya, así que no se aparta nada. Busca de nuevo para preguntárselo.",
  "requests.looking": "Preguntando a MusicBrainz…",
  "requests.lookFailed":
    "Ahora no se puede preguntar a MusicBrainz. Vuelve a intentarlo en un momento.",
  "requests.nothingElse":
    "MusicBrainz no lista para esta búsqueda nada que la biblioteca no tenga ya.",
  "requests.offline":
    "Ahora no hay ningún worker en línea: una solicitud espera hasta que haya uno.",
  "requests.ask": "Solicitar",
  "requests.dialogTitle": "Solicitar {title}",
  "requests.note": "Una nota para quien decide",
  "requests.noteHint": "Opcional. Qué edición prefieres, por ejemplo.",
  "requests.send": "Enviar la solicitud",
  "requests.mine": "Ver mis solicitudes",
  "requests.error.off": "Esta biblioteca ya no acepta solicitudes.",
  "requests.error.already": "Ya has solicitado este disco.",
  "requests.error.limit":
    "Tienes en esta biblioteca tantas solicitudes en curso como se permite. Espera a que terminen algunas o retira una.",
  "requests.error.failed": "No se pudo enviar la solicitud.",
  "requests.error.unanswered":
    "El servidor no respondió a tiempo y puede que la solicitud se haya registrado. Revisa tus solicitudes antes de enviarla de nuevo.",
  "requests.state.pending": "Pendiente de aprobación",
  "requests.state.queued": "Aprobada, a la espera de un worker",
  "requests.state.claimed": "Obteniéndose",
  "requests.state.delivering": "Entregándose",
  "requests.state.publishing": "Añadiéndose a la biblioteca",
  "requests.state.succeeded": "Añadido a la biblioteca",
  "requests.state.notFound": "No encontrado",
  "requests.state.failed": "Falló",
  "requests.state.refused": "Rechazada",
  "requests.state.cancelled": "Cancelada",
  "requests.state.expired": "Abandonada",
  "requests.state.merged": "Unida a otra solicitud",
  "requests.state.withdrawn": "Retirada",
  "requests.none": "Todavía no has solicitado nada.",
  "requests.search": "Buscar un disco",
  "requests.withdraw": "Retirar",
  "requests.withdrawFailed": "No se pudo retirar la solicitud.",
  "requests.inLibrary": "en {library}",
  "requests.yourNote": "Tu nota: {note}",
};
