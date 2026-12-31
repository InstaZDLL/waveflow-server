// Administration, scans, maintenance and missing files.
import type { TranslationValue } from "..";
import type { admin as en } from "../en/admin";

export const admin: Record<keyof typeof en, TranslationValue> = {
  "admin.libraries": "Bibliotecas",
  "admin.libraryName": "Nombre de la biblioteca",
  "admin.libraryPath": "Ruta absoluta de la carpeta en el servidor",
  "admin.registering": "Registrando…",
  "admin.register": "Registrar y escanear",
  "admin.scan": "Escanear ahora",
  "admin.accounts": "Cuentas",
  "admin.webPassword": "Contraseña web, 12 caracteres como mínimo",
  "admin.creating": "Creando…",
  "admin.oidcSubjectOptional": "Su identificador en {provider} (opcional)",
  "admin.passwordsOff":
    "Las contraseñas están desactivadas: esta cuenta inicia sesión con {provider}. Indica su identificador para vincularla ahora, o envíale una invitación una vez creada.",
  "admin.unlinkedBeforeSwitch":
    "Sin vincular a {provider}: {names}. Cuando se desactiven las contraseñas, estas cuentas no podrán iniciar sesión hasta que se vinculen.",
  "admin.unlinked":
    "Sin vincular a {provider} y, por tanto, sin forma de iniciar sesión: {names}. Envía una invitación a cada una.",
  "admin.methodsError":
    "No se pudo saber si este servidor acepta contraseñas, así que aún no se puede crear ninguna cuenta.",
  "admin.methodsRetry": "Reintentar",
  "admin.create": "Crear cuenta",
  "admin.enable": "Activar",
  "admin.disable": "Desactivar",
  "admin.currentAccount": "No puedes desactivar tu cuenta actual",
  "admin.libraryError": "No se pudo registrar la ruta de la biblioteca.",
  "admin.accountError": "No se pudo crear la cuenta.",
  "admin.statusError": "No se pudo cambiar el estado de la cuenta.",
  "admin.accountDelete": "Eliminar la cuenta",
  "admin.accountDeleteWarning":
    "Eliminar {username} borra la cuenta y todo lo que le pertenece: listas, favoritos, valoraciones, historial, enlaces compartidos, dispositivos y tokens. Nada lo recupera; desactivarla lo conserva todo.",
  "admin.accountDeleteConfirm": "Eliminar {username}",
  "admin.accountDeleteOwnsLibrary":
    "Esta cuenta es propietaria de una biblioteca, que se iría con ella. Desactívala en su lugar.",
  "admin.accountDeleteError": "No se pudo eliminar la cuenta.",
  "admin.scanError": "No se pudo iniciar el escaneo.",
  "admin.scanQueued": "Escaneo {id} en cola.",
  "admin.initialScan": "Escaneo inicial {id} en cola.",
  "admin.scanning": "Escaneo en curso",
  "admin.nowPlaying": "Reproduciendo ahora",
  "admin.nobodyListening": "Nadie está escuchando en este momento.",
  "admin.transcoding": "Transcodificación",
  "admin.transcodingOpen": "Disponible",
  "admin.transcodingFull": "Todas las plazas ocupadas",
  "admin.transcodingUnavailable": "No disponible",
  "admin.transcodingOriginals":
    "Este servidor no puede transcodificar. Cada oyente recibe el archivo original, pida el formato que pida su cliente.",
  "admin.transcodingRefused":
    "Se rechaza una nueva transcodificación hasta que termine una en curso. Los originales, y lo que ya guarda la caché de transcodificación, se siguen reproduciendo.",
  "admin.transcodingActive": "En curso",
  "admin.transcodingCount": "{active} de {limit}",
  "admin.transcodingPerAccount": "Por cuenta",
  "admin.transcodingPerAccountLimit": {
    one: "{count} a la vez",
    other: "{count} a la vez",
  },
  "admin.transcodingFormats": "Formatos de salida",
  "admin.transcodingError":
    "No se pudo leer el estado de la transcodificación.",
  "admin.tokens": "Tokens de API de {username}",
  "admin.tokenName": "¿Para qué es?",
  "admin.tokenCreate": "Emitir",
  "admin.tokenOnce": "Cópialo ahora. Solo se muestra una vez y nunca más:",
  "admin.tokenError": "No se pudo emitir el token.",
  "admin.tokenRevoke": "Revocar",
  "admin.tokenUsed": "ya usado",
  "admin.tokenUnused": "nunca usado",
  "admin.tokenNone": "Esta cuenta no tiene ningún token.",
  "admin.members": "Quién puede ver esta biblioteca",
  "admin.memberRole": "Rol",
  "admin.memberRemove": "Quitar",
  "admin.memberOwner": "propietario, y lo seguirá siendo",
  "admin.memberAdd": "Dar acceso a",
  "admin.memberChoose": "Elige una cuenta…",
  "admin.memberError": "No se pudo cambiar ese acceso.",
  "admin.roleAdmin": "administrador",
  "admin.roleUser": "usuario",
  "admin.roleOwner": "propietario",
  "admin.roleManager": "gestor",
  "admin.roleListener": "oyente",
  "admin.accountLibraries": {
    one: "{count} biblioteca",
    other: "{count} bibliotecas",
  },
  "admin.manage": "Nombre, carpeta y eliminación",
  "admin.rename": "Nombre",
  "admin.path": "Carpeta en el servidor",
  "admin.followLinks":
    "Seguir los enlaces simbólicos cuyo destino quede dentro de la biblioteca",
  "admin.watch":
    "Vigilar la carpeta y escanear lo que cambie (desactívalo para una carpeta de red que modifican otros equipos)",
  "admin.acceptsUploads":
    "Aceptar subidas: propietarios y gestores pueden añadir archivos aquí. El servidor los escribe en esta carpeta, que debe admitir escritura (con Docker, móntala sin :ro)",
  "admin.fileFromDisk":
    "Clasificar tras cada escaneo: las pistas sin clasificar van a carpetas que reflejan el disco, y los archivos recibidos junto a su álbum. Una pista sacada de su carpeta vuelve a clasificarse; desactívalo para ordenar a mano. Los archivos situados directamente en la raíz de la biblioteca se quedan en «Por clasificar»",
  "admin.save": "Guardar",
  "admin.saved": "Guardado.",
  "admin.savedScan": "Guardado. Escaneo {id} en cola.",
  "admin.saveError":
    "No se pudo guardar el cambio. La carpeta debe existir en el servidor y no puede ser un enlace simbólico.",
  "admin.notWritable":
    "El servidor no puede escribir en la carpeta de esta biblioteca, así que no se ha guardado nada. Da a la cuenta con la que se ejecuta el servidor permiso de escritura en la raíz de la biblioteca y en su carpeta .waveflow-managed si existe, y móntala sin :ro en un contenedor.",
  "admin.saveBusy":
    "La biblioteca se está escaneando, u otra biblioteca ya usa esa carpeta. Vuelve a intentarlo cuando termine el escaneo.",
  "admin.delete": "Eliminar esta biblioteca",
  "admin.deleteNote":
    "Quita la biblioteca del catálogo para todos sus miembros: sus pistas, álbumes y artistas, junto con sus entradas en listas de reproducción, favoritos y reproducciones. No se toca ningún archivo del disco. Escribe el nombre de la biblioteca para confirmar.",
  "admin.deleteConfirm": "El nombre de la biblioteca, para confirmar",
  "admin.deleteButton": "Eliminar para siempre",
  "admin.deleted": "Se eliminó {name}: {tracks} pistas salieron del catálogo.",
  "admin.deleteError": "No se pudo eliminar la biblioteca.",
  "scan.connecting": "Esperando la primera lectura…",
  "scan.queued": "En cola",
  "scan.running": "Escaneando",
  "scan.completed": "Terminado",
  "scan.failed": "Falló",
  "scan.progress": "Progreso del escaneo",
  "scan.counted": "{processed} de {total} archivos",
  "scan.tally":
    "{added} añadidos · {updated} actualizados · {moved} movidos · {skipped} sin cambios · {errors} errores",
  "scan.lost":
    "No se pudo abrir el flujo de progreso. El escaneo en sí no se ve afectado.",
  "scan.leftOut": "{excluded} excluidos · {links} enlaces no seguidos",
  "manage.sections": "Secciones de gestión",
  "manage.overview": "Resumen",
  "manage.librariesDetail":
    "Las carpetas que lee este servidor, sus escaneos y quién puede ver cada una",
  "manage.accountsDetail":
    "Quién puede iniciar sesión en este servidor y con qué",
  "manage.newAccount": "Cuenta nueva",
  "manage.activityDetail":
    "Quién escucha ahora y cuánto transcodifica el servidor",
  "overview.detail":
    "Lo que esta biblioteca tiene pendiente y lo que hace el servidor",
  "overview.lastScan": "último escaneo: {when}",
  "overview.neverScanned": "nunca escaneada",
  "overview.notCompared": "No se compara con MusicBrainz",
  "maintenance.none": "En esta biblioteca no tienes nada que mantener.",
  "missing.total": {
    one: "{count} archivo que los escaneos ya no encuentran",
    other: "{count} archivos que los escaneos ya no encuentran",
  },
  "missing.nothing": "Todos los archivos están donde el catálogo los espera.",
  "missing.notYours":
    "Solo los propietarios y gestores de esta biblioteca, y los administradores, ven sus archivos ausentes.",
  "missing.note":
    "Estas pistas se quedan en el catálogo, con sus favoritos, entradas en listas de reproducción y reproducciones, hasta que se quiten del catálogo; si el archivo vuelve antes, conserva su pista. Quitarlas del catálogo puede deshacerse durante un tiempo; después, la pista y todo lo que depende de ella, para todos los miembros, desaparece para siempre.",
  "missing.since": "falta desde el {date}",
  "missing.cost":
    "{playlists} en listas · {favorites} favoritos · {plays} reproducciones",
  "missing.select": "Seleccionar {title}",
  "missing.purgeSelected": "Quitar la selección del catálogo ({count})",
  "missing.purgeAll": "Quitar todas del catálogo",
  "missing.confirm": "Confirmar: quitar {count} del catálogo",
  "missing.purged": {
    one: "{count} pista quitada del catálogo.",
    other: "{count} pistas quitadas del catálogo.",
  },
  "missing.scanning":
    "La biblioteca se está escaneando. Vuelve a intentarlo cuando termine el escaneo.",
  "missing.failed": "No se pudieron quitar del catálogo. Vuelve a intentarlo.",
  "missing.more": "Mostrar más",
  "missing.purgedUntil": {
    one: "{count} pista quitada del catálogo. Puede restaurarse hasta el {date}.",
    other:
      "{count} pistas quitadas del catálogo. Pueden restaurarse hasta el {date}.",
  },
  "missing.purgedTitle": {
    one: "Quitada del catálogo, aún restaurable ({count})",
    other: "Quitadas del catálogo, aún restaurables ({count})",
  },
  "missing.purgedNote":
    "Todavía no se ha perdido nada de esto. Al restaurarla, una pista vuelve a los archivos ausentes con todo lo que dependía de ella; si su archivo vuelve, la pista se restaura sola.",
  "missing.deletedAfter": "se borrará para siempre después del {date}",
  "missing.restore": "Restaurar",
  "missing.restoreOne": "Restaurar {title}",
  "missing.restoreAll": "Restaurar todas",
  "missing.restored": {
    one: "{count} pista restaurada.",
    other: "{count} pistas restauradas.",
  },
  "missing.restoreFailed": "No se pudo restaurar. Vuelve a intentarlo.",
  // The update check (RFC-028).
  "update.askTitle": "¿Buscar versiones nuevas?",
  "update.askBody":
    "Una vez al día, este servidor puede preguntar a download.waveflow.app cuál es la versión más reciente y avisar a los administradores cuando salga una. La petición lleva la versión de este servidor y nada más sobre él. Puedes cambiarlo luego en Gestión › Actualizaciones.",
  "update.askYes": "Comprobar una vez al día",
  "update.askNo": "No comprobar",
  "update.title": "WaveFlow Server {version} está disponible",
  "update.current": "Este servidor ejecuta {current}.",
  "update.howTo":
    "Con Docker, descarga la imagen nueva y vuelve a crear el contenedor. Con un archivo, descarga el nuevo y sustituye la carpeta, conservando tu carpeta de datos.",
  "update.notes": "Notas de la versión y descargas",
  "update.later": "Más tarde",
  "update.dismiss": "No volver a mostrar esta versión",
  "update.panel": "Actualizaciones",
  "update.enabled":
    "Este servidor busca versiones nuevas en download.waveflow.app una vez al día.",
  "update.disabled": "Este servidor no busca versiones nuevas.",
  "update.policyOn": "Activado por WAVEFLOW_UPDATE_CHECK=on.",
  "update.policyOff": "Desactivado por WAVEFLOW_UPDATE_CHECK=off.",
  "update.turnOn": "Comprobar una vez al día",
  "update.turnOff": "Dejar de comprobar",
  "update.lastChecked": "Última comprobación: {when}.",
  "update.failed": "La última comprobación no pudo leer la lista de versiones.",
  "update.upToDate": "{current} es la versión más reciente.",
  "update.available": "{version} está disponible.",
  "update.saveError": "No se pudo guardar el ajuste.",
  "update.never": "Aún no se ha comprobado.",
};
