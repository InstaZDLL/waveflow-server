// What a member asks a library for (RFC-033).
import type { TranslationValue } from "..";
import type { requests as en } from "../en/requests";

export const requests: Record<keyof typeof en, TranslationValue> = {
  "requests.title": "Le mie richieste",
  "requests.detail":
    "I dischi che hai chiesto a questo server e che cosa ne è stato di ogni richiesta.",
  "requests.section": "Non è nella tua libreria?",
  "requests.sectionDetail":
    "Cerca un disco su MusicBrainz per titolo, e per artista per restringere, poi chiedi alla libreria quello che non ha.",
  "requests.look": "Cerca su MusicBrainz",
  "requests.recordTitle": "Titolo del disco",
  "requests.recordArtist": "Artista (facoltativo)",
  "requests.setAside": {
    one: "{count} disco somiglia a uno che la libreria ha già e non è elencato.",
    other:
      "{count} dischi somigliano a dischi che la libreria ha già e non sono elencati.",
  },
  "requests.showAll": "Elencali comunque",
  "requests.libraryUnread":
    "Non è stato possibile chiedere alla libreria che cosa ha già, quindi nulla è messo da parte. Cerca di nuovo per chiederglielo.",
  "requests.looking": "Interrogazione di MusicBrainz…",
  "requests.lookFailed":
    "Al momento MusicBrainz non può essere interrogato. Riprova tra un momento.",
  "requests.nothingElse":
    "Per questa ricerca MusicBrainz non elenca nulla che la libreria non abbia già.",
  "requests.offline":
    "Al momento nessun worker è in linea: una richiesta aspetta finché ce n’è uno.",
  "requests.ask": "Richiedi",
  "requests.dialogTitle": "Richiedi {title}",
  "requests.note": "Una nota per chi decide",
  "requests.noteHint": "Facoltativa. Quale edizione preferisci, per esempio.",
  "requests.send": "Invia la richiesta",
  "requests.mine": "Vedi le mie richieste",
  "requests.error.off": "Questa libreria non accetta più richieste.",
  "requests.error.already": "Hai già richiesto questo disco.",
  "requests.error.limit":
    "In questa libreria hai tante richieste in corso quante ne sono consentite. Aspetta che alcune finiscano o ritirane una.",
  "requests.error.failed": "Non è stato possibile inviare la richiesta.",
  "requests.error.unanswered":
    "Il server non ha risposto in tempo e la richiesta potrebbe essere stata registrata. Controlla le tue richieste prima di inviarla di nuovo.",
  "requests.state.pending": "In attesa di approvazione",
  "requests.state.queued": "Approvata, in attesa di un worker",
  "requests.state.claimed": "In recupero",
  "requests.state.delivering": "In consegna",
  "requests.state.publishing": "In aggiunta alla libreria",
  "requests.state.succeeded": "Aggiunto alla libreria",
  "requests.state.notFound": "Non trovato",
  "requests.state.failed": "Non riuscita",
  "requests.state.refused": "Rifiutata",
  "requests.state.cancelled": "Annullata",
  "requests.state.expired": "Abbandonata",
  "requests.state.merged": "Unita a un’altra richiesta",
  "requests.state.withdrawn": "Ritirata",
  "requests.none": "Non hai ancora richiesto nulla.",
  "requests.search": "Cerca un disco",
  "requests.withdraw": "Ritira",
  "requests.withdrawFailed": "Non è stato possibile ritirare la richiesta.",
  "requests.inLibrary": "in {library}",
  "requests.yourNote": "La tua nota: {note}",
};
