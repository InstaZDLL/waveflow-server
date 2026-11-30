// Sign-in and first-run setup.
export const login = {
  "login.heroEyebrow": "Your music, on your terms",
  "login.heroTitle": "After dark, the library comes alive.",
  "login.heroDetail": "Private streaming, one catalogue, every screen.",
  "login.server": "WaveFlow server",
  "login.createAdmin": "Create the administrator",
  "login.welcome": "Welcome back",
  "login.setupDetail":
    "This is a new server. Choose the first administrator account.",
  "login.setupToken": "Setup token",
  "login.setupTokenHint":
    "The server wrote it to the file setup-token in its data directory, and its log names the path. If you set WAVEFLOW_SETUP_TOKEN, enter that value.",
  "login.setupTokenError":
    "This setup token is not the right one. Copy it again from the setup-token file.",
  "login.username": "Username",
  "login.password": "Password",
  "login.setupError":
    "Setup failed. Use a valid username and at least 12 password characters.",
  "login.error": "Wrong username or password.",
  "login.originError":
    "This server does not accept sign-in from {origin}. Open it at the address set in WAVEFLOW_PUBLIC_URL, or correct that setting.",
  "login.wait": "Please wait…",
  "login.create": "Create and sign in",
  "login.signIn": "Sign in",
  "login.offline": {
    one: "Listen to the {count} track kept in this browser",
    other: "Listen to the {count} tracks kept in this browser",
  },
  "login.setupTokenDocker":
    "With Docker Compose, this command prints the token the server generated; a value set in WAVEFLOW_SETUP_TOKEN is not in that file:",
  "login.oidcButton": "Sign in with {name}",
  "login.oidcOr": "or with a password",
  "login.oidcElsewhere":
    "Signing in with {name} is done from the server’s own address, not inside Home Assistant.",
  "login.oidcStartError":
    "{name} could not be reached. Try again, or sign in with a password.",
  "oidc.working": "Signing you in…",
  "oidc.failed":
    "The sign-in did not go through. Start again from the sign-in page.",
  "oidc.cancelled": "The sign-in was declined at the identity provider.",
  "oidc.unavailable":
    "The identity provider could not be reached. Try again later, or sign in with a password.",
  "oidc.notAllowed":
    "Your identity is not in a group allowed on this server. Ask its administrator.",
  "oidc.accountUnavailable":
    "No account on this server is linked to your identity, and none could be created. Ask its administrator.",
  "login.oidcSetupButton": "Set up with {name}",
  "oidc.setupClosed":
    "This server was set up meanwhile, and nothing was created. Sign in instead.",
  "oidc.back": "Back to sign-in",
} as const;
