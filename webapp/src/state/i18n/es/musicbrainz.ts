// Completing a library's albums from MusicBrainz (RFC-032).
import type { TranslationValue } from "..";
import type { musicbrainz as en } from "../en/musicbrainz";

export const musicbrainz: Record<keyof typeof en, TranslationValue> = {
  "mb.detail":
    "Los géneros y las fechas originales que faltan en tus archivos, tomados del lanzamiento que corresponde a cada álbum. Tus archivos nunca se modifican, y una etiqueta siempre prevalece.",
  "mb.givesCredits":
    "Las pistas que una coincidencia empareja con el lanzamiento reciben además los créditos que MusicBrainz conoce de ellas, que se muestran en sus propiedades.",
  "mb.givesCovers":
    "Un álbum sin carátula recibe la portada de su lanzamiento o, en su defecto, la de su grupo de lanzamientos, tomada de Cover Art Archive, cuando allí hay una. Una carátula encontrada en tus archivos siempre la sustituye.",
  "mb.notYours":
    "Solo un propietario o un gestor de esta biblioteca decide qué se completa.",
  "mb.enrol": "Comparar esta biblioteca con MusicBrainz",
  "mb.enrolDetail":
    "El título y el artista de cada álbum se envían a musicbrainz.org, a una solicitud por segundo. No se envía nada sobre ti ni sobre lo que escuchas.",
  "mb.unavailable":
    "Desactivado en este servidor. Un administrador lo permite con WAVEFLOW_MUSICBRAINZ.",
  "mb.fillsNothing":
    "Este servidor no completa ni géneros, ni fechas, ni carátulas, ni créditos: aceptar un álbum no cambia nada por ahora.",
  "mb.autoApply":
    "Este servidor aplica por sí mismo las coincidencias seguras.",
  "mb.filters": "Coincidencias",
  "mb.state.confident": "Seguros",
  "mb.state.pending": "Por revisar",
  "mb.state.applied": "Aplicados",
  "mb.state.rejected": "Rechazados",
  "mb.state.no_match": "Sin resultados",
  "mb.reason.noLongerConfident":
    "Ha cambiado y ya no corresponde con tanta seguridad a este lanzamiento.",
  "mb.reason.datedEarlier":
    "Tus archivos lo fechan antes de la salida de este disco: puede ser otro disco con el mismo título.",
  "mb.status.accepting": {
    one: "Queda {count} álbum aceptado por aplicar.",
    other: "Quedan {count} álbumes aceptados por aplicar.",
  },
  "mb.status.running": "Comparando: {done} de {total} álbumes.",
  "mb.status.unreachable":
    "MusicBrainz no respondió. El resto se consultará más tarde.",
  "mb.status.asked":
    "Solicitado. Empieza en cuanto no haya ningún escaneo en curso.",
  "mb.status.left": {
    one: "{count} álbum aún sin comparar.",
    other: "{count} álbumes aún sin comparar.",
  },
  "mb.status.done": {
    one: "{count} álbum comparado.",
    other: "{count} álbumes comparados.",
  },
  "mb.run": "Comparar ahora",
  "mb.acceptAll": "Aceptar todo",
  "mb.confirmAcceptAll": {
    one: "Confirmar: aceptar {count} álbum",
    other: "Confirmar: aceptar {count} álbumes",
  },
  "mb.empty": "No hay ningún álbum aquí.",
  "mb.more": "Más álbumes",
  "mb.tracks": { one: "{count} pista", other: "{count} pistas" },
  "mb.paired": {
    one: "{paired} de {count} pista asociada",
    other: "{paired} de {count} pistas asociadas",
  },
  "mb.openRelease": "Ver «{title}» en MusicBrainz",
  "mb.gave": "Completa lo que falta con: {facts}",
  "mb.wouldGive": "Se añadiría donde falta: {facts}",
  "mb.credits": "créditos de las pistas",
  "mb.givesNothing": "Nada que completar con este lanzamiento",
  "mb.score": "coincidencia del {score}",
  "mb.namedByFiles": "nombrado por tus archivos",
  "mb.nothingFound": "No se encontró nada en MusicBrainz",
  "mb.outdated": "El álbum ha cambiado desde que se comparó.",
  "mb.accepting": "Aceptado, esperando su turno",
  "mb.accept": "Aceptar",
  "mb.reject": "Rechazar",
  "mb.undo": "Deshacer",
  "mb.retry": "Buscar de nuevo",
  "mb.failed": "No funcionó. Inténtalo de nuevo.",
  "mb.off":
    "MusicBrainz está desactivado para este servidor o esta biblioteca.",
  "mb.unfit":
    "MusicBrainz ya no tiene este lanzamiento, o ninguna de sus pistas está en este álbum. Busca de nuevo para encontrar otro.",
  "mb.unreachable":
    "MusicBrainz no respondió. Inténtalo de nuevo en un momento.",
  "mb.moved": "Este álbum había cambiado mientras tanto. Así está ahora.",
  "mb.kinds": "Lo que se compara",
  "mb.kind.albums": "Álbumes",
  "mb.kind.artists": "Artistas",
  "mb.state.accepted": "Aceptados",
  "mb.artists.detail":
    "Un artista nunca se acepta por sí solo: dos grupos pueden llamarse igual. Lee lo que distingue a este de sus homónimos antes de aceptarlo.",
  "mb.artists.empty": "No hay ningún artista aquí.",
  "mb.artists.more": "Más artistas",
  "mb.artists.evidence": {
    one: "{count} álbum asociado acredita a este artista",
    other: "{count} álbumes asociados acreditan a este artista",
  },
  "mb.artists.byName": "encontrado solo por su nombre",
  "mb.artists.open": "Ver «{name}» en MusicBrainz",
  "mb.artists.acceptCredited": "Aceptar los que tus álbumes avalan",
  "mb.artists.confirmAcceptCredited": {
    one: "Confirmar: aceptar {count} artista",
    other: "Confirmar: aceptar {count} artistas",
  },
  "mb.artists.unfit":
    "MusicBrainz ya no tiene este artista. Busca de nuevo para encontrar otro.",
  "mb.artists.moved":
    "Este artista había cambiado mientras tanto. Así está ahora. Si sus archivos han cambiado, búscalo de nuevo.",
  "mb.artists.batchMoved":
    "Los artistas que avalan tus álbumes han cambiado mientras tanto. Comprueba el número y confirma de nuevo.",
};
