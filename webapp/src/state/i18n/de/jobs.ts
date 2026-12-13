// A library's requests and the workers that fetch them (RFC-033).
import type { TranslationValue } from "..";
import type { jobs as en } from "../en/jobs";

export const jobs: Record<keyof typeof en, TranslationValue> = {
  "jobs.detail":
    "Was Mitglieder sich für diese Bibliothek wünschen, und die Worker, die es beschaffen.",
  "jobs.notYours":
    "Über die Anfragen dieser Bibliothek entscheiden nur ihre Besitzer und Verwalter.",
  "jobs.kind.release": "Alben und andere Veröffentlichungen",
  "jobs.policy.title": "Platten anfragen",
  "jobs.policy.detail":
    "Ob Mitglieder dieser Bibliothek Musik anfragen können, die sie nicht enthält, und ob jede Anfrage auf dich wartet.",
  "jobs.policy.off": "Aus: Niemand kann anfragen",
  "jobs.policy.manual": "Jede Anfrage wartet auf eine Genehmigung",
  "jobs.policy.auto": "Sofort eingereiht, wenn die Anfrage ihre Ausgabe nennt",
  "jobs.policy.error": "Die Auswahl konnte nicht gespeichert werden.",
  "jobs.grants.title": "Worker in dieser Bibliothek",
  "jobs.grants.detail":
    "Ein Worker tut hier nur, was du ihm gewährst, aus dem, was er angemeldet hat. Nichts ist gewährt, bevor du es ankreuzt.",
  "jobs.grants.error": "Die Freigabe konnte nicht gespeichert werden.",
  "jobs.grants.none":
    "Auf diesem Server ist kein Worker registriert. Ein Administrator registriert sie.",
  "jobs.grants.disabled": "von einem Administrator deaktiviert",
  "jobs.grants.of": "Was {name} in dieser Bibliothek tun darf",
  "jobs.grants.notInForce": "derzeit nicht wirksam",
  "jobs.grants.declaresNothing":
    "Er hat nichts angemeldet, was ihm gewährt werden könnte.",
  "jobs.capability.acquireRelease":
    "Alben und andere Veröffentlichungen beschaffen",
  "jobs.capability.acquireRecording": "Einzelne Aufnahmen beschaffen",
  "jobs.capability.acquireClip": "Musikvideos beschaffen",
  "jobs.capability.catalogRead": "Den Katalog dieser Bibliothek lesen",
  "jobs.capability.audioRead": "Das Audio dieser Bibliothek lesen",
  "jobs.capability.deliver": "Dateien an diese Bibliothek liefern",
  "jobs.capability.requestCreate": "Eigene Anfragen vorschlagen",
  "jobs.state.pending": "Zu entscheiden",
  "jobs.state.queued": "Eingereiht",
  "jobs.state.claimed": "Wird beschafft",
  "jobs.state.delivering": "Wird geliefert",
  "jobs.state.publishing": "Wird veröffentlicht",
  "jobs.state.blocked": "Angehalten",
  "jobs.state.succeeded": "Fertig",
  "jobs.state.notFound": "Nicht gefunden",
  "jobs.state.failed": "Fehlgeschlagen",
  "jobs.state.refused": "Abgelehnt",
  "jobs.state.cancelled": "Abgebrochen",
  "jobs.state.expired": "Aufgegeben",
  "jobs.state.merged": "Zusammengeführt",
  "jobs.phase.searching": "sucht",
  "jobs.phase.downloading": "lädt herunter",
  "jobs.phase.converting": "konvertiert",
  "jobs.phase.delivering": "liefert",
  "jobs.blocked.finalPathTaken":
    "Eine andere Datei trägt bereits den Namen, den eine seiner Dateien erhalten sollte.",
  "jobs.blocked.fileMissing": "Eine seiner Dateien ist nicht mehr da.",
  "jobs.blocked.unreadable":
    "Eine seiner Dateien lässt sich nicht als Musik lesen.",
  "jobs.blocked.fileChanged":
    "Eine seiner Dateien ist nicht mehr die, die geliefert wurde.",
  "jobs.blocked.diskError":
    "Der Datenträger hat eine seiner Dateien abgewiesen.",
  "jobs.blocked.serverError":
    "Der Server ist beim Schreiben seiner Titel gescheitert.",
  "jobs.error.unavailable": "Der Worker konnte es nicht finden.",
  "jobs.error.qualityUnavailable":
    "Nicht in einer Qualität verfügbar, die der Worker akzeptiert.",
  "jobs.error.rejectedContent": "Was der Worker fand, war nicht diese Platte.",
  "jobs.error.timedOut": "Dem Worker ging die Zeit aus.",
  "jobs.error.internal": "Der Worker ist gescheitert.",
  "jobs.error.publicationAbandoned": "Seine Veröffentlichung wurde aufgegeben.",
  "jobs.error.editionUnknown":
    "MusicBrainz kennt die angefragte Ausgabe nicht.",
  "jobs.error.editionNotInGroup":
    "Die angefragte Ausgabe gehört zu einer anderen Platte.",
  "jobs.someone": "ein früheres Mitglied",
  "jobs.untitled": "Anfrage ohne Titel",
  "jobs.askedBy": "Angefragt von {names}",
  "jobs.nobodyLeft": "Niemand fragt mehr danach",
  "jobs.editionNamed": "Die Anfrage nennt ihre Ausgabe.",
  "jobs.heldBy": "bei {name}",
  "jobs.attempt": "Versuch {count}",
  "jobs.progress": "Fortschritt von {title}",
  "jobs.delivered": {
    one: "{delivered} von {count} Titel geliefert",
    other: "{delivered} von {count} Titeln geliefert",
  },
  "jobs.missing": { one: "{count} Titel fehlt", other: "{count} Titel fehlen" },
  "jobs.approve": "Genehmigen",
  "jobs.refuse": "Ablehnen",
  "jobs.cancel": "Stoppen",
  "jobs.retry": "Erneut versuchen",
  "jobs.abandon": "Aufgeben",
  "jobs.confirm": "Zum Bestätigen erneut klicken",
  "jobs.toDecide": "Zu entscheiden",
  "jobs.running": "In Arbeit",
  "jobs.done": "Abgeschlossen",
  "jobs.none": "Bisher hat niemand etwas für diese Bibliothek angefragt.",
  "jobs.incomplete":
    "Einige Anfragen konnten nicht gelesen werden. Unten kann eine zu entscheidende Anfrage oder eine angehaltene Veröffentlichung fehlen.",
  "jobs.cut":
    "In den Listen unten können ältere Anfragen fehlen. Sie stehen unter „Ältere Anfragen“ unterhalb der Listen.",
  "jobs.older": "Ältere Anfragen",
  "jobs.olderFailed": "Ältere Anfragen konnten nicht gelesen werden.",
  "jobs.actionFailed": "Das konnte nicht ausgeführt werden.",
  "jobs.catalogueDown":
    "MusicBrainz kann gerade nicht befragt werden. Versuche es gleich noch einmal.",
  "jobs.changed": "Diese Anfrage hatte sich bereits geändert.",
  "jobs.abandonRunning":
    "Seine Dateien werden noch zurückgenommen. Die Liste zeigt, wann es vorbei ist.",
  "jobs.abandonAgain":
    "Sie konnte diesmal nicht vollständig aufgegeben werden. Gib sie erneut auf.",
  "jobs.namedEditionRefused":
    "Die Ausgabe, die diese Anfrage nennt, kann nicht beschafft werden: MusicBrainz kennt sie nicht, oder sie gehört zu einer anderen Platte. Die Anfrage kann nur abgelehnt werden.",
  "jobs.edition.title": "Ausgabe von {title}",
  "jobs.edition.close": "Schließen",
  "jobs.edition.detail":
    "Eine Platte gibt es in mehreren Ausgaben, jede mit eigenen Titeln. Der Worker beschafft die, die du wählst, und keine andere.",
  "jobs.edition.none":
    "MusicBrainz führt unter diesem Titel keine Ausgabe dieser Platte. Füge unten eine ein.",
  "jobs.edition.paste":
    "Nicht aufgeführt? Füge die Adresse oder Kennung einer MusicBrainz-Veröffentlichung ein",
  "jobs.edition.pasteUnread": "Das ist keine MusicBrainz-Veröffentlichung.",
  "jobs.edition.otherRecord":
    "Diese Ausgabe gehört zu einer anderen Platte als der angefragten.",
  "jobs.edition.unknown": "MusicBrainz kennt diese Veröffentlichung nicht.",
  "jobs.edition.refused":
    "Diese Ausgabe kann so, wie sie aufgeführt ist, nicht beschafft werden.",
  "jobs.edition.conflict":
    "Diese Ausgabe konnte nicht genehmigt werden: Die Anfrage hat sich inzwischen geändert, oder eine andere Anfrage nennt diese Ausgabe bereits.",
  "jobs.edition.approve": "Mit dieser Ausgabe genehmigen",
};
