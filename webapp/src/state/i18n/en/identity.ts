// Links to the identity provider: Settings, the return page, the invitation
// and the administration panel (RFC-031 decision 5).
export const identity = {
  "identity.title": "Identity provider",
  "identity.detail":
    "Sign in to this server with your account at {provider}. The link is to your identity there, never to a name or an email address.",
  "identity.none":
    "Not linked. Link it, and you can sign in with {provider} as well as with your password.",
  "identity.link": "Link to {provider}",
  "identity.linked": "Linked {when}",
  "identity.lastSignIn": "last signed in through it {when}",
  "identity.unlink": "Unlink",
  "identity.unlinkDetail":
    "Type your password to unlink. Without the link, you sign in with your password only.",
  "identity.unlinkAskAdmin":
    "The provider created this account, so it has no password to confirm an unlink with. Ask an administrator to unlink it.",
  "identity.password": "Your password",
  "identity.confirmUnlink": "Unlink from {provider}",
  "identity.linkError": "{provider} could not be reached. Try again later.",
  "identity.linkElsewhere":
    "Linking to {provider} is done from the server’s own address, not inside Home Assistant.",
  "identity.unlinkError": "The link could not be removed. Try again.",
  "identity.signInAgain":
    "Sign in again first: this needs a session you opened yourself, not one a token authorized.",
  "identity.alreadyLinked": "This account is already linked.",
  "identity.wrongPassword":
    "That is not this account’s password. An account the provider created has none until an administrator sets one.",
  "identity.linking": "Linking your account…",
  "identity.linkConflict":
    "This identity is already linked to an account on this server, or your account already has a link.",
  "identity.backToSettings": "Back to Settings",
  "identity.invitationOpening": "Opening the invitation…",
  "identity.invitationLeft":
    "Back from the provider’s page. To open the invitation again, open its address once more.",
  "identity.invitationInvalid":
    "This invitation no longer opens anything: it was used, replaced by a newer one, or has expired. Ask the administrator for a new one.",
  "identity.adminTitle": "Identity provider",
  "identity.adminLinked": "Linked as {subject}",
  "identity.adminNone": "Not linked",
  "identity.subject": "Subject (sub)",
  "identity.subjectHint":
    "The sub this server receives for that person, which is not always the identifier the provider’s pages show. When unsure, send an invitation.",
  "identity.linkSubject": "Link",
  "identity.invite": "Invitation to link",
  "identity.inviteOnce":
    "Send this address to the account’s owner. It is shown once, links one identity, and expires {when}:",
  "identity.adminUnlink": "Unlink",
  "identity.adminUnlinkConfirm": "Unlink {username}",
  "identity.adminUnlinkWarning":
    "Unlinked, this account signs in with its password only.",
  "identity.createdByProvider":
    "The provider created this account: its password may be one nobody knows, and unlinked it may have no way in. Send it an invitation afterwards, or set it a password first.",
  "identity.roleManaged": "Its role follows the provider’s admin group.",
  "identity.conflict":
    "That identity is already another account’s, or this account is already linked.",
  "identity.invalidSubject":
    "A subject is 1 to 255 characters, with no line break.",
  "identity.adminError": "That did not go through. Try again.",
} as const;
