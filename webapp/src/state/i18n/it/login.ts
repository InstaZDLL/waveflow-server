// Sign-in and first-run setup.
import type { TranslationValue } from "..";
import type { login as en } from "../en/login";

export const login: Record<keyof typeof en, TranslationValue> = {
  "login.heroEyebrow": "La tua musica, alle tue condizioni",
  "login.heroTitle": "Cala la notte, la libreria si risveglia.",
  "login.heroDetail": "Streaming privato, un solo catalogo, su ogni schermo.",
  "login.server": "Server WaveFlow",
  "login.createAdmin": "Crea l’amministratore",
  "login.welcome": "Ti diamo il bentornato",
  "login.setupDetail":
    "Questo è un nuovo server. Crea il primo account amministratore.",
  "login.setupToken": "Token di configurazione",
  "login.setupTokenHint":
    "Il server l’ha scritto nel file setup-token della sua cartella dati, e il suo log ne indica il percorso. Se hai impostato WAVEFLOW_SETUP_TOKEN, inserisci quel valore.",
  "login.setupTokenError":
    "Questo token di configurazione non è quello giusto. Copialo di nuovo dal file setup-token.",
  "login.username": "Nome utente",
  "login.password": "Password",
  "login.setupError":
    "Configurazione non riuscita. Usa un nome utente valido e una password di almeno 12 caratteri.",
  "login.error": "Nome utente o password errati.",
  "login.originError":
    "Questo server non accetta accessi da {origin}. Aprilo all’indirizzo impostato in WAVEFLOW_PUBLIC_URL, oppure correggi questa impostazione.",
  "login.wait": "Attendi…",
  "login.create": "Crea e accedi",
  "login.signIn": "Accedi",
  "login.offline": {
    one: "Ascolta {count} brano salvato in questo browser",
    other: "Ascolta i {count} brani salvati in questo browser",
  },
  "login.setupTokenDocker":
    "Con Docker Compose, questo comando mostra il token generato dal server; un valore impostato in WAVEFLOW_SETUP_TOKEN non è in quel file:",
  "login.oidcButton": "Accedi con {name}",
  "login.oidcOr": "oppure con una password",
  "login.oidcElsewhere":
    "L’accesso con {name} si fa dall’indirizzo del server, non dentro Home Assistant.",
  "login.oidcStartError":
    "{name} non è raggiungibile. Riprova, oppure accedi con una password.",
  "oidc.working": "Accesso in corso…",
  "oidc.failed":
    "L’accesso non è andato a buon fine. Ricomincia dalla pagina di accesso.",
  "oidc.cancelled": "L’accesso è stato rifiutato dal provider di identità.",
  "oidc.unavailable":
    "Il provider di identità non è raggiungibile. Riprova più tardi, oppure accedi con una password.",
  "oidc.notAllowed":
    "La tua identità non fa parte di un gruppo autorizzato su questo server. Chiedi al suo amministratore.",
  "oidc.accountUnavailable":
    "Nessun account di questo server è collegato alla tua identità e non è stato possibile crearne uno. Chiedi al suo amministratore.",
  "login.oidcSetupButton": "Configura con {name}",
  "oidc.setupClosed":
    "Questo server è stato configurato nel frattempo e non è stato creato nulla. Accedi invece.",
  "oidc.back": "Torna all’accesso",
};
