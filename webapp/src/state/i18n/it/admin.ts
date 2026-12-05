// Administration, scans, maintenance and missing files.
import type { TranslationValue } from "..";
import type { admin as en } from "../en/admin";

export const admin: Record<keyof typeof en, TranslationValue> = {
  "admin.title": "Amministrazione",
  "admin.detail": "Librerie, scansioni e account",
  "admin.libraries": "Librerie",
  "admin.libraryName": "Nome della libreria",
  "admin.libraryPath": "Percorso assoluto della cartella sul server",
  "admin.registering": "Aggiunta in corso…",
  "admin.register": "Aggiungi e scansiona",
  "admin.scan": "Scansiona ora",
  "admin.accounts": "Account",
  "admin.webPassword": "Password web, almeno 12 caratteri",
  "admin.creating": "Creazione in corso…",
  "admin.oidcSubjectOptional":
    "Il suo identificativo su {provider} (facoltativo)",
  "admin.passwordsOff":
    "Le password sono disattivate: questo account accede con {provider}. Indica il suo identificativo per collegarlo subito, oppure inviagli un invito una volta creato.",
  "admin.unlinkedBeforeSwitch":
    "Non collegati a {provider}: {names}. Una volta disattivate le password, questi account non potranno accedere finché non saranno collegati.",
  "admin.unlinked":
    "Non collegati a {provider}, quindi senza modo di accedere: {names}. Invia un invito a ciascuno.",
  "admin.methodsError":
    "Non è stato possibile sapere se questo server accetta le password, quindi non si può ancora creare alcun account.",
  "admin.methodsRetry": "Riprova",
  "admin.create": "Crea account",
  "admin.enable": "Attiva",
  "admin.disable": "Disattiva",
  "admin.currentAccount": "Non puoi disattivare l’account che stai usando",
  "admin.libraryError":
    "Non è stato possibile aggiungere il percorso della libreria.",
  "admin.accountError": "Non è stato possibile creare l’account.",
  "admin.statusError": "Non è stato possibile cambiare lo stato dell’account.",
  "admin.accountDelete": "Elimina account",
  "admin.accountDeleteWarning":
    "Eliminare {username} cancella l’account e tutto ciò che possiede: playlist, preferiti, valutazioni, cronologia, condivisioni, dispositivi e token. Niente lo ripristina; disattivarlo invece conserva tutto.",
  "admin.accountDeleteConfirm": "Elimina {username}",
  "admin.accountDeleteOwnsLibrary":
    "Questo account possiede una libreria, che sparirebbe con lui. Disattivalo invece.",
  "admin.accountDeleteError": "Non è stato possibile eliminare l’account.",
  "admin.scanError": "Non è stato possibile avviare la scansione.",
  "admin.scanQueued": "Scansione {id} in coda.",
  "admin.initialScan": "Scansione iniziale {id} in coda.",
  "admin.scanning": "Scansione in corso",
  "admin.nowPlaying": "In riproduzione ora",
  "admin.nobodyListening": "Nessuno sta ascoltando in questo momento.",
  "admin.transcoding": "Transcodifica",
  "admin.transcodingOpen": "Disponibile",
  "admin.transcodingFull": "Tutti i posti occupati",
  "admin.transcodingUnavailable": "Non disponibile",
  "admin.transcodingOriginals":
    "Questo server non può transcodificare. Ogni ascoltatore riceve il file originale, qualunque formato chieda il suo client.",
  "admin.transcodingRefused":
    "Una nuova transcodifica viene rifiutata finché una in corso non termina. Gli originali, e ciò che la cache di transcodifica contiene già, si riproducono comunque.",
  "admin.transcodingActive": "In corso",
  "admin.transcodingCount": "{active} su {limit}",
  "admin.transcodingPerAccount": "Per account",
  "admin.transcodingPerAccountLimit": {
    one: "{count} alla volta",
    other: "{count} alla volta",
  },
  "admin.transcodingFormats": "Formati di uscita",
  "admin.transcodingError":
    "Non è stato possibile leggere lo stato della transcodifica.",
  "admin.tokens": "Token API di {username}",
  "admin.tokenName": "A cosa serve?",
  "admin.tokenCreate": "Genera",
  "admin.tokenOnce": "Copialo ora. Viene mostrato una sola volta e mai più:",
  "admin.tokenError": "Non è stato possibile generare il token.",
  "admin.tokenRevoke": "Revoca",
  "admin.tokenUsed": "già usato",
  "admin.tokenUnused": "mai usato",
  "admin.tokenNone": "Nessun token per questo account.",
  "admin.members": "Chi può vedere questa libreria",
  "admin.memberRole": "Ruolo",
  "admin.memberRemove": "Rimuovi",
  "admin.memberOwner": "proprietario, e lo resta",
  "admin.memberAdd": "Dai accesso a",
  "admin.memberChoose": "Scegli un account…",
  "admin.memberError": "Non è stato possibile modificare questo accesso.",
  "admin.roleAdmin": "amministratore",
  "admin.roleUser": "utente",
  "admin.roleOwner": "proprietario",
  "admin.roleManager": "gestore",
  "admin.roleListener": "ascoltatore",
  "admin.accountLibraries": {
    one: "{count} libreria",
    other: "{count} librerie",
  },
  "admin.manage": "Nome, cartella ed eliminazione",
  "admin.rename": "Nome",
  "admin.path": "Cartella sul server",
  "admin.followLinks":
    "Segui i link simbolici la cui destinazione resta dentro la libreria",
  "admin.watch":
    "Tieni d’occhio la cartella e scansiona ciò che cambia (da disattivare per una condivisione di rete modificata da altri computer)",
  "admin.acceptsUploads":
    "Accetta caricamenti: proprietari e gestori possono aggiungere file qui. Il server li scrive in questa cartella, che deve quindi essere scrivibile (con Docker, montala senza :ro)",
  "admin.save": "Salva",
  "admin.saved": "Salvato.",
  "admin.savedScan": "Salvato. Scansione {id} in coda.",
  "admin.saveError":
    "Non è stato possibile salvare la modifica. La cartella deve esistere sul server e non può essere un link simbolico.",
  "admin.saveBusy":
    "La libreria è in fase di scansione, oppure un’altra libreria usa già quella cartella. Riprova al termine della scansione.",
  "admin.delete": "Elimina questa libreria",
  "admin.deleteNote":
    "Rimuove la libreria dal catalogo per tutti i membri: i suoi brani, album e artisti, con le relative voci nelle playlist, i preferiti e gli ascolti. Nessun file sul disco viene toccato. Digita il nome della libreria per confermare.",
  "admin.deleteConfirm": "Il nome della libreria, per confermare",
  "admin.deleteButton": "Elimina per sempre",
  "admin.deleted":
    "{name} è stata eliminata: {tracks} brani sono usciti dal catalogo.",
  "admin.deleteError": "Non è stato possibile eliminare la libreria.",
  "scan.connecting": "In attesa della prima lettura…",
  "scan.queued": "In coda",
  "scan.running": "Scansione in corso",
  "scan.completed": "Completata",
  "scan.failed": "Non riuscita",
  "scan.progress": "Avanzamento della scansione",
  "scan.counted": "{processed} file su {total}",
  "scan.tally":
    "{added} aggiunti · {updated} aggiornati · {moved} spostati · {skipped} invariati · {errors} errori",
  "scan.lost":
    "Non è stato possibile aprire il flusso di avanzamento. La scansione in sé non ne risente.",
  "scan.leftOut": "{excluded} esclusi · {links} link non seguiti",
  "maintenance.sections": "Sezioni di manutenzione",
  "maintenance.none":
    "In questa libreria non c’è nulla di cui tu debba occuparti.",
  "missing.total": {
    one: "{count} file che le scansioni non trovano più",
    other: "{count} file che le scansioni non trovano più",
  },
  "missing.nothing": "Ogni file è dove il catalogo se lo aspetta.",
  "missing.notYours":
    "Solo i proprietari e i gestori di questa libreria, e gli amministratori, ne vedono i file mancanti.",
  "missing.note":
    "Questi brani restano nel catalogo, con i loro preferiti, le voci nelle playlist e gli ascolti, finché non vengono rimossi dal catalogo; se un file ricompare prima, conserva il suo brano. Per un certo periodo la rimozione si può annullare, poi il brano, insieme a tutto ciò che vi è collegato per ogni membro, sparisce per sempre.",
  "missing.since": "mancante dal {date}",
  "missing.cost":
    "{playlists} nelle playlist · {favorites} preferiti · {plays} ascolti",
  "missing.select": "Seleziona {title}",
  "missing.purgeSelected": "Rimuovi dal catalogo i selezionati ({count})",
  "missing.purgeAll": "Rimuovili tutti dal catalogo",
  "missing.confirm": "Conferma: rimuovi {count} dal catalogo",
  "missing.purged": {
    one: "{count} brano rimosso dal catalogo.",
    other: "{count} brani rimossi dal catalogo.",
  },
  "missing.scanning":
    "La libreria è in fase di scansione. Riprova al termine della scansione.",
  "missing.failed": "La rimozione non è riuscita. Riprova.",
  "missing.more": "Mostra altri",
  "missing.purgedUntil": {
    one: "{count} brano rimosso dal catalogo. Puoi ripristinarlo fino al {date}.",
    other:
      "{count} brani rimossi dal catalogo. Puoi ripristinarli fino al {date}.",
  },
  "missing.purgedTitle": {
    one: "Rimosso, ancora ripristinabile ({count})",
    other: "Rimossi, ancora ripristinabili ({count})",
  },
  "missing.purgedNote":
    "Di questi non è ancora andato perso nulla. Una volta ripristinato, un brano torna tra i file mancanti con tutto ciò che vi era collegato; se il file ricompare, il brano si ripristina da solo.",
  "missing.deletedAfter": "cancellato per sempre dopo il {date}",
  "missing.restore": "Ripristina",
  "missing.restoreOne": "Ripristina {title}",
  "missing.restoreAll": "Ripristinali tutti",
  "missing.restored": {
    one: "{count} brano ripristinato.",
    other: "{count} brani ripristinati.",
  },
  "missing.restoreFailed": "Il ripristino non è riuscito. Riprova.",
  // The update check (RFC-028).
  "update.askTitle": "Cercare nuove versioni?",
  "update.askBody":
    "Una volta al giorno, questo server può chiedere a download.waveflow.app qual è la versione più recente e avvisare gli amministratori quando ne esce una. La richiesta contiene la versione di questo server e nient’altro su di lui. Puoi cambiare idea in Impostazioni › Amministrazione.",
  "update.askYes": "Controlla una volta al giorno",
  "update.askNo": "Non controllare",
  "update.title": "WaveFlow Server {version} è disponibile",
  "update.current": "Questo server esegue la {current}.",
  "update.howTo":
    "Con Docker, scarica la nuova immagine e ricrea il container. Con un archivio, scarica il nuovo e sostituisci la cartella, tenendo la tua cartella dei dati.",
  "update.notes": "Note di rilascio e download",
  "update.later": "Più tardi",
  "update.dismiss": "Non mostrare più questa versione",
  "update.panel": "Aggiornamenti",
  "update.enabled":
    "Questo server cerca nuove versioni su download.waveflow.app una volta al giorno.",
  "update.disabled": "Questo server non cerca nuove versioni.",
  "update.policyOn": "Attivato da WAVEFLOW_UPDATE_CHECK=on.",
  "update.policyOff": "Disattivato da WAVEFLOW_UPDATE_CHECK=off.",
  "update.turnOn": "Controlla una volta al giorno",
  "update.turnOff": "Smetti di controllare",
  "update.lastChecked": "Ultimo controllo: {when}.",
  "update.failed":
    "L’ultimo controllo non ha potuto leggere l’elenco delle versioni.",
  "update.upToDate": "{current} è la versione più recente.",
  "update.available": "{version} è disponibile.",
  "update.saveError": "Non è stato possibile salvare l’impostazione.",
  "update.never": "Non ancora controllato.",
  "admin.acquisition": "Acquisizione",
  "admin.acquisitionDetail":
    "Trasferimenti in diretta sul tunnel privato, richieste in attesa di una decisione e le uscite che nulla è riuscito a trovare.",
  "admin.acqDown": "Download",
  "admin.acqUp": "Upload",
  "admin.acqDownloaded": "Scaricato",
  "admin.acqUploaded": "Caricato",
  "admin.acqActive": "Attivi",
  "admin.acqQueued": "In coda",
  "admin.acqLastHour": "Trasferimenti dell'ultima ora",
  "admin.acqRange": "Intervallo di tempo",
  "admin.acqQuality": "Qualità di acquisizione",
  "admin.acqQualityHint":
    "Le nuove acquisizioni vengono convertite in questa qualità.",
  "admin.acqQualityLocked": "Impostato dal deployment: {quality}",
  "admin.acqPeak": "Picco {speed}",
  "admin.acqNoSamples": "In attesa dei primi campioni…",
  "admin.acqReconnecting": "Riconnessione…",
  "admin.acqRequests": "Richieste",
  "admin.acqNoRequests": "Nessuna richiesta attende l'approvazione.",
  "admin.acqDecided": "Decisioni recenti",
  "admin.acqGaps": "Mancanti",
  "admin.acqNoGaps": "Ogni richiesta è stata trovata.",
  "admin.acqApprove": "Approva",
  "admin.acqRefuse": "Rifiuta",
  "admin.acqRequestedBy": "Richiesta da {user}",
  "admin.acqUnknownUser": "un ascoltatore",
  "admin.acqPending": "In attesa",
  "admin.acqAcquiring": "Ricerca…",
  "admin.acqApproved": "Acquisito",
  "admin.acqRefused": "Rifiutato",
  "admin.acqNotFound": "Non trovato",
  "admin.acqActionError": "Impossibile salvare questa decisione.",
};
