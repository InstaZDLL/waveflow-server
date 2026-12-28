// The versions of a track, and a library's duplicates (RFC-036).
import type { TranslationValue } from "..";
import type { versions as en } from "../en/versions";

export const versions: Record<keyof typeof en, TranslationValue> = {
  "versions.mark": { one: "{count} Version", other: "{count} Versionen" },
  "versions.title": "Versionen",
  "versions.note":
    "Dieselbe Aufnahme in mehreren Dateien. Eine davon steht für den Titel, wo immer er aufgelistet wird; die anderen bleiben über ihre eigenen Links und in den Playlists, die sie enthalten, abspielbar.",
  "versions.standing": "Angezeigt",
  "versions.pinned": "Angeheftet",
  "versions.received": "Empfangen",
  "versions.filed": "Auf dem Datenträger",
  "versions.pin": "Diese anzeigen",
  "versions.unpin": "Lösen",
  "versions.pinFailed": "Die Auswahl konnte nicht gespeichert werden.",
  "versions.loadError": "Die Versionen konnten nicht geladen werden.",
  "duplicates.total": {
    one: "{count} Titel mit mehreren Versionen",
    other: "{count} Titel mit mehreren Versionen",
  },
  "duplicates.nothing": "Kein Titel hat mehrere Versionen.",
  "duplicates.note":
    "Jede Gruppe ist eine Aufnahme, die in mehreren Dateien vorliegt. Eine angeheftete Version ist die, die jede Liste anzeigt. Hier lässt sich nur eine Datei löschen, die der Server empfangen hat, nie eine auf dem Datenträger abgelegte und nie die letzte Version eines Titels.",
  "duplicates.notYours":
    "Nur die Besitzer und Verwalter einer Bibliothek sehen ihre Duplikate.",
  "duplicates.exact": "Gleiche Bytes",
  "duplicates.more": "Mehr anzeigen",
  "duplicates.delete": "Datei löschen",
  "duplicates.confirmTitle": "Diese Datei löschen?",
  "duplicates.confirmBody":
    "Die Datei und ihr Titel werden gelöscht und nicht wiederhergestellt. Dieselbe Datei, erneut gesendet, wäre ein neuer Titel.",
  "duplicates.cost":
    "Mit ihr gehen, über alle Konten hinweg: {list}. Sie werden nicht auf die verbleibende Version übertragen.",
  "duplicates.cost.favorites": {
    one: "{count} Favorit",
    other: "{count} Favoriten",
  },
  "duplicates.cost.ratings": {
    one: "{count} Bewertung",
    other: "{count} Bewertungen",
  },
  "duplicates.cost.playlists": {
    one: "{count} Playlist-Eintrag",
    other: "{count} Playlist-Einträge",
  },
  "duplicates.costNone":
    "Auf dieser Version liegt nichts: kein Favorit, keine Bewertung, kein Playlist-Eintrag.",
  "duplicates.blocked.last":
    "Dies ist die einzige Version ihres Titels. Sie wird hier nicht gelöscht.",
  "duplicates.blocked.upload":
    "Ein Upload derselben Datei läuft. Versuchen Sie es erneut, sobald er beendet ist.",
  "duplicates.blocked.expired":
    "Ein Upload derselben Datei ist abgelaufen. Das Löschen räumt ihn zuerst weg und wird abgelehnt, wenn das nicht gelingt.",
  "duplicates.blocked.publishing":
    "Ein Worker veröffentlicht diese Datei. Versuchen Sie es erneut, sobald er fertig ist.",
  "duplicates.confirm": "Löschen",
  "duplicates.deleted": "Gelöscht.",
  "duplicates.took": "Mit ihr entfernt: {list}.",
  "duplicates.deletedPending":
    "Der Titel ist gelöscht. Der Datenträger hat die Datei noch nicht freigegeben; der Server versucht es von selbst erneut.",
  "duplicates.deletedLeft":
    "Der Titel ist gelöscht. Der Server versucht es mit der Datei nicht noch einmal: Sie ist möglicherweise noch auf dem Datenträger.",
  "duplicates.refused":
    "Nicht gelöscht: Die Bibliothek wird gerade gescannt, dies ist die letzte Version oder die Datei wird verwendet. Versuchen Sie es gleich noch einmal.",
  "duplicates.unavailable":
    "Der Datenträger hat nicht geantwortet. Es wurde nichts gelöscht; versuchen Sie es erneut.",
  "duplicates.gone":
    "Diese Datei lässt sich hier nicht mehr löschen: Sie ist verschwunden oder nicht mehr die Datei, die der Server empfangen hat.",
  "duplicates.failed": "Die Datei konnte nicht gelöscht werden.",
  "duplicates.previewFailed":
    "Was das Löschen mitnehmen würde, konnte nicht gelesen werden.",
};
