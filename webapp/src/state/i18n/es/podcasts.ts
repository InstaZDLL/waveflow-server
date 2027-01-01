// Podcast subscriptions and episodes.
import type { TranslationValue } from "..";
import type { podcasts as en } from "../en/podcasts";

export const podcasts: Record<keyof typeof en, TranslationValue> = {
  "podcasts.detail":
    "Programas que sigue este servidor, para todas las cuentas",
  "podcasts.off":
    "Los pódcasts están desactivados en este servidor. Lo que se guardó antes sigue disponible; no se descarga nada nuevo.",
  "podcasts.url": "Dirección del feed",
  "podcasts.shared":
    "Visible para todas las cuentas: cualquiera en este servidor ve el programa y puede reproducir los episodios que descarga. Solo los administradores ven la dirección del feed.",
  "podcasts.subscribe": "Suscribirse",
  "podcasts.refresh": "Actualizar todos los feeds",
  "podcasts.refreshing": "Se están volviendo a descargar los feeds.",
  "podcasts.reload": "Recargar",
  "podcasts.empty": "Todavía no hay pódcasts.",
  "podcasts.emptyDetail":
    "Un administrador se suscribe aquí al feed de un programa. El servidor descarga sus episodios, y todas las cuentas de este servidor pueden escucharlos.",
  "podcasts.addFirst": "Añade tu primer pódcast",
  "podcasts.channels": "Programas",
  "podcasts.showing": "Mostrando los episodios de {title}.",
  "podcasts.noEpisodes": "Este feed no tiene episodios.",
  "podcasts.episodes": {
    one: "{count} episodio",
    other: "{count} episodios",
  },
  "podcasts.failed": "la última descarga falló: {reason}",
  "podcasts.open": "Episodios",
  "podcasts.hide": "Ocultar",
  "podcasts.unsubscribe": "Cancelar suscripción",
  "podcasts.actions": "Acciones de {name}",
  "podcasts.download": "Descargar",
  "podcasts.play": "Reproducir {title}",
  "podcasts.pause": "Pausar {title}",
  "podcasts.resumeAt": "continúa en {time}",
  "podcasts.left": "quedan {time}",
  "podcasts.finished": "Terminado",
  "podcasts.status.new": "sin descargar",
  "podcasts.status.downloading": "descargando",
  "podcasts.status.waiting": "en espera de descarga",
  "podcasts.status.downloadingPart": "descargando · {progress}",
  "podcasts.status.completed": "listo",
  "podcasts.status.error": "la descarga falló",
  "podcasts.status.deleted": "eliminado",
  "podcasts.conflict": "Este servidor ya sigue ese feed.",
  "podcasts.refused":
    "No se pudo descargar o leer el feed, o su dirección no es una a la que este servidor pueda acceder.",
  "podcasts.subscribeError": "No se pudo añadir el feed.",
  "podcasts.mutationError": "No funcionó. Vuelve a intentarlo.",
  "podcasts.playbackError": "No se pudo reproducir este episodio.",
  // Downloads asked by any account (RFC-035).
  "podcasts.removeDownload": "Quitar la descarga",
  "podcasts.download.share": "Tus descargas ocupan {used} de {limit}.",
  "podcasts.download.held": "Tus descargas ocupan {used}.",
  "podcasts.download.accountFull":
    "Tus descargas ocupan todo el espacio que puede tener una cuenta. Quita una para liberar espacio.",
  "podcasts.download.listenersFull":
    "No queda espacio para descargas en este servidor. Se libera cuando se quita una descarga.",
  "podcasts.download.busy":
    "Hay demasiados episodios esperando a descargarse. Inténtalo de nuevo en un momento.",
  "podcasts.download.hourSpent":
    "Has pedido tantas descargas como permite una hora. Inténtalo más tarde.",
  "podcasts.download.gone": "Este episodio ya no se puede descargar.",
  "podcasts.download.notRemoved":
    "No se pudo quitar la descarga ahora mismo. Inténtalo de nuevo.",
  "podcasts.download.noCopy":
    "Ya no hay ninguna descarga de este episodio que quitar.",
  "podcasts.error.shareExceeded":
    "no cabía en el espacio que quedaba para descargas",
  // The directory (RFC-034).
  "podcasts.discover": "Descubrir",
  "podcasts.discover.browse": "Buscar un programa en el directorio",
  "podcasts.discover.chart": "Los programas más escuchados: {country}",
  "podcasts.discover.resultsFor": "Programas encontrados para «{term}»",
  "podcasts.discover.detail":
    "Del directorio de Apple Podcasts. Lo consulta este servidor, nunca tu navegador.",
  "podcasts.discover.search": "Buscar programas",
  "podcasts.discover.find": "Buscar",
  "podcasts.discover.genre": "Género",
  "podcasts.discover.allGenres": "Todos los géneros",
  "podcasts.discover.backToChart": "Volver a la clasificación",
  "podcasts.discover.shared":
    "Suscribirse añade el programa para todos en este servidor.",
  "podcasts.discover.listener":
    "Sus episodios se podrán escuchar cuando un administrador los haya descargado.",
  "podcasts.discover.added":
    "Este servidor sigue ahora {title}, para todas las cuentas.",
  "podcasts.discover.loading": "Consultando el directorio…",
  "podcasts.discover.none": "No se encontró ningún programa.",
  "podcasts.discover.results": "Programas del directorio",
  "podcasts.discover.explicit": "explícito",
  "podcasts.discover.open": "Abrir",
  "podcasts.discover.openNamed": "Abrir {title}",
  "podcasts.discover.subscribeTo": "Suscribirse a {title}",
  "podcasts.discover.subscribing": "Suscribiendo…",
  "podcasts.discover.retry": "Reintentar",
  "podcasts.discover.busy":
    "El directorio recibe demasiadas consultas. Inténtalo de nuevo en un momento.",
  "podcasts.discover.hourSpent":
    "No se pueden añadir más podcasts esta hora. Inténtalo más tarde.",
  "podcasts.discover.full":
    "La lista de podcasts está llena. Un administrador debe quitar uno primero.",
  "podcasts.discover.accountFull":
    "Has añadido tantos podcasts como puede una cuenta.",
  "podcasts.discover.changed":
    "El programa cambió de feed mientras se añadía. Inténtalo de nuevo.",
  "podcasts.discover.gone": "El directorio ya no incluye este programa.",
  "podcasts.discover.unreached": "El directorio no respondió.",
  // Its genres, as the directory names them.
  "podcasts.genre.arts": "Arte",
  "podcasts.genre.comedy": "Comedia",
  "podcasts.genre.education": "Educación",
  "podcasts.genre.kids": "Infantil y familia",
  "podcasts.genre.tvFilm": "Cine y televisión",
  "podcasts.genre.music": "Música",
  "podcasts.genre.religion": "Religión y espiritualidad",
  "podcasts.genre.technology": "Tecnología",
  "podcasts.genre.business": "Economía y empresa",
  "podcasts.genre.society": "Cultura y sociedad",
  "podcasts.genre.fiction": "Ficción",
  "podcasts.genre.history": "Historia",
  "podcasts.genre.trueCrime": "Crímenes reales",
  "podcasts.genre.news": "Noticias",
  "podcasts.genre.leisure": "Ocio",
  "podcasts.genre.government": "Gobierno",
  "podcasts.genre.health": "Salud y forma física",
  "podcasts.genre.science": "Ciencia",
  "podcasts.genre.sports": "Deportes",
};
