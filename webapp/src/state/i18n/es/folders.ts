// Folders, filing and uploads.
import type { TranslationValue } from "..";
import type { folders as en } from "../en/folders";

export const folders: Record<keyof typeof en, TranslationValue> = {
  "folders.count": {
    one: "{count} carpeta creada en esta biblioteca",
    other: "{count} carpetas creadas en esta biblioteca",
  },
  "folders.where": "Ruta de la carpeta",
  "folders.subfolders": "Carpetas",
  "folders.noLibrary": "Esta cuenta no tiene ninguna biblioteca disponible.",
  "folders.none": "Todavía no se ha creado ninguna carpeta en esta biblioteca.",
  "folders.system": "Gestionada por WaveFlow",
  "folders.systemNote":
    "Por clasificar reúne todas las pistas que no están en ninguna carpeta. WaveFlow la gestiona por sí mismo: no cuenta entre las carpetas de arriba y no se puede renombrar, mover ni eliminar.",
  "filed.unfiled": "Por clasificar",
  "filed.automatic": "Automática",
  "filed.topLevel": "Nivel superior",
  "filed.here": "Aquí ahora",
  "filed.destinations": "Carpetas disponibles",
  "filed.loadError": "No se pudieron cargar las carpetas.",
  "filed.moveFailed": "No se pudo mover. Vuelve a intentarlo.",
  "filed.moveTrack": "Mover “{title}” a una carpeta",
  "filed.moveFolder": "Mover “{name}”",
  "filed.note":
    "Carpetas que solo existen en WaveFlow. Clasificar una pista aquí no mueve ningún archivo.",
  "filed.newFolder": "Nueva carpeta",
  "filed.name": "Nombre de la carpeta",
  "filed.renameLabel": "Nuevo nombre",
  "filed.create": "Crear",
  "filed.save": "Guardar",
  "filed.cancel": "Cancelar",
  "filed.rename": "Renombrar",
  "filed.move": "Mover…",
  "filed.delete": "Eliminar",
  "filed.confirmDelete":
    "¿Eliminar “{name}” y sus subcarpetas? Sus pistas vuelven a Por clasificar; no se toca ningún archivo.",
  "filed.created": "Se creó “{name}”.",
  "filed.renamed": "Renombrada como “{name}”.",
  "filed.deleted": {
    one: "Carpeta eliminada: {count} pista vuelve a Por clasificar.",
    other: "Carpeta eliminada: {count} pistas vuelven a Por clasificar.",
  },
  "filed.filed": {
    one: "{count} pista clasificada en {folder}.",
    other: "{count} pistas clasificadas en {folder}.",
  },
  "filed.folderMoved": "Se movió “{name}”.",
  "filed.nameTaken": "Aquí ya hay una carpeta con ese nombre.",
  "filed.refused":
    "No se puede colocar esa carpeta ahí. Revisa su nombre y comprueba si la estructura tiene demasiados niveles o entradas.",
  "filed.failed": "No funcionó. Vuelve a intentarlo.",
  "filed.missing": "Esta carpeta ya no existe.",
  "filed.empty": "Todavía no hay nada clasificado aquí.",
  "filed.allFiled": "Todas las pistas están clasificadas.",
  "filed.uploadHere": "Subir aquí",
  "filed.unfiledNote":
    "Todas las pistas que aún no están en ninguna carpeta. WaveFlow gestiona esta lista por sí mismo: una pista sale de ella en cuanto se clasifica, y la lista no se puede renombrar ni eliminar. Para clasificar una pista, abre su menú y elige “Mover a una carpeta…”.",
  "filed.unfiledNoteReader":
    "Todas las pistas que aún no están en ninguna carpeta. WaveFlow gestiona esta lista por sí mismo: una pista sale de ella en cuanto se clasifica.",
  "fromDisk.action": "Clasificar según las carpetas del disco",
  "fromDisk.explain":
    "WaveFlow recreará las carpetas en las que está tu música en el disco y clasificará en ellas las pistas de «Por clasificar».",
  "fromDisk.noFile": "No se modifica ningún archivo del disco.",
  "fromDisk.kept":
    "Las pistas que ya están en una carpeta se quedan donde están.",
  "fromDisk.again":
    "Vuelve a ejecutarlo más tarde para clasificar pistas nuevas: las carpetas creadas se reutilizan, aunque se hayan renombrado o movido.",
  "fromDisk.confirm": "Clasificar las pistas",
  "fromDisk.close": "Cerrar",
  "fromDisk.running": "Clasificando…",
  "fromDisk.filed": {
    one: "{count} pista clasificada.",
    other: "{count} pistas clasificadas.",
  },
  "fromDisk.created": {
    one: "{count} carpeta creada.",
    other: "{count} carpetas creadas.",
  },
  "fromDisk.leftAtRoot": {
    one: "{count} pista en la raíz de la biblioteca se queda en «Por clasificar».",
    other:
      "{count} pistas en la raíz de la biblioteca se quedan en «Por clasificar».",
  },
  "fromDisk.leftExcluded": {
    one: "{count} pista de una carpeta Clips o archivo recibido se queda en «Por clasificar».",
    other:
      "{count} pistas de carpetas Clips o archivos recibidos se quedan en «Por clasificar».",
  },
  "fromDisk.leftByLimit": {
    one: "{count} pista se queda en «Por clasificar»: se alcanzó el límite de número o de profundidad de carpetas.",
    other:
      "{count} pistas se quedan en «Por clasificar»: se alcanzó el límite de número o de profundidad de carpetas.",
  },
  "upload.into": "Los archivos recibidos van a la carpeta {folder}.",
  "upload.doneUnfiled": "Añadido a la biblioteca, en Por clasificar",
  "upload.folderMissing":
    "No se encuentra la carpeta para la que se abrió esta subida: los archivos recibidos irán a Por clasificar.",
  "upload.folderUnchecked":
    "No se pudo comprobar la carpeta para la que se abrió esta subida, así que todavía no se acepta ningún archivo.",
  "upload.checkAgain": "Volver a comprobar",
  "upload.title": "Subir a {library}",
  "upload.detail":
    "Primero se calcula la huella de cada archivo en tu navegador, así que nunca se vuelve a enviar un archivo que la biblioteca ya tiene, y una transferencia interrumpida continúa donde se quedó.",
  "upload.pick": "Elegir archivos de audio",
  "upload.formats": "Formatos que la biblioteca puede indexar: {extensions}",
  "upload.noLibrary": "Elige primero una biblioteca.",
  "upload.notAllowed":
    "Solo un propietario o un gestor de esta biblioteca puede añadirle archivos.",
  "upload.closed":
    "Esta biblioteca no acepta archivos. Un administrador puede abrirla a las subidas en sus ajustes, en Gestión › Bibliotecas.",
  "upload.waiting": "En espera",
  "upload.hashing": "Calculando la huella…",
  "upload.negotiating": "Consultando al servidor…",
  "upload.uploading": "Enviando…",
  "upload.committing": "Añadiendo a la biblioteca…",
  "upload.done": "Añadido a la biblioteca",
  "upload.present": "Ya está en la biblioteca",
  "upload.refused": "Rechazado: {reason}",
  "upload.failed": "Falló: {reason}",
  "upload.progress": "Progreso: {name}",
  "upload.reason.unsupportedFormat":
    "no es un formato de audio que la biblioteca pueda indexar",
  "upload.reason.tooLarge": "es más grande de lo que acepta el servidor",
  "upload.reason.quotaExceeded": "la biblioteca no tiene más espacio",
  "upload.reason.libraryClosed": "la biblioteca no acepta archivos",
  "upload.reason.tooManySessions":
    "ya hay demasiadas transferencias abiertas; vuelve a intentarlo en un momento",
  "upload.reason.refusedFile":
    "lo que llegó no coincide con el archivo, o no es un audio que la biblioteca pueda leer",
  "upload.reason.unavailable":
    "el servidor no pudo aceptarlo en este momento; vuelve a intentarlo",
  "upload.reason.network": "se perdió la conexión",
  "upload.reason.notAllowed": "ya no puedes añadir archivos a esta biblioteca",
  "upload.reason.error": "algo salió mal",
  "upload.reason.hashing":
    "este navegador no pudo calcular la huella del archivo",
  "selection.label": "Canciones seleccionadas",
  "selection.select": "Seleccionar «{title}»",
  "selection.count": {
    one: "{count} canción seleccionada",
    other: "{count} canciones seleccionadas",
  },
  "selection.all": "Seleccionar todo",
  "selection.none": "No seleccionar nada",
  "selection.play": "Reproducir",
  "selection.queue": "Añadir a la cola",
  "selection.move": "Mover a una carpeta…",
  "selection.playlist": "Añadir a una lista…",
  "selection.clear": "Borrar la selección",
  "selection.moveTitle": {
    one: "Mover {count} canción a una carpeta",
    other: "Mover {count} canciones a una carpeta",
  },
  "selection.moved": {
    one: "{count} canción movida.",
    other: "{count} canciones movidas.",
  },
  "selection.playlistTitle": {
    one: "Añadir {count} canción a una lista",
    other: "Añadir {count} canciones a una lista",
  },
  "selection.added": {
    one: "{count} canción añadida a {name}.",
    other: "{count} canciones añadidas a {name}.",
  },
};
