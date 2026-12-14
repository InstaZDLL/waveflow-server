// What a member asks a library for (RFC-033).
import type { TranslationValue } from "..";
import type { requests as en } from "../en/requests";

export const requests: Record<keyof typeof en, TranslationValue> = {
  "requests.title": "Meine Anfragen",
  "requests.detail":
    "Die Alben, die du von diesem Server angefragt hast, und was aus jeder Anfrage wurde.",
  "requests.section": "Nicht in deiner Bibliothek?",
  "requests.sectionDetail":
    "Schlage ein Album bei MusicBrainz über seinen Titel nach, zur Eingrenzung auch über den Interpreten, und frage die Bibliothek nach einem, das sie nicht hat.",
  "requests.look": "Bei MusicBrainz suchen",
  "requests.recordTitle": "Titel des Albums",
  "requests.recordArtist": "Interpret (optional)",
  "requests.setAside": {
    one: "{count} Album sieht aus wie eines, das die Bibliothek schon hat, und ist nicht aufgeführt.",
    other:
      "{count} Alben sehen aus wie solche, die die Bibliothek schon hat, und sind nicht aufgeführt.",
  },
  "requests.showAll": "Trotzdem auflisten",
  "requests.libraryUnread":
    "Die Bibliothek konnte nicht gefragt werden, was sie schon hat, deshalb wird nichts ausgelassen. Suche erneut, um sie zu fragen.",
  "requests.looking": "MusicBrainz wird gefragt …",
  "requests.lookFailed":
    "MusicBrainz kann gerade nicht befragt werden. Versuche es gleich noch einmal.",
  "requests.nothingElse":
    "MusicBrainz führt zu dieser Suche nichts, was die Bibliothek nicht schon hat.",
  "requests.offline":
    "Gerade ist kein Worker online: Eine Anfrage wartet, bis einer es ist.",
  "requests.ask": "Anfragen",
  "requests.dialogTitle": "{title} anfragen",
  "requests.note": "Eine Notiz für die Person, die entscheidet",
  "requests.noteHint": "Optional. Zum Beispiel, welche Ausgabe du möchtest.",
  "requests.send": "Anfrage senden",
  "requests.mine": "Meine Anfragen ansehen",
  "requests.error.off": "Diese Bibliothek nimmt keine Anfragen mehr an.",
  "requests.error.already": "Du hast dieses Album bereits angefragt.",
  "requests.error.limit":
    "Du hast in dieser Bibliothek so viele laufende Anfragen, wie erlaubt sind. Warte, bis einige abgeschlossen sind, oder ziehe eine zurück.",
  "requests.error.failed": "Die Anfrage konnte nicht gesendet werden.",
  "requests.error.unanswered":
    "Der Server hat nicht rechtzeitig geantwortet, und die Anfrage wurde vielleicht angenommen. Sieh in deinen Anfragen nach, bevor du sie erneut sendest.",
  "requests.state.pending": "Wartet auf Freigabe",
  "requests.state.queued": "Freigegeben, wartet auf einen Worker",
  "requests.state.claimed": "Wird geholt",
  "requests.state.delivering": "Wird geliefert",
  "requests.state.publishing": "Wird zur Bibliothek hinzugefügt",
  "requests.state.succeeded": "Zur Bibliothek hinzugefügt",
  "requests.state.notFound": "Nicht gefunden",
  "requests.state.failed": "Fehlgeschlagen",
  "requests.state.refused": "Abgelehnt",
  "requests.state.cancelled": "Abgebrochen",
  "requests.state.expired": "Aufgegeben",
  "requests.state.merged": "Mit einer anderen Anfrage zusammengelegt",
  "requests.state.withdrawn": "Zurückgezogen",
  "requests.none": "Du hast noch nichts angefragt.",
  "requests.search": "Ein Album suchen",
  "requests.withdraw": "Zurückziehen",
  "requests.withdrawFailed": "Die Anfrage konnte nicht zurückgezogen werden.",
  "requests.inLibrary": "in {library}",
  "requests.yourNote": "Deine Notiz: {note}",
};
