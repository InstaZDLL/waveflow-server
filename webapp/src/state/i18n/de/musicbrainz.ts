// Completing a library's albums from MusicBrainz (RFC-032).
import type { TranslationValue } from "..";
import type { musicbrainz as en } from "../en/musicbrainz";

export const musicbrainz: Record<keyof typeof en, TranslationValue> = {
  "mb.detail":
    "Genres und ursprüngliche Daten, die Ihren Dateien fehlen, aus der Veröffentlichung, die zum jeweiligen Album passt. Ihre Dateien werden nie geändert, und ein Tag hat immer Vorrang.",
  "mb.givesCredits":
    "Die Titel, die ein Treffer der Veröffentlichung zuordnet, erhalten außerdem die Mitwirkenden, die MusicBrainz dazu kennt; sie stehen in ihren Eigenschaften.",
  "mb.givesCovers":
    "Ein Album ohne Cover erhält das Frontcover seiner Veröffentlichung, ersatzweise das ihrer Veröffentlichungsgruppe, aus dem Cover Art Archive, sofern es dort eines gibt. Ein Cover aus deinen Dateien ersetzt es immer.",
  "mb.notYours":
    "Nur Eigentümer oder Verwalter dieser Bibliothek entscheiden, was ergänzt wird.",
  "mb.enrol": "Diese Bibliothek mit MusicBrainz vergleichen",
  "mb.enrolDetail":
    "Titel und Interpret jedes Albums werden an musicbrainz.org gesendet, eine Anfrage pro Sekunde. Über Sie oder was Sie hören wird nichts gesendet.",
  "mb.unavailable":
    "Auf diesem Server ausgeschaltet. Ein Administrator erlaubt es mit WAVEFLOW_MUSICBRAINZ.",
  "mb.fillsNothing":
    "Dieser Server ergänzt weder Genres noch Daten noch Cover noch Mitwirkende: Ein Album anzunehmen ändert vorerst nichts.",
  "mb.autoApply": "Dieser Server übernimmt sichere Treffer von selbst.",
  "mb.filters": "Treffer",
  "mb.state.confident": "Sicher",
  "mb.state.pending": "Zu prüfen",
  "mb.state.applied": "Übernommen",
  "mb.state.rejected": "Abgelehnt",
  "mb.state.no_match": "Nichts gefunden",
  "mb.reason.noLongerConfident":
    "Es hat sich geändert und passt nicht mehr so sicher zu dieser Veröffentlichung.",
  "mb.reason.datedEarlier":
    "Laut Ihren Dateien ist es älter als diese Platte: Es könnte eine andere Platte mit demselben Titel sein.",
  "mb.status.accepting": {
    one: "{count} angenommenes Album ist noch zu übernehmen.",
    other: "{count} angenommene Alben sind noch zu übernehmen.",
  },
  "mb.status.running": "Vergleich läuft: {done} von {total} Alben.",
  "mb.status.unreachable":
    "MusicBrainz hat nicht geantwortet. Der Rest wird später abgefragt.",
  "mb.status.asked": "Angefordert. Es beginnt, sobald kein Scan mehr läuft.",
  "mb.status.left": {
    one: "{count} Album noch nicht verglichen.",
    other: "{count} Alben noch nicht verglichen.",
  },
  "mb.status.done": {
    one: "{count} Album verglichen.",
    other: "{count} Alben verglichen.",
  },
  "mb.run": "Jetzt vergleichen",
  "mb.acceptAll": "Alle annehmen",
  "mb.confirmAcceptAll": {
    one: "Bestätigen: {count} Album annehmen",
    other: "Bestätigen: {count} Alben annehmen",
  },
  "mb.empty": "Hier ist kein Album.",
  "mb.more": "Weitere Alben",
  "mb.tracks": { one: "{count} Titel", other: "{count} Titel" },
  "mb.paired": {
    one: "{paired} von {count} Titel zugeordnet",
    other: "{paired} von {count} Titeln zugeordnet",
  },
  "mb.openRelease": "„{title}“ auf MusicBrainz ansehen",
  "mb.gave": "Ergänzt, was fehlt, mit: {facts}",
  "mb.wouldGive": "Würde ergänzt, wo es fehlt: {facts}",
  "mb.credits": "Mitwirkende der Titel",
  "mb.givesNothing": "Aus dieser Veröffentlichung ist nichts zu ergänzen",
  "mb.score": "Übereinstimmung {score}",
  "mb.namedByFiles": "von Ihren Dateien genannt",
  "mb.nothingFound": "Nichts auf MusicBrainz gefunden",
  "mb.outdated": "Das Album hat sich seit dem Vergleich geändert.",
  "mb.accepting": "Angenommen, wartet auf seine Reihe",
  "mb.accept": "Annehmen",
  "mb.reject": "Ablehnen",
  "mb.undo": "Rückgängig machen",
  "mb.retry": "Erneut suchen",
  "mb.failed": "Das hat nicht geklappt. Versuchen Sie es erneut.",
  "mb.off":
    "MusicBrainz ist für diesen Server oder diese Bibliothek ausgeschaltet.",
  "mb.unfit":
    "MusicBrainz kennt diese Veröffentlichung nicht mehr, oder keiner ihrer Titel ist in diesem Album. Suchen Sie erneut, um eine andere zu finden.",
  "mb.unreachable":
    "MusicBrainz hat nicht geantwortet. Versuchen Sie es gleich noch einmal.",
  "mb.moved":
    "Dieses Album hatte sich inzwischen geändert. So sieht es jetzt aus.",
  "mb.kinds": "Was verglichen wird",
  "mb.kind.albums": "Alben",
  "mb.kind.artists": "Künstler",
  "mb.state.accepted": "Angenommen",
  "mb.artists.detail":
    "Ein Künstler wird nie von selbst angenommen: Zwei Bands können denselben Namen tragen. Lesen Sie, was diesen von seinen Namensvettern unterscheidet, bevor Sie ihn annehmen.",
  "mb.artists.empty": "Hier ist kein Künstler.",
  "mb.artists.more": "Weitere Künstler",
  "mb.artists.evidence": {
    one: "{count} zugeordnetes Album nennt diesen Künstler",
    other: "{count} zugeordnete Alben nennen diesen Künstler",
  },
  "mb.artists.byName": "nur über den Namen gefunden",
  "mb.artists.open": "„{name}“ auf MusicBrainz ansehen",
  "mb.artists.acceptCredited": "Die annehmen, für die Ihre Alben bürgen",
  "mb.artists.confirmAcceptCredited": {
    one: "Bestätigen: {count} Künstler annehmen",
    other: "Bestätigen: {count} Künstler annehmen",
  },
  "mb.artists.unfit":
    "MusicBrainz kennt diesen Künstler nicht mehr. Suchen Sie erneut, um einen anderen zu finden.",
  "mb.artists.moved":
    "Dieser Künstler hatte sich inzwischen geändert. So sieht er jetzt aus. Wenn sich seine Dateien geändert haben, erneut suchen.",
  "mb.artists.batchMoved":
    "Die Künstler, für die deine Alben bürgen, haben sich inzwischen geändert. Prüfe die Anzahl und bestätige erneut.",
};
