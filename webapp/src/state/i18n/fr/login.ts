// Sign-in and first-run setup.
import type { TranslationValue } from "..";
import type { login as en } from "../en/login";

export const login: Record<keyof typeof en, TranslationValue> = {
  "login.heroEyebrow": "Votre musique, selon vos règles",
  "login.heroTitle": "La nuit tombe, la bibliothèque s’éveille.",
  "login.heroDetail": "Streaming privé, un catalogue, tous vos écrans.",
  "login.server": "Serveur WaveFlow",
  "login.createAdmin": "Créer le compte administrateur",
  "login.welcome": "Bon retour",
  "login.setupDetail":
    "Ce serveur est neuf. Choisissez son premier compte administrateur.",
  "login.setupToken": "Jeton d’installation",
  "login.setupTokenHint":
    "Le serveur l’a écrit dans le fichier setup-token de son répertoire de données, dont son journal donne le chemin. Si vous avez défini WAVEFLOW_SETUP_TOKEN, saisissez cette valeur.",
  "login.setupTokenError":
    "Ce jeton d’installation n’est pas le bon. Copiez-le de nouveau depuis le fichier setup-token.",
  "login.username": "Nom d’utilisateur",
  "login.password": "Mot de passe",
  "login.setupError":
    "Configuration impossible. Utilisez un nom valide et un mot de passe d’au moins 12 caractères.",
  "login.error": "Nom d’utilisateur ou mot de passe incorrect.",
  "login.originError":
    "Ce serveur n’accepte pas de connexion depuis {origin}. Ouvrez-le à l’adresse définie dans WAVEFLOW_PUBLIC_URL, ou corrigez ce réglage.",
  "login.wait": "Veuillez patienter…",
  "login.create": "Créer et se connecter",
  "login.signIn": "Se connecter",
  "login.offline": {
    one: "Écouter le {count} titre gardé dans ce navigateur",
    other: "Écouter les {count} titres gardés dans ce navigateur",
  },
  "login.setupTokenDocker":
    "Avec Docker Compose, cette commande affiche le jeton généré par le serveur ; une valeur définie dans WAVEFLOW_SETUP_TOKEN n’est pas dans ce fichier :",
  "login.oidcButton": "Se connecter avec {name}",
  "login.oidcOr": "ou avec un mot de passe",
  "login.oidcElsewhere":
    "La connexion avec {name} se fait depuis l’adresse du serveur, pas dans Home Assistant.",
  "login.oidcStartError":
    "{name} est injoignable. Réessayez, ou connectez-vous avec un mot de passe.",
  "oidc.working": "Connexion en cours…",
  "oidc.failed":
    "La connexion n’a pas abouti. Recommencez depuis la page de connexion.",
  "oidc.cancelled":
    "La connexion a été refusée chez le fournisseur d’identité.",
  "oidc.unavailable":
    "Le fournisseur d’identité est injoignable. Réessayez plus tard, ou connectez-vous avec un mot de passe.",
  "oidc.notAllowed":
    "Votre identité n’appartient à aucun groupe autorisé sur ce serveur. Demandez à son administrateur.",
  "oidc.accountUnavailable":
    "Aucun compte de ce serveur n’est lié à votre identité, et aucun n’a pu être créé. Demandez à son administrateur.",
  "login.oidcSetupButton": "Configurer avec {name}",
  "oidc.setupClosed":
    "Ce serveur a été configuré entre-temps, et rien n’a été créé. Connectez-vous plutôt.",
  "oidc.back": "Retour à la connexion",
};
