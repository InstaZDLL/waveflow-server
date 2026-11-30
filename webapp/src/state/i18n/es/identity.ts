// Links to the identity provider: Settings, the return page, the invitation
// and the administration panel (RFC-031 decision 5).
import type { TranslationValue } from "..";
import type { identity as en } from "../en/identity";

export const identity: Record<keyof typeof en, TranslationValue> = {
  "identity.title": "Proveedor de identidad",
  "identity.detail":
    "Inicia sesión en este servidor con tu cuenta de {provider}. El vínculo es con tu identidad allí, nunca con un nombre ni con una dirección de correo.",
  "identity.none":
    "Sin vincular. Si la vinculas, podrás iniciar sesión con {provider} además de con tu contraseña.",
  "identity.link": "Vincular con {provider}",
  "identity.linked": "Vinculada el {when}",
  "identity.lastSignIn": "último inicio de sesión por esta vía el {when}",
  "identity.unlink": "Desvincular",
  "identity.unlinkDetail":
    "Escribe tu contraseña para desvincular. Sin el vínculo, solo inicias sesión con tu contraseña.",
  "identity.unlinkAskAdmin":
    "El proveedor creó esta cuenta, así que no tiene contraseña con la que confirmar la desvinculación. Pide a un administrador que la desvincule.",
  "identity.password": "Tu contraseña",
  "identity.confirmUnlink": "Desvincular de {provider}",
  "identity.linkError":
    "No se pudo contactar con {provider}. Inténtalo más tarde.",
  "identity.linkElsewhere":
    "La vinculación con {provider} se hace desde la dirección del servidor, no dentro de Home Assistant.",
  "identity.unlinkError": "No se pudo quitar el vínculo. Inténtalo de nuevo.",
  "identity.signInAgain":
    "Vuelve a iniciar sesión primero: hace falta una sesión que abriste tú, no una que autorizó un token.",
  "identity.alreadyLinked": "Esta cuenta ya está vinculada.",
  "identity.wrongPassword":
    "Esa no es la contraseña de esta cuenta. Una cuenta creada por el proveedor no tiene ninguna hasta que un administrador le asigna una.",
  "identity.linking": "Vinculando tu cuenta…",
  "identity.linkConflict":
    "Esta identidad ya está vinculada a una cuenta de este servidor, o tu cuenta ya tiene un vínculo.",
  "identity.backToSettings": "Volver a Ajustes",
  "identity.invitationOpening": "Abriendo la invitación…",
  "identity.invitationLeft":
    "De vuelta de la página del proveedor. Para abrir de nuevo la invitación, vuelve a abrir su dirección.",
  "identity.invitationInvalid":
    "Esta invitación ya no abre nada: se usó, la sustituyó otra más reciente o caducó. Pide una nueva al administrador.",
  "identity.adminTitle": "Proveedor de identidad",
  "identity.adminLinked": "Vinculada como {subject}",
  "identity.adminNone": "Sin vincular",
  "identity.subject": "Sujeto (sub)",
  "identity.subjectHint":
    "El sub que este servidor recibe para esa persona, que no siempre es el identificador que muestran las páginas del proveedor. Si dudas, envía una invitación.",
  "identity.linkSubject": "Vincular",
  "identity.invite": "Invitación para vincular",
  "identity.inviteOnce":
    "Envía esta dirección a la persona titular de la cuenta. Se muestra una sola vez, vincula una sola identidad y caduca el {when}:",
  "identity.adminUnlink": "Desvincular",
  "identity.adminUnlinkConfirm": "Desvincular a {username}",
  "identity.adminUnlinkWarning":
    "Desvinculada, esta cuenta inicia sesión solo con su contraseña.",
  "identity.createdByProvider":
    "El proveedor creó esta cuenta: puede que nadie conozca su contraseña y, desvinculada, quizá no tenga forma de entrar. Envíale después una invitación o asígnale antes una contraseña.",
  "identity.roleManaged":
    "Su rol sigue el grupo de administración del proveedor.",
  "identity.conflict":
    "Esa identidad ya pertenece a otra cuenta, o esta cuenta ya está vinculada.",
  "identity.invalidSubject":
    "Un sujeto tiene de 1 a 255 caracteres, sin saltos de línea.",
  "identity.adminError": "No se pudo completar. Inténtalo de nuevo.",
};
