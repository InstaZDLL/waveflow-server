// What a member asks a library for (RFC-033).
import type { TranslationValue } from "..";
import type { requests as en } from "../en/requests";

export const requests: Record<keyof typeof en, TranslationValue> = {
  "requests.title": "Mes demandes",
  "requests.detail":
    "Les disques que vous avez demandés à ce serveur, et ce que chaque demande est devenue.",
  "requests.section": "Pas dans votre bibliothèque ?",
  "requests.sectionDetail":
    "Cherchez un disque sur MusicBrainz par son titre, et par son artiste pour préciser, puis demandez à la bibliothèque celui qu’elle n’a pas.",
  "requests.look": "Chercher sur MusicBrainz",
  "requests.recordTitle": "Titre du disque",
  "requests.recordArtist": "Artiste (facultatif)",
  "requests.setAside": {
    one: "{count} disque ressemble à un disque que la bibliothèque a déjà et n’est pas listé.",
    other:
      "{count} disques ressemblent à des disques que la bibliothèque a déjà et ne sont pas listés.",
  },
  "requests.showAll": "Les lister quand même",
  "requests.libraryUnread":
    "La bibliothèque n’a pas pu dire ce qu’elle a déjà, donc rien n’est écarté. Cherchez à nouveau pour le lui demander.",
  "requests.looking": "Interrogation de MusicBrainz…",
  "requests.lookFailed":
    "MusicBrainz ne peut pas être interrogé pour l’instant. Réessayez dans un moment.",
  "requests.nothingElse":
    "MusicBrainz ne liste rien pour cette recherche que la bibliothèque n’ait déjà.",
  "requests.offline":
    "Aucun worker n’est en ligne pour l’instant : une demande attend qu’il y en ait un.",
  "requests.ask": "Demander",
  "requests.dialogTitle": "Demander {title}",
  "requests.note": "Un mot pour la personne qui décide",
  "requests.noteHint": "Facultatif. L’édition que vous préférez, par exemple.",
  "requests.send": "Envoyer la demande",
  "requests.mine": "Voir mes demandes",
  "requests.error.off": "Cette bibliothèque ne prend plus de demandes.",
  "requests.error.already": "Vous avez déjà demandé ce disque.",
  "requests.error.limit":
    "Vous avez autant de demandes en cours dans cette bibliothèque qu’il est permis. Attendez que certaines se terminent, ou retirez-en une.",
  "requests.error.failed": "La demande n’a pas pu être envoyée.",
  "requests.error.unanswered":
    "Le serveur n’a pas répondu à temps, et la demande a peut-être été prise. Vérifiez vos demandes avant de la renvoyer.",
  "requests.state.pending": "En attente d’approbation",
  "requests.state.queued": "Approuvée, en attente d’un worker",
  "requests.state.claimed": "En cours de récupération",
  "requests.state.delivering": "En cours de livraison",
  "requests.state.publishing": "En cours d’ajout à la bibliothèque",
  "requests.state.succeeded": "Ajouté à la bibliothèque",
  "requests.state.notFound": "Introuvable",
  "requests.state.failed": "Échec",
  "requests.state.refused": "Refusée",
  "requests.state.cancelled": "Annulée",
  "requests.state.expired": "Abandonnée",
  "requests.state.merged": "Jointe à une autre demande",
  "requests.state.withdrawn": "Retirée",
  "requests.none": "Vous n’avez encore rien demandé.",
  "requests.search": "Chercher un disque",
  "requests.withdraw": "Retirer",
  "requests.withdrawFailed": "La demande n’a pas pu être retirée.",
  "requests.inLibrary": "dans {library}",
  "requests.yourNote": "Votre mot : {note}",
};
