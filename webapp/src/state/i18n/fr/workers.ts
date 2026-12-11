// External workers (RFC-033).
import type { TranslationValue } from "..";
import type { workers as en } from "../en/workers";

export const workers: Record<keyof typeof en, TranslationValue> = {
  "workers.panel": "Workers",
  "workers.detail":
    "Des programmes que vous faites tourner à côté du serveur, chacun avec son propre jeton. En enregistrer un lui permet de se présenter, rien de plus : ce qu’il peut faire dans une bibliothèque, ce sont les propriétaires de celle-ci qui l’accordent.",
  "workers.off":
    "WAVEFLOW_WORKERS est désactivé : on peut enregistrer des workers, mais aucun ne peut se connecter tant que WAVEFLOW_WORKERS n’est pas activé.",
  "workers.name": "Nom du worker",
  "workers.description": "À quoi il sert (facultatif)",
  "workers.register": "Enregistrer",
  "workers.nameTaken": "Un autre worker porte déjà ce nom.",
  "workers.error": "Le worker n’a pas pu être enregistré.",
  "workers.tokenOnce":
    "Copiez maintenant le jeton de {name}. Il n’est affiché qu’une fois :",
  "workers.none": "Aucun worker enregistré.",
  "workers.disabled": "désactivé",
  "workers.neverSeen": "Jamais connecté",
  "workers.lastSeen": "Dernière connexion {when}",
  "workers.noProtocol": "ne parle aucun protocole connu de ce serveur",
  "workers.notSinceToken": "pas reconnecté depuis son nouveau jeton",
  "workers.capabilities": "Reconnues : {list}",
  "workers.rotate": "Nouveau jeton",
  "workers.delete": "Supprimer",
  "workers.deleteConfirm": "Supprimer définitivement {name}",
};
