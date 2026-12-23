// Completing a library's albums from MusicBrainz (RFC-032).
import type { TranslationValue } from "..";
import type { musicbrainz as en } from "../en/musicbrainz";

export const musicbrainz: Record<keyof typeof en, TranslationValue> = {
  "mb.detail":
    "I generi e le date originali che mancano nei tuoi file, presi dalla pubblicazione che corrisponde a ogni album. I tuoi file non vengono mai modificati e un tag prevale sempre.",
  "mb.givesCredits":
    "I brani che una corrispondenza abbina alla pubblicazione ricevono inoltre i crediti che MusicBrainz conosce, mostrati nelle loro proprietà.",
  "mb.givesCovers":
    "Un album senza copertina riceve la copertina frontale della sua pubblicazione o, in mancanza, quella del suo gruppo di pubblicazioni, da Cover Art Archive, quando ce n’è una. Una copertina trovata nei tuoi file la sostituisce sempre.",
  "mb.notYours":
    "Solo un proprietario o un gestore di questa libreria decide che cosa viene completato.",
  "mb.enrol": "Confronta questa libreria con MusicBrainz",
  "mb.enrolDetail":
    "Il titolo e l’artista di ogni album vengono inviati a musicbrainz.org, una richiesta al secondo. Non viene inviato nulla su di te né su ciò che ascolti.",
  "mb.unavailable":
    "Disattivato su questo server. Un amministratore lo consente con WAVEFLOW_MUSICBRAINZ.",
  "mb.fillsNothing":
    "Questo server non completa né generi, né date, né copertine, né crediti: per ora accettare un album non cambia nulla.",
  "mb.autoApply": "Questo server applica da solo le corrispondenze sicure.",
  "mb.filters": "Corrispondenze",
  "mb.state.confident": "Sicuri",
  "mb.state.pending": "Da verificare",
  "mb.state.applied": "Applicati",
  "mb.state.rejected": "Rifiutati",
  "mb.state.no_match": "Nessun risultato",
  "mb.reason.noLongerConfident":
    "È cambiato e non corrisponde più con la stessa sicurezza a questa pubblicazione.",
  "mb.reason.datedEarlier":
    "I tuoi file lo datano prima dell’uscita di questo disco: potrebbe essere un altro disco con lo stesso titolo.",
  "mb.status.accepting": {
    one: "{count} album accettato ancora da applicare.",
    other: "{count} album accettati ancora da applicare.",
  },
  "mb.status.running": "Confronto in corso: {done} album su {total}.",
  "mb.status.unreachable":
    "MusicBrainz non ha risposto. Il resto verrà chiesto più tardi.",
  "mb.status.asked":
    "Richiesto. Inizia appena non c’è nessuna scansione in corso.",
  "mb.status.left": {
    one: "{count} album non ancora confrontato.",
    other: "{count} album non ancora confrontati.",
  },
  "mb.status.done": {
    one: "{count} album confrontato.",
    other: "{count} album confrontati.",
  },
  "mb.run": "Confronta ora",
  "mb.acceptAll": "Accetta tutto",
  "mb.confirmAcceptAll": {
    one: "Conferma: accetta {count} album",
    other: "Conferma: accetta {count} album",
  },
  "mb.empty": "Nessun album qui.",
  "mb.more": "Altri album",
  "mb.tracks": { one: "{count} brano", other: "{count} brani" },
  "mb.paired": {
    one: "{paired} di {count} brano associato",
    other: "{paired} di {count} brani associati",
  },
  "mb.openRelease": "Vedi «{title}» su MusicBrainz",
  "mb.gave": "Completa ciò che manca con: {facts}",
  "mb.wouldGive": "Verrebbe aggiunto dove manca: {facts}",
  "mb.credits": "crediti dei brani",
  "mb.givesNothing": "Niente da completare da questa pubblicazione",
  "mb.score": "corrispondenza {score}",
  "mb.namedByFiles": "indicata dai tuoi file",
  "mb.nothingFound": "Nessun risultato su MusicBrainz",
  "mb.outdated": "L’album è cambiato dopo il confronto.",
  "mb.accepting": "Accettato, in attesa del suo turno",
  "mb.accept": "Accetta",
  "mb.reject": "Rifiuta",
  "mb.undo": "Annulla",
  "mb.retry": "Cerca di nuovo",
  "mb.failed": "Non ha funzionato. Riprova.",
  "mb.off": "MusicBrainz è disattivato per questo server o questa libreria.",
  "mb.unfit":
    "MusicBrainz non ha più questa pubblicazione, o nessuno dei suoi brani è in questo album. Cerca di nuovo per trovarne un’altra.",
  "mb.unreachable": "MusicBrainz non ha risposto. Riprova tra un momento.",
  "mb.moved": "Questo album era cambiato nel frattempo. Eccolo com’è ora.",
  "mb.kinds": "Che cosa si confronta",
  "mb.kind.albums": "Album",
  "mb.kind.artists": "Artisti",
  "mb.state.accepted": "Accettati",
  "mb.artists.detail":
    "Un artista non viene mai accettato da solo: due gruppi possono avere lo stesso nome. Leggi che cosa distingue questo dai suoi omonimi prima di accettarlo.",
  "mb.artists.empty": "Nessun artista qui.",
  "mb.artists.more": "Altri artisti",
  "mb.artists.evidence": {
    one: "{count} album associato accredita questo artista",
    other: "{count} album associati accreditano questo artista",
  },
  "mb.artists.byName": "trovato solo per nome",
  "mb.artists.open": "Vedi «{name}» su MusicBrainz",
  "mb.artists.acceptCredited": "Accetta quelli garantiti dai tuoi album",
  "mb.artists.confirmAcceptCredited": {
    one: "Conferma: accetta {count} artista",
    other: "Conferma: accetta {count} artisti",
  },
  "mb.artists.unfit":
    "MusicBrainz non ha più questo artista. Cerca di nuovo per trovarne un altro.",
  "mb.artists.moved":
    "Questo artista era cambiato nel frattempo. Eccolo com’è ora. Se i suoi file sono cambiati, cercalo di nuovo.",
  "mb.artists.batchMoved":
    "Gli artisti garantiti dai tuoi album sono cambiati nel frattempo. Controlla il numero e conferma di nuovo.",
};
