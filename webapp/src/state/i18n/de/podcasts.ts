// Podcast subscriptions and episodes.
import type { TranslationValue } from "..";
import type { podcasts as en } from "../en/podcasts";

export const podcasts: Record<keyof typeof en, TranslationValue> = {
  "podcasts.detail": "Sendungen, denen dieser Server für alle Konten folgt",
  "podcasts.off":
    "Podcasts sind auf diesem Server abgeschaltet. Was bereits gespeichert wurde, bleibt abrufbar; Neues wird nicht geladen.",
  "podcasts.url": "Feed-Adresse",
  "podcasts.shared":
    "Für alle Konten sichtbar: Jeder auf diesem Server sieht die Sendung und kann die heruntergeladenen Folgen abspielen. Nur Administratoren sehen die Feed-Adresse.",
  "podcasts.subscribe": "Abonnieren",
  "podcasts.refresh": "Alle Feeds aktualisieren",
  "podcasts.refreshing": "Die Feeds werden neu abgerufen.",
  "podcasts.reload": "Neu laden",
  "podcasts.empty": "Noch keine Podcasts.",
  "podcasts.emptyDetail":
    "Ein Administrator abonniert hier den Feed einer Sendung. Der Server lädt ihre Folgen herunter, und alle Konten auf diesem Server können sie hören.",
  "podcasts.addFirst": "Ersten Podcast hinzufügen",
  "podcasts.channels": "Sendungen",
  "podcasts.showing": "Folgen von {title} werden angezeigt.",
  "podcasts.noEpisodes": "Dieser Feed hat keine Folgen.",
  "podcasts.episodes": {
    one: "{count} Folge",
    other: "{count} Folgen",
  },
  "podcasts.failed": "letzter Abruf fehlgeschlagen: {reason}",
  "podcasts.open": "Folgen",
  "podcasts.hide": "Ausblenden",
  "podcasts.unsubscribe": "Abo beenden",
  "podcasts.actions": "Aktionen für {name}",
  "podcasts.download": "Herunterladen",
  "podcasts.play": "{title} abspielen",
  "podcasts.pause": "{title} pausieren",
  "podcasts.resumeAt": "weiter bei {time}",
  "podcasts.left": "noch {time}",
  "podcasts.finished": "Zu Ende gehört",
  "podcasts.status.new": "nicht heruntergeladen",
  "podcasts.status.downloading": "wird heruntergeladen",
  "podcasts.status.waiting": "wartet auf den Download",
  "podcasts.status.downloadingPart": "wird heruntergeladen · {progress}",
  "podcasts.status.completed": "bereit",
  "podcasts.status.error": "Download fehlgeschlagen",
  "podcasts.status.deleted": "gelöscht",
  "podcasts.conflict": "Dieser Server folgt diesem Feed bereits.",
  "podcasts.refused":
    "Der Feed konnte nicht abgerufen oder gelesen werden, oder seine Adresse ist für diesen Server nicht erreichbar.",
  "podcasts.subscribeError": "Der Feed konnte nicht hinzugefügt werden.",
  "podcasts.mutationError": "Das hat nicht geklappt. Versuch es noch einmal.",
  "podcasts.playbackError": "Diese Folge konnte nicht abgespielt werden.",
  // Downloads asked by any account (RFC-035).
  "podcasts.removeDownload": "Download entfernen",
  "podcasts.download.share": "Deine Downloads belegen {used} von {limit}.",
  "podcasts.download.held": "Deine Downloads belegen {used}.",
  "podcasts.download.accountFull":
    "Deine Downloads belegen so viel Platz, wie ein Konto haben darf. Entferne einen, um Platz zu schaffen.",
  "podcasts.download.listenersFull":
    "Auf diesem Server ist kein Platz mehr für Downloads. Er wird frei, sobald ein Download entfernt wird.",
  "podcasts.download.busy":
    "Zu viele Folgen warten auf den Download. Versuch es gleich noch einmal.",
  "podcasts.download.hourSpent":
    "Du hast so viele Downloads angefordert, wie eine Stunde erlaubt. Versuch es später noch einmal.",
  "podcasts.download.gone":
    "Diese Folge kann nicht mehr heruntergeladen werden.",
  "podcasts.download.notRemoved":
    "Der Download konnte gerade nicht entfernt werden. Versuch es noch einmal.",
  "podcasts.download.noCopy":
    "Von dieser Folge gibt es keinen Download mehr, der entfernt werden könnte.",
  "podcasts.error.shareExceeded":
    "sie passte nicht in den Platz, der für Downloads übrig war",
  // The directory (RFC-034).
  "podcasts.discover": "Entdecken",
  "podcasts.discover.browse": "Eine Sendung im Verzeichnis suchen",
  "podcasts.discover.chart": "Die meistgehörten Sendungen: {country}",
  "podcasts.discover.resultsFor": "Gefundene Sendungen für „{term}“",
  "podcasts.discover.detail":
    "Aus dem Verzeichnis von Apple Podcasts. Dieser Server fragt es ab, niemals Ihr Browser.",
  "podcasts.discover.search": "Sendungen suchen",
  "podcasts.discover.find": "Suchen",
  "podcasts.discover.genre": "Genre",
  "podcasts.discover.allGenres": "Alle Genres",
  "podcasts.discover.backToChart": "Zurück zur Rangliste",
  "podcasts.discover.shared":
    "Ein Abonnement fügt die Sendung für alle auf diesem Server hinzu.",
  "podcasts.discover.listener":
    "Ihre Folgen lassen sich abspielen, sobald ein Administrator sie heruntergeladen hat.",
  "podcasts.discover.added":
    "{title} wird jetzt von diesem Server verfolgt, für alle Konten.",
  "podcasts.discover.loading": "Das Verzeichnis wird abgefragt …",
  "podcasts.discover.none": "Keine Sendung gefunden.",
  "podcasts.discover.results": "Sendungen im Verzeichnis",
  "podcasts.discover.explicit": "explizit",
  "podcasts.discover.open": "Öffnen",
  "podcasts.discover.openNamed": "{title} öffnen",
  "podcasts.discover.subscribeTo": "{title} abonnieren",
  "podcasts.discover.subscribing": "Wird abonniert …",
  "podcasts.discover.retry": "Erneut versuchen",
  "podcasts.discover.busy":
    "Das Verzeichnis wird zu oft abgefragt. Versuchen Sie es gleich noch einmal.",
  "podcasts.discover.hourSpent":
    "In dieser Stunde können keine weiteren Podcasts hinzugefügt werden. Versuchen Sie es später noch einmal.",
  "podcasts.discover.full":
    "Die Liste der Podcasts ist voll. Ein Administrator muss zuerst einen entfernen.",
  "podcasts.discover.accountFull":
    "Sie haben so viele Podcasts hinzugefügt, wie ein Konto darf.",
  "podcasts.discover.changed":
    "Die Sendung hat ihren Feed gewechselt, während sie hinzugefügt wurde. Versuchen Sie es noch einmal.",
  "podcasts.discover.gone": "Das Verzeichnis führt diese Sendung nicht mehr.",
  "podcasts.discover.unreached": "Das Verzeichnis hat nicht geantwortet.",
  // Its genres, as the directory names them.
  "podcasts.genre.arts": "Kunst",
  "podcasts.genre.comedy": "Comedy",
  "podcasts.genre.education": "Bildung",
  "podcasts.genre.kids": "Kinder und Familie",
  "podcasts.genre.tvFilm": "TV und Film",
  "podcasts.genre.music": "Musik",
  "podcasts.genre.religion": "Religion und Spiritualität",
  "podcasts.genre.technology": "Technologie",
  "podcasts.genre.business": "Wirtschaft",
  "podcasts.genre.society": "Gesellschaft und Kultur",
  "podcasts.genre.fiction": "Fiktion",
  "podcasts.genre.history": "Geschichte",
  "podcasts.genre.trueCrime": "True Crime",
  "podcasts.genre.news": "Nachrichten",
  "podcasts.genre.leisure": "Freizeit",
  "podcasts.genre.government": "Regierung",
  "podcasts.genre.health": "Gesundheit und Fitness",
  "podcasts.genre.science": "Wissenschaft",
  "podcasts.genre.sports": "Sport",
};
