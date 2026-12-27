// The versions of a track, and a library's duplicates (RFC-036).
import type { TranslationValue } from "..";
import type { versions as en } from "../en/versions";

export const versions: Record<keyof typeof en, TranslationValue> = {
  "versions.mark": { one: "{count} version", other: "{count} versions" },
  "versions.title": "Versions",
  "versions.note":
    "Le même enregistrement dans plusieurs fichiers. L’un d’eux représente la piste partout où elle est listée ; les autres restent lisibles par leurs propres liens et dans les playlists qui les contiennent.",
  "versions.standing": "Affichée",
  "versions.pinned": "Épinglée",
  "versions.received": "Reçue",
  "versions.filed": "Sur le disque",
  "versions.pin": "Afficher celle-ci",
  "versions.unpin": "Désépingler",
  "versions.pinFailed": "Le choix n’a pas pu être enregistré.",
  "versions.loadError": "Les versions n’ont pas pu être chargées.",
  "duplicates.total": {
    one: "{count} piste avec plusieurs versions",
    other: "{count} pistes avec plusieurs versions",
  },
  "duplicates.nothing": "Aucune piste n’a plusieurs versions.",
  "duplicates.note":
    "Chaque groupe est un enregistrement présent dans plusieurs fichiers. Épingler une version en fait celle que toutes les listes affichent. Seul un fichier reçu par le serveur peut être supprimé ici, jamais un fichier rangé sur le disque, et jamais la dernière version d’une piste.",
  "duplicates.notYours":
    "Seuls les propriétaires et les gestionnaires d’une bibliothèque voient ses doublons.",
  "duplicates.exact": "Mêmes octets",
  "duplicates.more": "Afficher plus",
  "duplicates.delete": "Supprimer le fichier",
  "duplicates.confirmTitle": "Supprimer ce fichier ?",
  "duplicates.confirmBody":
    "Le fichier et sa piste sont supprimés et ne sont pas restaurés. Le même fichier envoyé de nouveau serait une nouvelle piste.",
  "duplicates.cost":
    "Partent avec lui, tous comptes confondus : {list}. Ils ne sont pas reportés sur la version qui reste.",
  "duplicates.cost.favorites": {
    one: "{count} favori",
    other: "{count} favoris",
  },
  "duplicates.cost.ratings": { one: "{count} note", other: "{count} notes" },
  "duplicates.cost.playlists": {
    one: "{count} entrée de playlist",
    other: "{count} entrées de playlist",
  },
  "duplicates.costNone":
    "Rien n’est posé sur cette version : ni favori, ni note, ni entrée de playlist.",
  "duplicates.blocked.last":
    "C’est la seule version de sa piste. Elle ne se supprime pas d’ici.",
  "duplicates.blocked.upload":
    "Un envoi du même fichier est en cours. Réessayez une fois qu’il est terminé.",
  "duplicates.blocked.expired":
    "Un envoi du même fichier a expiré. La suppression le nettoie d’abord, et est refusée si elle n’y parvient pas.",
  "duplicates.blocked.publishing":
    "Un worker publie ce fichier. Réessayez une fois qu’il a terminé.",
  "duplicates.confirm": "Supprimer",
  "duplicates.deleted": "Supprimé.",
  "duplicates.took": "Partis avec lui : {list}.",
  "duplicates.deletedPending":
    "La piste est supprimée. Le disque n’a pas encore lâché le fichier ; le serveur réessaiera de lui-même.",
  "duplicates.deletedLeft":
    "La piste est supprimée. Le fichier n’est plus de ceux que le serveur peut retirer, et reste sur le disque.",
  "duplicates.refused":
    "Non supprimé : la bibliothèque est en cours de scan, c’est la dernière version, ou le fichier est utilisé. Réessayez dans un instant.",
  "duplicates.unavailable":
    "Le disque n’a pas répondu. Rien n’a été supprimé ; réessayez.",
  "duplicates.gone":
    "Ce fichier ne peut plus être supprimé d’ici : il a disparu, ou ce n’est plus le fichier que le serveur a reçu.",
  "duplicates.failed": "Le fichier n’a pas pu être supprimé.",
  "duplicates.previewFailed":
    "Ce que la suppression emporterait n’a pas pu être lu.",
};
