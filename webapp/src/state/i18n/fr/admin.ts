// Administration, scans, maintenance and missing files.
import type { TranslationValue } from "..";
import type { admin as en } from "../en/admin";

export const admin: Record<keyof typeof en, TranslationValue> = {
  "admin.libraries": "Bibliothèques",
  "admin.libraryName": "Nom de la bibliothèque",
  "admin.libraryPath": "Chemin absolu du dossier sur le serveur",
  "admin.registering": "Ajout en cours…",
  "admin.register": "Ajouter et scanner",
  "admin.scan": "Scanner",
  "admin.accounts": "Comptes",
  "admin.webPassword": "Mot de passe web, 12 caractères minimum",
  "admin.creating": "Création…",
  "admin.oidcSubjectOptional": "Son identifiant chez {provider} (facultatif)",
  "admin.passwordsOff":
    "Les mots de passe sont désactivés : ce compte se connecte avec {provider}. Donnez son identifiant pour le lier maintenant, ou envoyez-lui une invitation une fois créé.",
  "admin.unlinkedBeforeSwitch":
    "Non liés à {provider} : {names}. Une fois les mots de passe désactivés, ces comptes ne pourront plus se connecter tant qu’ils ne sont pas liés.",
  "admin.unlinked":
    "Non liés à {provider}, donc sans moyen de se connecter : {names}. Envoyez une invitation à chacun.",
  "admin.methodsError":
    "Impossible de savoir si ce serveur accepte les mots de passe : aucun compte ne peut encore être créé.",
  "admin.methodsRetry": "Réessayer",
  "admin.create": "Créer le compte",
  "admin.enable": "Activer",
  "admin.disable": "Désactiver",
  "admin.currentAccount": "Vous ne pouvez pas désactiver votre compte actuel",
  "admin.libraryError": "Le dossier n’a pas pu être enregistré.",
  "admin.accountError": "Le compte n’a pas pu être créé.",
  "admin.statusError": "Le statut du compte n’a pas pu être modifié.",
  "admin.accountDelete": "Supprimer le compte",
  "admin.accountDeleteWarning":
    "Supprimer {username} efface le compte et tout ce qui lui appartient : listes de lecture, favoris, notes, historique, partages, appareils et jetons. Rien ne le restaure ; la désactivation, elle, garde tout.",
  "admin.accountDeleteConfirm": "Supprimer {username}",
  "admin.accountDeleteOwnsLibrary":
    "Ce compte possède une bibliothèque, qui partirait avec lui. Désactivez-le plutôt.",
  "admin.accountDeleteError": "Le compte n’a pas pu être supprimé.",
  "admin.scanError": "Le scan n’a pas pu démarrer.",
  "admin.scanQueued": "Scan {id} ajouté à la file.",
  "admin.initialScan": "Scan initial {id} ajouté à la file.",
  "admin.scanning": "Analyse en cours",
  "admin.nowPlaying": "Écoutes en cours",
  "admin.nobodyListening": "Personne n’écoute en ce moment.",
  "admin.transcoding": "Transcodage",
  "admin.transcodingOpen": "Disponible",
  "admin.transcodingFull": "Toutes les places prises",
  "admin.transcodingUnavailable": "Indisponible",
  "admin.transcodingOriginals":
    "Ce serveur ne peut pas transcoder. Chaque auditeur reçoit le fichier original, quel que soit le format que demande son client.",
  "admin.transcodingRefused":
    "Un nouveau transcodage est refusé jusqu’à ce qu’un transcodage en cours se termine. Les originaux, et ce que le cache de transcodage contient déjà, restent lisibles.",
  "admin.transcodingActive": "En cours",
  "admin.transcodingCount": "{active} sur {limit}",
  "admin.transcodingPerAccount": "Par compte",
  "admin.transcodingPerAccountLimit": {
    one: "{count} à la fois",
    other: "{count} à la fois",
  },
  "admin.transcodingFormats": "Formats de sortie",
  "admin.transcodingError": "L’état du transcodage n’a pas pu être lu.",
  "admin.tokens": "Jetons d’API de {username}",
  "admin.tokenName": "À quoi sert-il ?",
  "admin.tokenCreate": "Émettre",
  "admin.tokenOnce": "Copiez-le maintenant. Il n’est montré qu’une fois :",
  "admin.tokenError": "Le jeton n’a pas pu être émis.",
  "admin.tokenRevoke": "Révoquer",
  "admin.tokenUsed": "déjà utilisé",
  "admin.tokenUnused": "jamais utilisé",
  "admin.tokenNone": "Aucun jeton sur ce compte.",
  "admin.members": "Qui peut voir cette bibliothèque",
  "admin.memberRole": "Rôle",
  "admin.memberRemove": "Retirer",
  "admin.memberOwner": "propriétaire, et le reste",
  "admin.memberAdd": "Donner accès à",
  "admin.memberChoose": "Choisir un compte…",
  "admin.memberError": "Cette appartenance n’a pas pu être modifiée.",
  "admin.roleAdmin": "administrateur",
  "admin.roleUser": "utilisateur",
  "admin.roleOwner": "propriétaire",
  "admin.roleManager": "gestionnaire",
  "admin.roleListener": "auditeur",
  "admin.accountLibraries": {
    one: "{count} bibliothèque",
    other: "{count} bibliothèques",
  },
  "admin.manage": "Nom, dossier et suppression",
  "admin.rename": "Nom",
  "admin.path": "Dossier sur le serveur",
  "admin.followLinks":
    "Suivre les liens symboliques dont la cible reste dans la bibliothèque",
  "admin.watch":
    "Surveiller le dossier et analyser ce qui change (à couper pour un partage réseau modifié par d’autres machines)",
  "admin.acceptsUploads":
    "Accepter les envois : les propriétaires et gestionnaires peuvent y ajouter des fichiers. Le serveur les écrit dans ce dossier, qui doit donc être accessible en écriture (avec Docker, montez-le sans :ro)",
  "admin.fileFromDisk":
    "Classer après chaque scan : les pistes non classées vont dans des dossiers calqués sur le disque, et les fichiers reçus à côté de leur album. Une piste retirée de son dossier y est reclassée ; désactivez pour trier à la main. Les fichiers placés directement à la racine de la bibliothèque restent dans « À ranger »",
  "admin.save": "Enregistrer",
  "admin.saved": "Enregistré.",
  "admin.savedScan": "Enregistré. Scan {id} ajouté à la file.",
  "admin.saveError":
    "Ce changement n’a pas pu être enregistré. Le dossier doit exister sur le serveur et ne pas être un lien symbolique.",
  "admin.notWritable":
    "Le serveur ne peut pas écrire dans le dossier de cette bibliothèque : rien n’a été enregistré. Donnez au compte sous lequel tourne le serveur le droit d’écrire à la racine de la bibliothèque et dans son dossier .waveflow-managed s’il existe, et montez-la sans :ro dans un conteneur.",
  "admin.saveBusy":
    "La bibliothèque est en cours d’analyse, ou une autre bibliothèque utilise déjà ce dossier. Réessayez une fois l’analyse terminée.",
  "admin.delete": "Supprimer cette bibliothèque",
  "admin.deleteNote":
    "Retire la bibliothèque du catalogue pour tous ses membres : ses titres, albums et artistes, avec leurs entrées de playlist, favoris et écoutes. Aucun fichier n’est touché sur le disque. Tapez le nom de la bibliothèque pour confirmer.",
  "admin.deleteConfirm": "Le nom de la bibliothèque, pour confirmer",
  "admin.deleteButton": "Supprimer définitivement",
  "admin.deleted":
    "{name} a été supprimée : {tracks} titres ont quitté le catalogue.",
  "admin.deleteError": "La bibliothèque n’a pas pu être supprimée.",
  "scan.connecting": "En attente du premier relevé…",
  "scan.queued": "En attente",
  "scan.running": "Analyse en cours",
  "scan.completed": "Terminé",
  "scan.failed": "Échec",
  "scan.progress": "Progression de l’analyse",
  "scan.counted": "{processed} fichiers sur {total}",
  "scan.tally":
    "{added} ajoutés · {updated} mis à jour · {moved} déplacés · {skipped} inchangés · {errors} erreurs",
  "scan.lost":
    "Le flux de progression n’a pas pu s’ouvrir. L’analyse elle-même se poursuit.",
  "scan.leftOut": "{excluded} écartés · {links} liens non suivis",
  "manage.sections": "Sections de la gestion",
  "manage.overview": "Vue d’ensemble",
  "manage.librariesDetail":
    "Les dossiers que ce serveur lit, leurs scans, et qui peut voir chacun",
  "manage.accountsDetail": "Qui peut se connecter à ce serveur, et avec quoi",
  "manage.newAccount": "Nouveau compte",
  "manage.activityDetail":
    "Qui écoute en ce moment, et ce que le serveur transcode",
  "overview.detail":
    "Ce que cette bibliothèque attend de vous, et ce que fait le serveur",
  "overview.lastScan": "dernier scan le {when}",
  "overview.neverScanned": "jamais scannée",
  "overview.notCompared": "Non comparée à MusicBrainz",
  "maintenance.none":
    "Rien ici n’est à vous d’entretenir dans cette bibliothèque.",
  "missing.total": {
    one: "{count} fichier que les scans ne trouvent plus",
    other: "{count} fichiers que les scans ne trouvent plus",
  },
  "missing.nothing": "Chaque fichier est là où le catalogue l’attend.",
  "missing.notYours":
    "Seuls les propriétaires et gestionnaires de cette bibliothèque, et les administrateurs, voient ses fichiers manquants.",
  "missing.note":
    "Ces titres restent au catalogue, avec leurs favoris, entrées de playlist et écoutes, jusqu’à leur purge ; un fichier qui revient avant garde son titre. Une purge peut être annulée pendant un temps, puis le titre, et tout ce qui s’y rattache pour chaque membre, disparaît pour de bon.",
  "missing.since": "manquant depuis le {date}",
  "missing.cost":
    "{playlists} en playlist · {favorites} favoris · {plays} écoutes",
  "missing.select": "Sélectionner {title}",
  "missing.purgeSelected": "Purger la sélection ({count})",
  "missing.purgeAll": "Tout purger",
  "missing.confirm": "Confirmer : purger {count}",
  "missing.purged": {
    one: "{count} titre purgé.",
    other: "{count} titres purgés.",
  },
  "missing.scanning":
    "La bibliothèque est en cours d’analyse. Réessayez une fois l’analyse terminée.",
  "missing.failed": "La purge n’a pas abouti. Réessayez.",
  "missing.more": "Afficher plus",
  "missing.purgedUntil": {
    one: "{count} titre purgé. Il peut être restauré jusqu’au {date}.",
    other: "{count} titres purgés. Ils peuvent être restaurés jusqu’au {date}.",
  },
  "missing.purgedTitle": {
    one: "Purgés, encore restaurables ({count})",
    other: "Purgés, encore restaurables ({count})",
  },
  "missing.purgedNote":
    "Rien n’en est encore perdu. Restauré, un titre retourne aux fichiers manquants avec tout ce qui s’y rattachait ; un fichier qui revient restaure son titre de lui-même.",
  "missing.deletedAfter": "supprimé pour de bon après le {date}",
  "missing.restore": "Restaurer",
  "missing.restoreOne": "Restaurer {title}",
  "missing.restoreAll": "Tout restaurer",
  "missing.restored": {
    one: "{count} titre restauré.",
    other: "{count} titres restaurés.",
  },
  "missing.restoreFailed": "La restauration n’a pas abouti. Réessayez.",
  // The update check (RFC-028).
  "update.askTitle": "Vérifier les nouvelles versions ?",
  "update.askBody":
    "Une fois par jour, ce serveur peut demander à download.waveflow.app quelle est la dernière version, et prévenir les administrateurs quand il y en a une. La requête porte la version de ce serveur et rien d’autre à son sujet. Vous pourrez changer ce choix dans Gestion › Mises à jour.",
  "update.askYes": "Vérifier une fois par jour",
  "update.askNo": "Ne pas vérifier",
  "update.title": "WaveFlow Server {version} est disponible",
  "update.current": "Ce serveur tourne en {current}.",
  "update.howTo":
    "Avec Docker, récupérez la nouvelle image et recréez le conteneur. Avec une archive, téléchargez la nouvelle et remplacez le dossier, en gardant votre dossier de données.",
  "update.notes": "Notes de version et téléchargements",
  "update.later": "Plus tard",
  "update.dismiss": "Ne plus afficher cette version",
  "update.panel": "Mises à jour",
  "update.enabled":
    "Ce serveur vérifie les nouvelles versions sur download.waveflow.app une fois par jour.",
  "update.disabled": "Ce serveur ne vérifie pas les nouvelles versions.",
  "update.policyOn": "Activé par WAVEFLOW_UPDATE_CHECK=on.",
  "update.policyOff": "Désactivé par WAVEFLOW_UPDATE_CHECK=off.",
  "update.turnOn": "Vérifier une fois par jour",
  "update.turnOff": "Arrêter de vérifier",
  "update.lastChecked": "Dernière vérification : {when}.",
  "update.failed":
    "La dernière vérification n’a pas pu lire la liste des versions.",
  "update.upToDate": "{current} est la dernière version.",
  "update.available": "{version} est disponible.",
  "update.saveError": "Le réglage n’a pas pu être enregistré.",
  "update.never": "Pas encore vérifié.",
};
