// A library's requests and the workers that fetch them (RFC-033).
import type { TranslationValue } from "..";
import type { jobs as en } from "../en/jobs";

export const jobs: Record<keyof typeof en, TranslationValue> = {
  "jobs.detail":
    "Ce que les membres demandent à cette bibliothèque, et les workers qui vont le chercher.",
  "jobs.notYours":
    "Seuls les propriétaires et gestionnaires de cette bibliothèque décident de ses demandes.",
  "jobs.kind.release": "Albums et autres sorties",
  "jobs.policy.title": "Demander des disques",
  "jobs.policy.detail":
    "Si les membres de cette bibliothèque peuvent demander de la musique qu’elle n’a pas, et si chaque demande vous attend.",
  "jobs.policy.off": "Désactivé : personne ne peut demander",
  "jobs.policy.manual": "Chaque demande attend une approbation",
  "jobs.policy.auto":
    "Mise en file aussitôt quand la demande nomme son édition",
  "jobs.policy.error": "Le choix n’a pas pu être enregistré.",
  "jobs.grants.title": "Workers dans cette bibliothèque",
  "jobs.grants.detail":
    "Un worker ne fait ici que ce que vous lui accordez, parmi ce qu’il a déclaré. Rien n’est accordé tant que vous ne l’avez pas coché.",
  "jobs.grants.error": "L’accord n’a pas pu être enregistré.",
  "jobs.grants.none":
    "Aucun worker n’est enregistré sur ce serveur. C’est un administrateur qui les enregistre.",
  "jobs.grants.disabled": "désactivé par un administrateur",
  "jobs.grants.of": "Ce que {name} peut faire dans cette bibliothèque",
  "jobs.grants.notInForce": "sans effet pour l’instant",
  "jobs.grants.declaresNothing":
    "Il n’a rien déclaré qui puisse lui être accordé.",
  "jobs.capability.acquireRelease":
    "Aller chercher des albums et autres sorties",
  "jobs.capability.acquireRecording":
    "Aller chercher des enregistrements isolés",
  "jobs.capability.acquireClip": "Aller chercher des clips",
  "jobs.capability.catalogRead": "Lire le catalogue de cette bibliothèque",
  "jobs.capability.audioRead": "Lire l’audio de cette bibliothèque",
  "jobs.capability.deliver": "Livrer des fichiers à cette bibliothèque",
  "jobs.capability.requestCreate": "Proposer ses propres demandes",
  "jobs.state.pending": "À décider",
  "jobs.state.queued": "En file",
  "jobs.state.claimed": "En cours",
  "jobs.state.delivering": "Livraison",
  "jobs.state.publishing": "Publication",
  "jobs.state.blocked": "Arrêté",
  "jobs.state.succeeded": "Terminé",
  "jobs.state.notFound": "Introuvable",
  "jobs.state.failed": "Échec",
  "jobs.state.refused": "Refusé",
  "jobs.state.cancelled": "Annulé",
  "jobs.state.expired": "Tentatives épuisées",
  "jobs.state.merged": "Fusionné",
  "jobs.phase.searching": "recherche",
  "jobs.phase.downloading": "téléchargement",
  "jobs.phase.converting": "conversion",
  "jobs.phase.delivering": "livraison",
  "jobs.blocked.finalPathTaken":
    "Un autre fichier porte déjà le nom qu’un de ses fichiers devait prendre.",
  "jobs.blocked.fileMissing": "Un de ses fichiers n’est plus là.",
  "jobs.blocked.unreadable":
    "Un de ses fichiers ne se lit pas comme de la musique.",
  "jobs.blocked.fileChanged":
    "Un de ses fichiers n’est plus celui qui a été livré.",
  "jobs.blocked.diskError": "Le disque a refusé un de ses fichiers.",
  "jobs.blocked.serverError": "Le serveur a échoué en écrivant ses pistes.",
  "jobs.error.unavailable": "Le worker ne l’a pas trouvé.",
  "jobs.error.qualityUnavailable":
    "Indisponible dans une qualité que le worker accepte.",
  "jobs.error.rejectedContent":
    "Ce que le worker a trouvé n’était pas ce disque.",
  "jobs.error.timedOut": "Le worker a manqué de temps.",
  "jobs.error.internal": "Le worker a échoué.",
  "jobs.error.publicationAbandoned": "Sa publication a été abandonnée.",
  "jobs.error.editionUnknown": "MusicBrainz ne connaît pas l’édition demandée.",
  "jobs.error.editionNotInGroup":
    "L’édition demandée appartient à un autre disque.",
  "jobs.someone": "un ancien membre",
  "jobs.untitled": "Demande sans titre",
  "jobs.askedBy": "Demandé par {names}",
  "jobs.nobodyLeft": "Plus personne ne le demande",
  "jobs.editionNamed": "La demande nomme son édition.",
  "jobs.heldBy": "chez {name}",
  "jobs.attempt": "tentative {count}",
  "jobs.progress": "Avancement de {title}",
  "jobs.delivered": {
    one: "{delivered} sur {count} piste livrée",
    other: "{delivered} sur {count} pistes livrées",
  },
  "jobs.missing": {
    one: "{count} piste manquante",
    other: "{count} pistes manquantes",
  },
  "jobs.approve": "Approuver",
  "jobs.refuse": "Refuser",
  "jobs.cancel": "Arrêter",
  "jobs.retry": "Réessayer",
  "jobs.abandon": "Abandonner",
  "jobs.confirm": "Cliquez encore pour confirmer",
  "jobs.toDecide": "À décider",
  "jobs.running": "En cours",
  "jobs.done": "Terminées",
  "jobs.none": "Personne n’a encore rien demandé à cette bibliothèque.",
  "jobs.incomplete":
    "Certaines demandes n’ont pas pu être lues. Il peut manquer ci-dessous une demande à décider ou une publication arrêtée.",
  "jobs.cut":
    "Il peut manquer des demandes plus anciennes dans les listes ci-dessous. Elles sont sous « Demandes plus anciennes », après les listes.",
  "jobs.older": "Demandes plus anciennes",
  "jobs.olderFailed": "Les demandes plus anciennes n’ont pas pu être lues.",
  "jobs.actionFailed": "Cela n’a pas pu être fait.",
  "jobs.catalogueDown":
    "MusicBrainz ne peut pas être interrogé pour l’instant. Réessayez dans un moment.",
  "jobs.changed": "Cette demande avait déjà changé d’état.",
  "jobs.abandonRunning":
    "Ses fichiers sont encore en train d’être repris. La liste dira quand ce sera fini.",
  "jobs.abandonAgain":
    "Elle n’a pas pu être abandonnée jusqu’au bout cette fois. Abandonnez-la de nouveau.",
  "jobs.namedEditionRefused":
    "L’édition que nomme cette demande ne peut pas être récupérée : MusicBrainz ne la connaît pas, ou elle appartient à un autre disque. La demande ne peut qu’être refusée.",
  "jobs.edition.title": "Édition de {title}",
  "jobs.edition.close": "Fermer",
  "jobs.edition.detail":
    "Un disque existe en plusieurs éditions, chacune avec ses pistes. Le worker ira chercher celle que vous choisissez et aucune autre.",
  "jobs.edition.none":
    "MusicBrainz ne liste aucune édition de ce disque sous ce titre. Collez-en une ci-dessous.",
  "jobs.edition.paste":
    "Pas dans la liste ? Collez l’adresse ou l’identifiant d’une sortie MusicBrainz",
  "jobs.edition.pasteUnread": "Ce n’est pas une sortie MusicBrainz.",
  "jobs.edition.otherRecord":
    "Cette édition appartient à un autre disque que celui qui a été demandé.",
  "jobs.edition.unknown": "MusicBrainz ne connaît pas cette sortie.",
  "jobs.edition.refused":
    "Cette édition ne peut pas être récupérée telle qu’elle est listée.",
  "jobs.edition.conflict":
    "Cette édition n’a pas pu être approuvée : la demande a changé entre-temps, ou une autre demande nomme déjà cette édition.",
  "jobs.edition.approve": "Approuver avec cette édition",
};
