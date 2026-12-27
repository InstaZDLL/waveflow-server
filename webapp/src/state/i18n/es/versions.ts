// The versions of a track, and a library's duplicates (RFC-036).
import type { TranslationValue } from "..";
import type { versions as en } from "../en/versions";

export const versions: Record<keyof typeof en, TranslationValue> = {
  "versions.mark": { one: "{count} versión", other: "{count} versiones" },
  "versions.title": "Versiones",
  "versions.note":
    "La misma grabación en varios archivos. Uno de ellos representa la pista allí donde se lista; los demás siguen pudiendo reproducirse por sus propios enlaces y en las listas que los contienen.",
  "versions.standing": "Mostrada",
  "versions.pinned": "Fijada",
  "versions.received": "Recibida",
  "versions.filed": "En el disco",
  "versions.pin": "Mostrar esta",
  "versions.unpin": "Desfijar",
  "versions.pinFailed": "No se pudo guardar la elección.",
  "versions.loadError": "No se pudieron cargar las versiones.",
  "duplicates.total": {
    one: "{count} pista con varias versiones",
    other: "{count} pistas con varias versiones",
  },
  "duplicates.nothing": "Ninguna pista tiene varias versiones.",
  "duplicates.note":
    "Cada grupo es una grabación presente en varios archivos. Fijar una versión la convierte en la que muestran todas las listas. Aquí solo se puede eliminar un archivo recibido por el servidor, nunca uno colocado en el disco, y nunca la última versión de una pista.",
  "duplicates.notYours":
    "Solo los propietarios y gestores de una biblioteca ven sus duplicados.",
  "duplicates.exact": "Mismos bytes",
  "duplicates.more": "Mostrar más",
  "duplicates.delete": "Eliminar archivo",
  "duplicates.confirmTitle": "¿Eliminar este archivo?",
  "duplicates.confirmBody":
    "El archivo y su pista se eliminan y no se restauran. El mismo archivo enviado de nuevo sería una pista nueva.",
  "duplicates.cost":
    "Se van con él, entre todas las cuentas: {list}. No se trasladan a la versión que queda.",
  "duplicates.cost.favorites": {
    one: "{count} favorito",
    other: "{count} favoritos",
  },
  "duplicates.cost.ratings": {
    one: "{count} valoración",
    other: "{count} valoraciones",
  },
  "duplicates.cost.playlists": {
    one: "{count} entrada de lista",
    other: "{count} entradas de lista",
  },
  "duplicates.costNone":
    "No hay nada puesto en esta versión: ni favorito, ni valoración, ni entrada de lista.",
  "duplicates.blocked.last":
    "Es la única versión de su pista. No se elimina desde aquí.",
  "duplicates.blocked.upload":
    "Hay un envío del mismo archivo en curso. Inténtelo de nuevo cuando termine.",
  "duplicates.blocked.expired":
    "Un envío del mismo archivo ha caducado. La eliminación lo limpia primero, y se rechaza si no lo consigue.",
  "duplicates.blocked.publishing":
    "Un worker está publicando este archivo. Inténtelo de nuevo cuando termine.",
  "duplicates.confirm": "Eliminar",
  "duplicates.deleted": "Eliminado.",
  "duplicates.took": "Se fueron con él: {list}.",
  "duplicates.deletedPending":
    "La pista está eliminada. El disco aún no ha soltado el archivo; el servidor lo intentará de nuevo por sí mismo.",
  "duplicates.deletedLeft":
    "La pista está eliminada. El archivo ya no es de los que el servidor puede retirar, y permanece en el disco.",
  "duplicates.refused":
    "No eliminado: la biblioteca se está escaneando, es la última versión o el archivo está en uso. Inténtelo de nuevo en un momento.",
  "duplicates.unavailable":
    "El disco no respondió. No se eliminó nada; inténtelo de nuevo.",
  "duplicates.gone":
    "Este archivo ya no se puede eliminar desde aquí: ha desaparecido o ya no es el archivo que recibió el servidor.",
  "duplicates.failed": "No se pudo eliminar el archivo.",
  "duplicates.previewFailed":
    "No se pudo leer lo que se llevaría la eliminación.",
};
