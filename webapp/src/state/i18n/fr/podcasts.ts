// Podcast subscriptions and episodes.
import type { TranslationValue } from "..";
import type { podcasts as en } from "../en/podcasts";

export const podcasts: Record<keyof typeof en, TranslationValue> = {
  "podcasts.detail": "Les émissions que suit ce serveur, pour tous les comptes",
  "podcasts.off":
    "Les podcasts sont désactivés sur ce serveur. Ce qui a été conservé reste lisible ; rien de nouveau n’est récupéré.",
  "podcasts.url": "Adresse du flux",
  "podcasts.shared":
    "Visible par tous les comptes : chacun sur ce serveur voit l’émission et peut écouter les épisodes téléchargés. Seuls les administrateurs voient l’adresse du flux.",
  "podcasts.subscribe": "S’abonner",
  "podcasts.refresh": "Actualiser tous les flux",
  "podcasts.refreshing": "Les flux sont en cours de récupération.",
  "podcasts.reload": "Recharger",
  "podcasts.empty": "Aucun podcast pour l’instant.",
  "podcasts.emptyDetail":
    "Un administrateur abonne le serveur au flux d’une émission ici. Le serveur télécharge ses épisodes, et tous les comptes de ce serveur peuvent les écouter.",
  "podcasts.addFirst": "Ajouter votre premier podcast",
  "podcasts.channels": "Émissions",
  "podcasts.showing": "Épisodes de {title} affichés.",
  "podcasts.noEpisodes": "Ce flux ne contient aucun épisode.",
  "podcasts.episodes": {
    one: "{count} épisode",
    other: "{count} épisodes",
  },
  "podcasts.failed": "dernière récupération en échec : {reason}",
  "podcasts.open": "Épisodes",
  "podcasts.hide": "Masquer",
  "podcasts.unsubscribe": "Se désabonner",
  "podcasts.actions": "Actions pour {name}",
  "podcasts.download": "Télécharger",
  "podcasts.play": "Lire {title}",
  "podcasts.pause": "Mettre en pause {title}",
  "podcasts.resumeAt": "reprise à {time}",
  "podcasts.left": "il reste {time}",
  "podcasts.finished": "Terminé",
  "podcasts.status.new": "non téléchargé",
  "podcasts.status.downloading": "téléchargement en cours",
  "podcasts.status.waiting": "en attente de téléchargement",
  "podcasts.status.downloadingPart": "téléchargement en cours · {progress}",
  "podcasts.status.completed": "prêt",
  "podcasts.status.error": "échec du téléchargement",
  "podcasts.status.deleted": "supprimé",
  "podcasts.conflict": "Ce serveur suit déjà ce flux.",
  "podcasts.refused":
    "Le flux n’a pas pu être récupéré ou lu, ou son adresse n’est pas joignable par ce serveur.",
  "podcasts.subscribeError": "Le flux n’a pas pu être ajouté.",
  "podcasts.mutationError": "Cela n’a pas fonctionné. Réessayez.",
  "podcasts.playbackError": "Cet épisode n’a pas pu être lu.",
  // Downloads asked by any account (RFC-035).
  "podcasts.removeDownload": "Retirer le téléchargement",
  "podcasts.download.share": "Vos téléchargements occupent {used} sur {limit}.",
  "podcasts.download.held": "Vos téléchargements occupent {used}.",
  "podcasts.download.accountFull":
    "Vos téléchargements occupent toute la place accordée à un compte. Retirez-en un pour en libérer.",
  "podcasts.download.listenersFull":
    "Il n’y a plus de place pour les téléchargements sur ce serveur. Elle revient quand un téléchargement est retiré.",
  "podcasts.download.busy":
    "Trop d’épisodes attendent d’être téléchargés. Réessayez dans un instant.",
  "podcasts.download.hourSpent":
    "Vous avez demandé autant de téléchargements qu’une heure en permet. Réessayez plus tard.",
  "podcasts.download.gone": "Cet épisode ne peut plus être téléchargé.",
  "podcasts.download.notRemoved":
    "Le téléchargement n’a pas pu être retiré pour l’instant. Réessayez.",
  "podcasts.download.noCopy":
    "Il n’y a plus de téléchargement de cet épisode à retirer.",
  "podcasts.error.shareExceeded":
    "il ne tenait pas dans la place restante pour les téléchargements",
  // The directory (RFC-034).
  "podcasts.discover": "Découvrir",
  "podcasts.discover.browse": "Chercher une émission dans l’annuaire",
  "podcasts.discover.chart": "Les émissions les plus écoutées : {country}",
  "podcasts.discover.resultsFor": "Émissions trouvées pour « {term} »",
  "podcasts.discover.detail":
    "Depuis l’annuaire Apple Podcasts. C’est ce serveur qui l’interroge, jamais votre navigateur.",
  "podcasts.discover.search": "Chercher une émission",
  "podcasts.discover.find": "Chercher",
  "podcasts.discover.genre": "Genre",
  "podcasts.discover.allGenres": "Tous les genres",
  "podcasts.discover.backToChart": "Revenir au classement",
  "podcasts.discover.shared":
    "S’abonner ajoute l’émission pour tout le monde sur ce serveur.",
  "podcasts.discover.listener":
    "Ses épisodes pourront être écoutés une fois téléchargés par un administrateur.",
  "podcasts.discover.added":
    "{title} est maintenant suivie par ce serveur, pour tous les comptes.",
  "podcasts.discover.loading": "Interrogation de l’annuaire…",
  "podcasts.discover.none": "Aucune émission trouvée.",
  "podcasts.discover.results": "Émissions de l’annuaire",
  "podcasts.discover.explicit": "explicite",
  "podcasts.discover.open": "Ouvrir",
  "podcasts.discover.openNamed": "Ouvrir {title}",
  "podcasts.discover.subscribeTo": "S’abonner à {title}",
  "podcasts.discover.subscribing": "Abonnement…",
  "podcasts.discover.retry": "Réessayer",
  "podcasts.discover.busy":
    "L’annuaire est trop sollicité. Réessayez dans un instant.",
  "podcasts.discover.hourSpent":
    "Plus aucun podcast ne peut être ajouté cette heure-ci. Réessayez plus tard.",
  "podcasts.discover.full":
    "La liste des podcasts est pleine. Un administrateur doit d’abord en retirer un.",
  "podcasts.discover.accountFull":
    "Vous avez ajouté autant de podcasts qu’un compte le peut.",
  "podcasts.discover.changed":
    "L’émission a changé de flux pendant son ajout. Réessayez.",
  "podcasts.discover.gone": "L’annuaire ne liste plus cette émission.",
  "podcasts.discover.unreached": "L’annuaire n’a pas répondu.",
  // Its genres, as the directory names them.
  "podcasts.genre.arts": "Arts",
  "podcasts.genre.comedy": "Humour",
  "podcasts.genre.education": "Éducation",
  "podcasts.genre.kids": "Enfants et famille",
  "podcasts.genre.tvFilm": "Télévision et cinéma",
  "podcasts.genre.music": "Musique",
  "podcasts.genre.religion": "Religion et spiritualité",
  "podcasts.genre.technology": "Technologies",
  "podcasts.genre.business": "Affaires",
  "podcasts.genre.society": "Culture et société",
  "podcasts.genre.fiction": "Fiction",
  "podcasts.genre.history": "Histoire",
  "podcasts.genre.trueCrime": "Faits divers",
  "podcasts.genre.news": "Actualités",
  "podcasts.genre.leisure": "Loisirs",
  "podcasts.genre.government": "Gouvernement",
  "podcasts.genre.health": "Forme et santé",
  "podcasts.genre.science": "Sciences",
  "podcasts.genre.sports": "Sports",
};
