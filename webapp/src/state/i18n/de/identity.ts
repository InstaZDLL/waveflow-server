// Links to the identity provider: Settings, the return page, the invitation
// and the administration panel (RFC-031 decision 5).
import type { TranslationValue } from "..";
import type { identity as en } from "../en/identity";

export const identity: Record<keyof typeof en, TranslationValue> = {
  "identity.title": "Identitätsanbieter",
  "identity.detail":
    "Melde dich mit deinem Konto bei {provider} an diesem Server an. Die Verknüpfung gilt deiner Identität dort, nie einem Namen oder einer E-Mail-Adresse.",
  "identity.none":
    "Nicht verknüpft. Mit der Verknüpfung kannst du dich mit {provider} ebenso anmelden wie mit deinem Passwort.",
  "identity.link": "Mit {provider} verknüpfen",
  "identity.linked": "Verknüpft am {when}",
  "identity.lastSignIn": "zuletzt darüber angemeldet am {when}",
  "identity.unlink": "Verknüpfung lösen",
  "identity.unlinkDetail":
    "Gib dein Passwort ein, um die Verknüpfung zu lösen. Ohne sie meldest du dich nur noch mit deinem Passwort an.",
  "identity.unlinkAskAdmin":
    "Der Anbieter hat dieses Konto angelegt, daher gibt es kein Passwort, um das Aufheben der Verknüpfung zu bestätigen. Bitte eine Administratorin oder einen Administrator, sie aufzuheben.",
  "identity.password": "Dein Passwort",
  "identity.confirmUnlink": "Von {provider} lösen",
  "identity.linkError":
    "{provider} ist nicht erreichbar. Versuche es später erneut.",
  "identity.linkElsewhere":
    "Die Verknüpfung mit {provider} erfolgt über die Adresse des Servers, nicht in Home Assistant.",
  "identity.unlinkError":
    "Die Verknüpfung konnte nicht gelöst werden. Versuche es erneut.",
  "identity.signInAgain":
    "Melde dich zuerst neu an: Dafür braucht es eine Sitzung, die du selbst geöffnet hast, keine, die ein Token autorisiert hat.",
  "identity.alreadyLinked": "Dieses Konto ist bereits verknüpft.",
  "identity.wrongPassword":
    "Das ist nicht das Passwort dieses Kontos. Ein vom Anbieter angelegtes Konto hat keines, bis ein Administrator eines setzt.",
  "identity.linking": "Dein Konto wird verknüpft …",
  "identity.linkConflict":
    "Diese Identität ist bereits mit einem Konto auf diesem Server verknüpft, oder dein Konto hat schon eine Verknüpfung.",
  "identity.backToSettings": "Zurück zu den Einstellungen",
  "identity.invitationOpening": "Einladung wird geöffnet …",
  "identity.invitationLeft":
    "Zurück von der Seite des Anbieters. Um die Einladung erneut zu öffnen, öffne ihre Adresse noch einmal.",
  "identity.invitationInvalid":
    "Diese Einladung öffnet nichts mehr: Sie wurde benutzt, durch eine neuere ersetzt oder ist abgelaufen. Bitte den Administrator um eine neue.",
  "identity.adminTitle": "Identitätsanbieter",
  "identity.adminLinked": "Verknüpft als {subject}",
  "identity.adminNone": "Nicht verknüpft",
  "identity.subject": "Subjekt (sub)",
  "identity.subjectHint":
    "Das sub, das dieser Server für diese Person erhält – nicht immer die Kennung, die die Seiten des Anbieters zeigen. Im Zweifel eine Einladung senden.",
  "identity.linkSubject": "Verknüpfen",
  "identity.invite": "Einladung zur Verknüpfung",
  "identity.inviteOnce":
    "Sende diese Adresse an die Person, der das Konto gehört. Sie wird nur einmal angezeigt, verknüpft eine einzige Identität und läuft am {when} ab:",
  "identity.adminUnlink": "Verknüpfung lösen",
  "identity.adminUnlinkConfirm": "Verknüpfung von {username} lösen",
  "identity.adminUnlinkWarning":
    "Ohne Verknüpfung meldet sich dieses Konto nur noch mit seinem Passwort an.",
  "identity.createdByProvider":
    "Der Anbieter hat dieses Konto angelegt: Sein Passwort kennt vielleicht niemand, und ohne Verknüpfung hat es womöglich keinen Zugang mehr. Sende danach eine Einladung oder setze zuerst ein Passwort.",
  "identity.roleManaged": "Seine Rolle folgt der Admin-Gruppe des Anbieters.",
  "identity.conflict":
    "Diese Identität gehört bereits einem anderen Konto, oder dieses Konto ist bereits verknüpft.",
  "identity.invalidSubject":
    "Ein Subjekt hat 1 bis 255 Zeichen, ohne Zeilenumbruch.",
  "identity.adminError": "Das hat nicht geklappt. Versuche es erneut.",
};
