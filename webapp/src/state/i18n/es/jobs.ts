// A library's requests and the workers that fetch them (RFC-033).
import type { TranslationValue } from "..";
import type { jobs as en } from "../en/jobs";

export const jobs: Record<keyof typeof en, TranslationValue> = {
  "jobs.detail":
    "Lo que los miembros piden para esta biblioteca, y los workers que lo consiguen.",
  "jobs.notYours":
    "Solo los propietarios y gestores de esta biblioteca deciden sus solicitudes.",
  "jobs.kind.release": "Álbumes y otros lanzamientos",
  "jobs.policy.title": "Pedir discos",
  "jobs.policy.detail":
    "Si los miembros de esta biblioteca pueden pedir música que no tiene, y si cada solicitud espera por ti.",
  "jobs.policy.off": "Desactivado: nadie puede pedir",
  "jobs.policy.manual": "Cada solicitud espera una aprobación",
  "jobs.policy.auto":
    "En cola de inmediato cuando la solicitud indica su edición",
  "jobs.policy.error": "No se pudo guardar la elección.",
  "jobs.grants.title": "Workers en esta biblioteca",
  "jobs.grants.detail":
    "Un worker solo hace aquí lo que tú le concedes, entre lo que declaró. Nada se concede hasta que lo marques.",
  "jobs.grants.error": "No se pudo guardar la concesión.",
  "jobs.grants.none":
    "No hay ningún worker registrado en este servidor. Los registra un administrador.",
  "jobs.grants.disabled": "desactivado por un administrador",
  "jobs.grants.of": "Lo que {name} puede hacer en esta biblioteca",
  "jobs.grants.notInForce": "sin efecto por ahora",
  "jobs.grants.declaresNothing":
    "No ha declarado nada que se le pueda conceder.",
  "jobs.capability.acquireRelease": "Conseguir álbumes y otros lanzamientos",
  "jobs.capability.acquireRecording": "Conseguir grabaciones sueltas",
  "jobs.capability.acquireClip": "Conseguir videoclips",
  "jobs.capability.catalogRead": "Leer el catálogo de esta biblioteca",
  "jobs.capability.audioRead": "Leer el audio de esta biblioteca",
  "jobs.capability.deliver": "Entregar archivos a esta biblioteca",
  "jobs.capability.requestCreate": "Proponer sus propias solicitudes",
  "jobs.state.pending": "Por decidir",
  "jobs.state.queued": "En cola",
  "jobs.state.claimed": "En curso",
  "jobs.state.delivering": "Entregando",
  "jobs.state.publishing": "Publicando",
  "jobs.state.blocked": "Detenido",
  "jobs.state.succeeded": "Hecho",
  "jobs.state.notFound": "No encontrado",
  "jobs.state.failed": "Fallido",
  "jobs.state.refused": "Rechazado",
  "jobs.state.cancelled": "Cancelado",
  "jobs.state.expired": "Intentos agotados",
  "jobs.state.merged": "Fusionado",
  "jobs.phase.searching": "buscando",
  "jobs.phase.downloading": "descargando",
  "jobs.phase.converting": "convirtiendo",
  "jobs.phase.delivering": "entregando",
  "jobs.blocked.finalPathTaken":
    "Otro archivo ya tiene el nombre que tomaría uno de sus archivos.",
  "jobs.blocked.fileMissing": "Uno de sus archivos ya no está.",
  "jobs.blocked.unreadable":
    "Uno de sus archivos no se puede leer como música.",
  "jobs.blocked.fileChanged": "Uno de sus archivos ya no es el que se entregó.",
  "jobs.blocked.diskError": "El disco rechazó uno de sus archivos.",
  "jobs.blocked.serverError": "El servidor falló al escribir sus pistas.",
  "jobs.error.unavailable": "El worker no pudo encontrarlo.",
  "jobs.error.qualityUnavailable":
    "No disponible en una calidad que el worker acepte.",
  "jobs.error.rejectedContent": "Lo que encontró el worker no era este disco.",
  "jobs.error.timedOut": "Al worker se le acabó el tiempo.",
  "jobs.error.internal": "El worker falló.",
  "jobs.error.publicationAbandoned": "Se abandonó su publicación.",
  "jobs.error.editionUnknown": "MusicBrainz no conoce la edición solicitada.",
  "jobs.error.editionNotInGroup":
    "La edición solicitada pertenece a otro disco.",
  "jobs.someone": "un antiguo miembro",
  "jobs.untitled": "Solicitud sin título",
  "jobs.askedBy": "Pedido por {names}",
  "jobs.nobodyLeft": "Ya nadie lo pide",
  "jobs.editionNamed": "La solicitud indica su edición.",
  "jobs.heldBy": "con {name}",
  "jobs.attempt": "intento {count}",
  "jobs.progress": "Progreso de {title}",
  "jobs.delivered": {
    one: "{delivered} de {count} pista entregada",
    other: "{delivered} de {count} pistas entregadas",
  },
  "jobs.missing": {
    one: "Falta {count} pista",
    other: "Faltan {count} pistas",
  },
  "jobs.approve": "Aprobar",
  "jobs.refuse": "Rechazar",
  "jobs.cancel": "Detener",
  "jobs.retry": "Reintentar",
  "jobs.abandon": "Abandonar",
  "jobs.confirm": "Haz clic de nuevo para confirmar",
  "jobs.toDecide": "Por decidir",
  "jobs.running": "En curso",
  "jobs.done": "Terminadas",
  "jobs.none": "Nadie ha pedido nada para esta biblioteca todavía.",
  "jobs.incomplete":
    "Algunas solicitudes no se pudieron leer. Abajo puede faltar una solicitud por decidir o una publicación detenida.",
  "jobs.cut":
    "En las listas de abajo pueden faltar solicitudes anteriores. Están en «Solicitudes anteriores», debajo de las listas.",
  "jobs.older": "Solicitudes anteriores",
  "jobs.olderFailed": "No se pudieron leer las solicitudes anteriores.",
  "jobs.actionFailed": "No se pudo hacer.",
  "jobs.catalogueDown":
    "No se puede consultar MusicBrainz ahora. Inténtalo de nuevo en un momento.",
  "jobs.changed": "Esta solicitud ya había cambiado.",
  "jobs.abandonRunning":
    "Sus archivos todavía se están retirando. La lista indicará cuándo termine.",
  "jobs.abandonAgain":
    "Esta vez no se pudo abandonar del todo. Abandónala de nuevo.",
  "jobs.namedEditionRefused":
    "La edición que indica esta solicitud no se puede conseguir: MusicBrainz no la conoce, o pertenece a otro disco. La solicitud solo se puede rechazar.",
  "jobs.edition.title": "Edición de {title}",
  "jobs.edition.close": "Cerrar",
  "jobs.edition.detail":
    "Un disco existe en varias ediciones, cada una con sus pistas. El worker conseguirá la que elijas y ninguna otra.",
  "jobs.edition.none":
    "MusicBrainz no lista ninguna edición de este disco con ese título. Pega una abajo.",
  "jobs.edition.paste":
    "¿No aparece? Pega la dirección o el identificador de un lanzamiento de MusicBrainz",
  "jobs.edition.pasteUnread": "Eso no es un lanzamiento de MusicBrainz.",
  "jobs.edition.otherRecord":
    "Esta edición pertenece a otro disco distinto del solicitado.",
  "jobs.edition.unknown": "MusicBrainz no conoce ese lanzamiento.",
  "jobs.edition.refused":
    "Esta edición no se puede conseguir tal como está listada.",
  "jobs.edition.conflict":
    "No se ha podido aprobar esta edición: la solicitud ha cambiado entretanto, u otra solicitud ya nombra esta edición.",
  "jobs.edition.approve": "Aprobar con esta edición",
};
