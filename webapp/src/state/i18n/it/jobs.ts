// A library's requests and the workers that fetch them (RFC-033).
import type { TranslationValue } from "..";
import type { jobs as en } from "../en/jobs";

export const jobs: Record<keyof typeof en, TranslationValue> = {
  "jobs.detail":
    "Ciò che i membri chiedono per questa libreria, e i worker che lo recuperano.",
  "jobs.notYours":
    "Solo i proprietari e i gestori di questa libreria decidono le sue richieste.",
  "jobs.kind.release": "Album e altre uscite",
  "jobs.policy.title": "Chiedere dischi",
  "jobs.policy.detail":
    "Se i membri di questa libreria possono chiedere musica che non contiene, e se ogni richiesta attende te.",
  "jobs.policy.off": "Disattivato: nessuno può chiedere",
  "jobs.policy.manual": "Ogni richiesta attende un’approvazione",
  "jobs.policy.auto":
    "In coda subito quando la richiesta indica la sua edizione",
  "jobs.policy.error": "Impossibile salvare la scelta.",
  "jobs.grants.title": "Worker in questa libreria",
  "jobs.grants.detail":
    "Un worker fa qui solo ciò che gli concedi, tra ciò che ha dichiarato. Nulla è concesso finché non lo selezioni.",
  "jobs.grants.error": "Impossibile salvare la concessione.",
  "jobs.grants.none":
    "Nessun worker è registrato su questo server. Li registra un amministratore.",
  "jobs.grants.disabled": "disattivato da un amministratore",
  "jobs.grants.of": "Ciò che {name} può fare in questa libreria",
  "jobs.grants.notInForce": "non in vigore",
  "jobs.grants.declaresNothing":
    "Non ha dichiarato nulla che gli si possa concedere.",
  "jobs.capability.acquireRelease": "Recuperare album e altre uscite",
  "jobs.capability.acquireRecording": "Recuperare singole registrazioni",
  "jobs.capability.acquireClip": "Recuperare video musicali",
  "jobs.capability.catalogRead": "Leggere il catalogo di questa libreria",
  "jobs.capability.audioRead": "Leggere l’audio di questa libreria",
  "jobs.capability.deliver": "Consegnare file a questa libreria",
  "jobs.capability.requestCreate": "Proporre richieste proprie",
  "jobs.state.pending": "Da decidere",
  "jobs.state.queued": "In coda",
  "jobs.state.claimed": "In corso",
  "jobs.state.delivering": "In consegna",
  "jobs.state.publishing": "In pubblicazione",
  "jobs.state.blocked": "Fermo",
  "jobs.state.succeeded": "Completato",
  "jobs.state.notFound": "Non trovato",
  "jobs.state.failed": "Non riuscito",
  "jobs.state.refused": "Rifiutato",
  "jobs.state.cancelled": "Annullato",
  "jobs.state.expired": "Tentativi esauriti",
  "jobs.state.merged": "Unito",
  "jobs.phase.searching": "ricerca",
  "jobs.phase.downloading": "download",
  "jobs.phase.converting": "conversione",
  "jobs.phase.delivering": "consegna",
  "jobs.blocked.finalPathTaken":
    "Un altro file ha già il nome che uno dei suoi file dovrebbe prendere.",
  "jobs.blocked.fileMissing": "Uno dei suoi file non c’è più.",
  "jobs.blocked.unreadable": "Uno dei suoi file non si legge come musica.",
  "jobs.blocked.fileChanged": "Uno dei suoi file non è più quello consegnato.",
  "jobs.blocked.diskError": "Il disco ha rifiutato uno dei suoi file.",
  "jobs.blocked.serverError":
    "Il server non è riuscito a scrivere le sue tracce.",
  "jobs.error.unavailable": "Il worker non è riuscito a trovarlo.",
  "jobs.error.qualityUnavailable":
    "Non disponibile in una qualità che il worker accetta.",
  "jobs.error.rejectedContent":
    "Ciò che il worker ha trovato non era questo disco.",
  "jobs.error.timedOut": "Il worker ha esaurito il tempo.",
  "jobs.error.internal": "Il worker non è riuscito.",
  "jobs.error.publicationAbandoned":
    "La sua pubblicazione è stata abbandonata.",
  "jobs.error.editionUnknown": "MusicBrainz non conosce l’edizione richiesta.",
  "jobs.error.editionNotInGroup":
    "L’edizione richiesta appartiene a un altro disco.",
  "jobs.someone": "un ex membro",
  "jobs.untitled": "Richiesta senza titolo",
  "jobs.askedBy": "Richiesto da {names}",
  "jobs.nobodyLeft": "Nessuno lo chiede più",
  "jobs.editionNamed": "La richiesta indica la sua edizione.",
  "jobs.heldBy": "presso {name}",
  "jobs.attempt": "tentativo {count}",
  "jobs.progress": "Avanzamento di {title}",
  "jobs.delivered": {
    one: "{delivered} di {count} traccia consegnata",
    other: "{delivered} di {count} tracce consegnate",
  },
  "jobs.missing": {
    one: "{count} traccia mancante",
    other: "{count} tracce mancanti",
  },
  "jobs.approve": "Approva",
  "jobs.refuse": "Rifiuta",
  "jobs.cancel": "Ferma",
  "jobs.retry": "Riprova",
  "jobs.abandon": "Abbandona",
  "jobs.confirm": "Clicca di nuovo per confermare",
  "jobs.toDecide": "Da decidere",
  "jobs.running": "In corso",
  "jobs.done": "Concluse",
  "jobs.none": "Nessuno ha ancora chiesto nulla per questa libreria.",
  "jobs.incomplete":
    "Alcune richieste non sono state lette. Qui sotto può mancare una richiesta da decidere o una pubblicazione ferma.",
  "jobs.cut":
    "Negli elenchi qui sotto possono mancare richieste precedenti. Sono sotto «Richieste precedenti», dopo gli elenchi.",
  "jobs.older": "Richieste precedenti",
  "jobs.olderFailed": "Le richieste precedenti non sono state lette.",
  "jobs.actionFailed": "Non è stato possibile.",
  "jobs.catalogueDown":
    "MusicBrainz non può essere interrogato in questo momento. Riprova tra poco.",
  "jobs.changed": "Questa richiesta era già cambiata.",
  "jobs.abandonRunning":
    "I suoi file sono ancora in fase di ritiro. L’elenco dirà quando sarà finito.",
  "jobs.abandonAgain":
    "Questa volta non è stato possibile abbandonarla fino in fondo. Abbandonala di nuovo.",
  "jobs.namedEditionRefused":
    "L’edizione indicata da questa richiesta non può essere recuperata: MusicBrainz non la conosce, oppure appartiene a un altro disco. La richiesta può solo essere rifiutata.",
  "jobs.edition.title": "Edizione di {title}",
  "jobs.edition.close": "Chiudi",
  "jobs.edition.detail":
    "Un disco esiste in più edizioni, ognuna con le sue tracce. Il worker recupererà quella che scegli e nessun’altra.",
  "jobs.edition.none":
    "MusicBrainz non elenca alcuna edizione di questo disco con quel titolo. Incollane una qui sotto.",
  "jobs.edition.paste":
    "Non in elenco? Incolla l’indirizzo o l’identificativo di un’uscita MusicBrainz",
  "jobs.edition.pasteUnread": "Non è un’uscita MusicBrainz.",
  "jobs.edition.otherRecord":
    "Questa edizione appartiene a un disco diverso da quello richiesto.",
  "jobs.edition.unknown": "MusicBrainz non conosce questa uscita.",
  "jobs.edition.refused":
    "Questa edizione non può essere recuperata così com’è elencata.",
  "jobs.edition.conflict":
    "Non è stato possibile approvare questa edizione: la richiesta è cambiata nel frattempo, oppure un’altra richiesta indica già questa edizione.",
  "jobs.edition.approve": "Approva con questa edizione",
};
