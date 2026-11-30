// Links to the identity provider: Settings, the return page, the invitation
// and the administration panel (RFC-031 decision 5).
import type { TranslationValue } from "..";
import type { identity as en } from "../en/identity";

export const identity: Record<keyof typeof en, TranslationValue> = {
  "identity.title": "Provider di identità",
  "identity.detail":
    "Accedi a questo server con il tuo account {provider}. Il collegamento riguarda la tua identità lì, mai un nome o un indirizzo email.",
  "identity.none":
    "Non collegato. Una volta collegato, potrai accedere con {provider} oltre che con la tua password.",
  "identity.link": "Collega a {provider}",
  "identity.linked": "Collegato il {when}",
  "identity.lastSignIn": "ultimo accesso tramite esso il {when}",
  "identity.unlink": "Scollega",
  "identity.unlinkDetail":
    "Inserisci la tua password per scollegare. Senza il collegamento accedi solo con la password.",
  "identity.unlinkAskAdmin":
    "Il provider ha creato questo account, quindi non ha una password con cui confermare lo scollegamento. Chiedi a un amministratore di scollegarlo.",
  "identity.password": "La tua password",
  "identity.confirmUnlink": "Scollega da {provider}",
  "identity.linkError": "{provider} non è raggiungibile. Riprova più tardi.",
  "identity.linkElsewhere":
    "Il collegamento con {provider} si fa dall’indirizzo del server, non dentro Home Assistant.",
  "identity.unlinkError":
    "Non è stato possibile rimuovere il collegamento. Riprova.",
  "identity.signInAgain":
    "Accedi di nuovo prima: serve una sessione aperta da te, non una autorizzata da un token.",
  "identity.alreadyLinked": "Questo account è già collegato.",
  "identity.wrongPassword":
    "Non è la password di questo account. Un account creato dal provider non ne ha finché un amministratore non ne imposta una.",
  "identity.linking": "Collegamento del tuo account…",
  "identity.linkConflict":
    "Questa identità è già collegata a un account di questo server, oppure il tuo account ha già un collegamento.",
  "identity.backToSettings": "Torna alle impostazioni",
  "identity.invitationOpening": "Apertura dell’invito…",
  "identity.invitationLeft":
    "Di ritorno dalla pagina del provider. Per riaprire l’invito, apri di nuovo il suo indirizzo.",
  "identity.invitationInvalid":
    "Questo invito non apre più nulla: è stato usato, sostituito da uno più recente o è scaduto. Chiedine uno nuovo all’amministratore.",
  "identity.adminTitle": "Provider di identità",
  "identity.adminLinked": "Collegato come {subject}",
  "identity.adminNone": "Non collegato",
  "identity.subject": "Soggetto (sub)",
  "identity.subjectHint":
    "Il sub che questo server riceve per quella persona, che non è sempre l’identificativo mostrato dalle pagine del provider. Nel dubbio, invia un invito.",
  "identity.linkSubject": "Collega",
  "identity.invite": "Invito a collegare",
  "identity.inviteOnce":
    "Invia questo indirizzo al titolare dell’account. Viene mostrato una sola volta, collega una sola identità e scade il {when}:",
  "identity.adminUnlink": "Scollega",
  "identity.adminUnlinkConfirm": "Scollega {username}",
  "identity.adminUnlinkWarning":
    "Scollegato, questo account accede solo con la sua password.",
  "identity.createdByProvider":
    "Il provider ha creato questo account: forse nessuno ne conosce la password e, scollegato, potrebbe non avere più accesso. Inviagli poi un invito, oppure impostagli prima una password.",
  "identity.roleManaged":
    "Il suo ruolo segue il gruppo amministratori del provider.",
  "identity.conflict":
    "Quell’identità appartiene già a un altro account, oppure questo account è già collegato.",
  "identity.invalidSubject":
    "Un soggetto ha da 1 a 255 caratteri, senza a capo.",
  "identity.adminError": "Operazione non riuscita. Riprova.",
};
