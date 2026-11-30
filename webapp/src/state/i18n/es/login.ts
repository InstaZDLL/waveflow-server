// Sign-in and first-run setup.
import type { TranslationValue } from "..";
import type { login as en } from "../en/login";

export const login: Record<keyof typeof en, TranslationValue> = {
  "login.heroEyebrow": "Tu música, a tu manera",
  "login.heroTitle": "Al caer la noche, la biblioteca cobra vida.",
  "login.heroDetail":
    "Streaming privado, un solo catálogo, en todas tus pantallas.",
  "login.server": "Servidor WaveFlow",
  "login.createAdmin": "Crear el administrador",
  "login.welcome": "Hola de nuevo",
  "login.setupDetail":
    "Este servidor es nuevo. Elige la primera cuenta de administrador.",
  "login.setupToken": "Token de configuración",
  "login.setupTokenHint":
    "El servidor lo escribió en el archivo setup-token de su directorio de datos, y su registro indica la ruta. Si definiste WAVEFLOW_SETUP_TOKEN, introduce ese valor.",
  "login.setupTokenError":
    "Este token de configuración no es el correcto. Vuelve a copiarlo del archivo setup-token.",
  "login.username": "Nombre de usuario",
  "login.password": "Contraseña",
  "login.setupError":
    "No se pudo completar la configuración. Usa un nombre de usuario válido y una contraseña de al menos 12 caracteres.",
  "login.error": "Nombre de usuario o contraseña incorrectos.",
  "login.originError":
    "Este servidor no acepta inicios de sesión desde {origin}. Ábrelo en la dirección definida en WAVEFLOW_PUBLIC_URL o corrige ese ajuste.",
  "login.wait": "Espera un momento…",
  "login.create": "Crear e iniciar sesión",
  "login.signIn": "Iniciar sesión",
  "login.offline": {
    one: "Escuchar la {count} pista guardada en este navegador",
    other: "Escuchar las {count} pistas guardadas en este navegador",
  },
  "login.setupTokenDocker":
    "Con Docker Compose, este comando muestra el token que generó el servidor; un valor definido en WAVEFLOW_SETUP_TOKEN no está en ese archivo:",
  "login.oidcButton": "Iniciar sesión con {name}",
  "login.oidcOr": "o con una contraseña",
  "login.oidcElsewhere":
    "El inicio de sesión con {name} se hace desde la dirección del servidor, no dentro de Home Assistant.",
  "login.oidcStartError":
    "No se pudo contactar con {name}. Inténtalo de nuevo o inicia sesión con una contraseña.",
  "oidc.working": "Iniciando sesión…",
  "oidc.failed":
    "El inicio de sesión no se completó. Vuelve a empezar desde la página de inicio de sesión.",
  "oidc.cancelled":
    "El inicio de sesión fue rechazado en el proveedor de identidad.",
  "oidc.unavailable":
    "No se pudo contactar con el proveedor de identidad. Inténtalo más tarde o inicia sesión con una contraseña.",
  "oidc.notAllowed":
    "Tu identidad no está en ningún grupo permitido en este servidor. Pregunta a su administrador.",
  "oidc.accountUnavailable":
    "Ninguna cuenta de este servidor está vinculada a tu identidad y no se pudo crear ninguna. Pregunta a su administrador.",
  "login.oidcSetupButton": "Configurar con {name}",
  "oidc.setupClosed":
    "Este servidor se configuró mientras tanto y no se creó nada. Inicia sesión en su lugar.",
  "oidc.back": "Volver al inicio de sesión",
};
