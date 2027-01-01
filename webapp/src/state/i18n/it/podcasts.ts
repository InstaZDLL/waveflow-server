// Podcast subscriptions and episodes.
import type { TranslationValue } from "..";
import type { podcasts as en } from "../en/podcasts";

export const podcasts: Record<keyof typeof en, TranslationValue> = {
  "podcasts.detail":
    "I programmi che questo server segue, per tutti gli account",
  "podcasts.off":
    "I podcast sono disattivati su questo server. Ciò che era già stato salvato resta disponibile; non viene scaricato nulla di nuovo.",
  "podcasts.url": "Indirizzo del feed",
  "podcasts.shared":
    "Visibile a tutti gli account: chiunque su questo server vede il programma e può riprodurre gli episodi che scarica. Solo gli amministratori vedono l’indirizzo del feed.",
  "podcasts.subscribe": "Iscriviti",
  "podcasts.refresh": "Aggiorna tutti i feed",
  "podcasts.refreshing": "I feed vengono scaricati di nuovo.",
  "podcasts.reload": "Ricarica",
  "podcasts.empty": "Ancora nessun podcast.",
  "podcasts.emptyDetail":
    "Qui un amministratore si iscrive al feed di un programma. Il server ne scarica gli episodi, e tutti gli account di questo server possono ascoltarli.",
  "podcasts.addFirst": "Aggiungi il tuo primo podcast",
  "podcasts.channels": "Programmi",
  "podcasts.showing": "Stai vedendo gli episodi di {title}.",
  "podcasts.noEpisodes": "Questo feed non ha episodi.",
  "podcasts.episodes": { one: "{count} episodio", other: "{count} episodi" },
  "podcasts.failed": "ultimo aggiornamento non riuscito: {reason}",
  "podcasts.open": "Episodi",
  "podcasts.hide": "Nascondi",
  "podcasts.unsubscribe": "Annulla iscrizione",
  "podcasts.actions": "Azioni per {name}",
  "podcasts.download": "Scarica",
  "podcasts.play": "Riproduci {title}",
  "podcasts.pause": "Metti in pausa {title}",
  "podcasts.resumeAt": "riprende da {time}",
  "podcasts.left": "{time} rimanenti",
  "podcasts.finished": "Terminato",
  "podcasts.status.new": "non scaricato",
  "podcasts.status.downloading": "download in corso",
  "podcasts.status.waiting": "in attesa di download",
  "podcasts.status.downloadingPart": "download in corso · {progress}",
  "podcasts.status.completed": "pronto",
  "podcasts.status.error": "download non riuscito",
  "podcasts.status.deleted": "eliminato",
  "podcasts.conflict": "Questo server segue già quel feed.",
  "podcasts.refused":
    "Non è stato possibile scaricare o leggere il feed, oppure questo server non è autorizzato a raggiungere il suo indirizzo.",
  "podcasts.subscribeError": "Non è stato possibile aggiungere il feed.",
  "podcasts.mutationError": "Non ha funzionato. Riprova.",
  "podcasts.playbackError": "Impossibile riprodurre questo episodio.",
  // Downloads asked by any account (RFC-035).
  "podcasts.removeDownload": "Rimuovi il download",
  "podcasts.download.share": "I tuoi download occupano {used} su {limit}.",
  "podcasts.download.held": "I tuoi download occupano {used}.",
  "podcasts.download.accountFull":
    "I tuoi download occupano tutto lo spazio concesso a un account. Rimuovine uno per liberarne.",
  "podcasts.download.listenersFull":
    "Non c’è più spazio per i download su questo server. Torna disponibile quando un download viene rimosso.",
  "podcasts.download.busy":
    "Troppi episodi sono in attesa di essere scaricati. Riprova tra un momento.",
  "podcasts.download.hourSpent":
    "Hai chiesto tutti i download che un’ora consente. Riprova più tardi.",
  "podcasts.download.gone": "Questo episodio non può più essere scaricato.",
  "podcasts.download.notRemoved":
    "Non è stato possibile rimuovere il download in questo momento. Riprova.",
  "podcasts.download.noCopy":
    "Non c’è più alcun download di questo episodio da rimuovere.",
  "podcasts.error.shareExceeded":
    "non entrava nello spazio rimasto per i download",
  // The directory (RFC-034).
  "podcasts.discover": "Scopri",
  "podcasts.discover.browse": "Cerca un programma nell’elenco",
  "podcasts.discover.chart": "I programmi più ascoltati: {country}",
  "podcasts.discover.resultsFor": "Programmi trovati per «{term}»",
  "podcasts.discover.detail":
    "Dall’elenco di Apple Podcasts. Lo interroga questo server, mai il tuo browser.",
  "podcasts.discover.search": "Cerca programmi",
  "podcasts.discover.find": "Cerca",
  "podcasts.discover.genre": "Genere",
  "podcasts.discover.allGenres": "Tutti i generi",
  "podcasts.discover.backToChart": "Torna alla classifica",
  "podcasts.discover.shared":
    "Abbonarsi aggiunge il programma per tutti su questo server.",
  "podcasts.discover.listener":
    "I suoi episodi si potranno ascoltare dopo che un amministratore li avrà scaricati.",
  "podcasts.discover.added":
    "{title} è ora seguito da questo server, per tutti gli account.",
  "podcasts.discover.loading": "Interrogazione dell’elenco…",
  "podcasts.discover.none": "Nessun programma trovato.",
  "podcasts.discover.results": "Programmi dell’elenco",
  "podcasts.discover.explicit": "esplicito",
  "podcasts.discover.open": "Apri",
  "podcasts.discover.openNamed": "Apri {title}",
  "podcasts.discover.subscribeTo": "Abbonati a {title}",
  "podcasts.discover.subscribing": "Abbonamento…",
  "podcasts.discover.retry": "Riprova",
  "podcasts.discover.busy":
    "L’elenco riceve troppe richieste. Riprova tra un momento.",
  "podcasts.discover.hourSpent":
    "In quest’ora non si possono aggiungere altri podcast. Riprova più tardi.",
  "podcasts.discover.full":
    "L’elenco dei podcast è pieno. Un amministratore deve prima rimuoverne uno.",
  "podcasts.discover.accountFull":
    "Hai aggiunto tanti podcast quanti ne può un account.",
  "podcasts.discover.changed":
    "Il programma ha cambiato feed mentre veniva aggiunto. Riprova.",
  "podcasts.discover.gone": "L’elenco non riporta più questo programma.",
  "podcasts.discover.unreached": "L’elenco non ha risposto.",
  // Its genres, as the directory names them.
  "podcasts.genre.arts": "Arte",
  "podcasts.genre.comedy": "Umorismo",
  "podcasts.genre.education": "Istruzione",
  "podcasts.genre.kids": "Bambini e famiglia",
  "podcasts.genre.tvFilm": "TV e cinema",
  "podcasts.genre.music": "Musica",
  "podcasts.genre.religion": "Religione e spiritualità",
  "podcasts.genre.technology": "Tecnologia",
  "podcasts.genre.business": "Economia",
  "podcasts.genre.society": "Cultura e società",
  "podcasts.genre.fiction": "Narrativa",
  "podcasts.genre.history": "Storia",
  "podcasts.genre.trueCrime": "True crime",
  "podcasts.genre.news": "Notizie",
  "podcasts.genre.leisure": "Tempo libero",
  "podcasts.genre.government": "Governo",
  "podcasts.genre.health": "Salute e benessere",
  "podcasts.genre.science": "Scienze",
  "podcasts.genre.sports": "Sport",
};
