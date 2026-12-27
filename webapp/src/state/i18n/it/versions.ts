// The versions of a track, and a library's duplicates (RFC-036).
import type { TranslationValue } from "..";
import type { versions as en } from "../en/versions";

export const versions: Record<keyof typeof en, TranslationValue> = {
  "versions.mark": { one: "{count} versione", other: "{count} versioni" },
  "versions.title": "Versioni",
  "versions.note":
    "La stessa registrazione in più file. Uno di essi rappresenta il brano ovunque sia elencato; gli altri restano riproducibili dai propri link e nelle playlist che li contengono.",
  "versions.standing": "Mostrata",
  "versions.pinned": "Fissata",
  "versions.received": "Ricevuta",
  "versions.filed": "Sul disco",
  "versions.pin": "Mostra questa",
  "versions.unpin": "Non fissare più",
  "versions.pinFailed": "Impossibile salvare la scelta.",
  "versions.loadError": "Impossibile caricare le versioni.",
  "duplicates.total": {
    one: "{count} brano con più versioni",
    other: "{count} brani con più versioni",
  },
  "duplicates.nothing": "Nessun brano ha più versioni.",
  "duplicates.note":
    "Ogni gruppo è una registrazione presente in più file. Fissare una versione la rende quella mostrata da ogni elenco. Qui si può eliminare solo un file ricevuto dal server, mai uno collocato sul disco, e mai l’ultima versione di un brano.",
  "duplicates.notYours":
    "Solo i proprietari e i gestori di una libreria ne vedono i duplicati.",
  "duplicates.exact": "Stessi byte",
  "duplicates.more": "Mostra altro",
  "duplicates.delete": "Elimina file",
  "duplicates.confirmTitle": "Eliminare questo file?",
  "duplicates.confirmBody":
    "Il file e il suo brano vengono eliminati e non vengono ripristinati. Lo stesso file inviato di nuovo sarebbe un brano nuovo.",
  "duplicates.cost":
    "Se ne vanno con lui, fra tutti gli account: {list}. Non vengono trasferiti alla versione che resta.",
  "duplicates.cost.favorites": {
    one: "{count} preferito",
    other: "{count} preferiti",
  },
  "duplicates.cost.ratings": {
    one: "{count} valutazione",
    other: "{count} valutazioni",
  },
  "duplicates.cost.playlists": {
    one: "{count} voce di playlist",
    other: "{count} voci di playlist",
  },
  "duplicates.costNone":
    "Su questa versione non c’è nulla: nessun preferito, nessuna valutazione, nessuna voce di playlist.",
  "duplicates.blocked.last":
    "È l’unica versione del suo brano. Non si elimina da qui.",
  "duplicates.blocked.upload":
    "È in corso un invio dello stesso file. Riprova quando è terminato.",
  "duplicates.blocked.expired":
    "Un invio dello stesso file è scaduto. L’eliminazione lo rimuove per prima cosa, ed è rifiutata se non ci riesce.",
  "duplicates.blocked.publishing":
    "Un worker sta pubblicando questo file. Riprova quando ha terminato.",
  "duplicates.confirm": "Elimina",
  "duplicates.deleted": "Eliminato.",
  "duplicates.took": "Rimossi con lui: {list}.",
  "duplicates.deletedPending":
    "Il brano è eliminato. Il disco non ha ancora rilasciato il file; il server riproverà da solo.",
  "duplicates.deletedLeft":
    "Il brano è eliminato. Il file non è più tra quelli che il server può rimuovere, e resta sul disco.",
  "duplicates.refused":
    "Non eliminato: la libreria è in scansione, è l’ultima versione, oppure il file è in uso. Riprova tra un momento.",
  "duplicates.unavailable":
    "Il disco non ha risposto. Non è stato eliminato nulla; riprova.",
  "duplicates.gone":
    "Questo file non può più essere eliminato da qui: è scomparso o non è più il file ricevuto dal server.",
  "duplicates.failed": "Impossibile eliminare il file.",
  "duplicates.previewFailed":
    "Impossibile leggere ciò che l’eliminazione porterebbe via.",
};
