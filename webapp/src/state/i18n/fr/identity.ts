// Links to the identity provider: Settings, the return page, the invitation
// and the administration panel (RFC-031 decision 5).
import type { TranslationValue } from "..";
import type { identity as en } from "../en/identity";

export const identity: Record<keyof typeof en, TranslationValue> = {
  "identity.title": "Fournisseur d’identité",
  "identity.detail":
    "Connectez-vous à ce serveur avec votre compte {provider}. Le lien porte sur votre identité là-bas, jamais sur un nom ni sur une adresse e-mail.",
  "identity.none":
    "Non lié. Une fois le lien fait, vous pourrez vous connecter avec {provider} comme avec votre mot de passe.",
  "identity.link": "Lier à {provider}",
  "identity.linked": "Lié le {when}",
  "identity.lastSignIn": "dernière connexion par ce biais le {when}",
  "identity.unlink": "Délier",
  "identity.unlinkDetail":
    "Saisissez votre mot de passe pour délier. Sans le lien, vous vous connectez avec votre mot de passe seulement.",
  "identity.unlinkAskAdmin":
    "Le fournisseur a créé ce compte : il n’a pas de mot de passe pour confirmer un retrait du lien. Demandez à un administrateur de le retirer.",
  "identity.password": "Votre mot de passe",
  "identity.confirmUnlink": "Délier de {provider}",
  "identity.linkError": "{provider} est injoignable. Réessayez plus tard.",
  "identity.linkElsewhere":
    "Le lien avec {provider} se fait depuis l’adresse du serveur, pas dans Home Assistant.",
  "identity.unlinkError": "Le lien n’a pas pu être retiré. Réessayez.",
  "identity.signInAgain":
    "Reconnectez-vous d’abord : il faut une session que vous avez ouverte vous-même, pas une session autorisée par un jeton.",
  "identity.alreadyLinked": "Ce compte est déjà lié.",
  "identity.wrongPassword":
    "Ce n’est pas le mot de passe de ce compte. Un compte créé par le fournisseur n’en a aucun tant qu’un administrateur ne lui en a pas donné un.",
  "identity.linking": "Liaison de votre compte…",
  "identity.linkConflict":
    "Cette identité est déjà liée à un compte de ce serveur, ou votre compte a déjà un lien.",
  "identity.backToSettings": "Retour aux réglages",
  "identity.invitationOpening": "Ouverture de l’invitation…",
  "identity.invitationLeft":
    "De retour de la page du fournisseur. Pour rouvrir l’invitation, ouvrez de nouveau son adresse.",
  "identity.invitationInvalid":
    "Cette invitation n’ouvre plus rien : elle a servi, une plus récente l’a remplacée, ou elle a expiré. Demandez-en une nouvelle à l’administrateur.",
  "identity.adminTitle": "Fournisseur d’identité",
  "identity.adminLinked": "Lié en tant que {subject}",
  "identity.adminNone": "Non lié",
  "identity.subject": "Sujet (sub)",
  "identity.subjectHint":
    "Le sub que ce serveur reçoit pour cette personne, qui n’est pas toujours l’identifiant affiché par les pages du fournisseur. En cas de doute, envoyez une invitation.",
  "identity.linkSubject": "Lier",
  "identity.invite": "Invitation à lier",
  "identity.inviteOnce":
    "Envoyez cette adresse au titulaire du compte. Elle n’est montrée qu’une fois, lie une seule identité et expire le {when} :",
  "identity.adminUnlink": "Délier",
  "identity.adminUnlinkConfirm": "Délier {username}",
  "identity.adminUnlinkWarning":
    "Délié, ce compte se connecte avec son mot de passe seulement.",
  "identity.createdByProvider":
    "Le fournisseur a créé ce compte : son mot de passe est peut-être inconnu de tous, et délié il risque de n’avoir plus aucun accès. Envoyez-lui ensuite une invitation, ou donnez-lui d’abord un mot de passe.",
  "identity.roleManaged":
    "Son rôle suit le groupe d’administration du fournisseur.",
  "identity.conflict":
    "Cette identité appartient déjà à un autre compte, ou ce compte est déjà lié.",
  "identity.invalidSubject":
    "Un sujet compte de 1 à 255 caractères, sans saut de ligne.",
  "identity.adminError": "L’opération n’a pas abouti. Réessayez.",
};
