// Administration, scans, maintenance and missing files.
import type { TranslationValue } from "..";
import type { admin as en } from "../en/admin";

export const admin: Record<keyof typeof en, TranslationValue> = {
  "admin.libraries": "Bibliotheken",
  "admin.libraryName": "Name der Bibliothek",
  "admin.libraryPath": "Absoluter Ordnerpfad auf dem Server",
  "admin.registering": "Wird angelegt…",
  "admin.register": "Anlegen und scannen",
  "admin.scan": "Jetzt scannen",
  "admin.accounts": "Konten",
  "admin.webPassword": "Web-Passwort, mindestens 12 Zeichen",
  "admin.creating": "Wird erstellt…",
  "admin.oidcSubjectOptional": "Seine Kennung bei {provider} (optional)",
  "admin.passwordsOff":
    "Passwörter sind ausgeschaltet: Dieses Konto meldet sich über {provider} an. Gib seine Kennung an, um es jetzt zu verknüpfen, oder schicke ihm nach dem Anlegen eine Einladung.",
  "admin.unlinkedBeforeSwitch":
    "Nicht mit {provider} verknüpft: {names}. Sobald Passwörter ausgeschaltet sind, können sich diese Konten erst nach einer Verknüpfung anmelden.",
  "admin.unlinked":
    "Nicht mit {provider} verknüpft und daher ohne Anmeldung: {names}. Schicke jedem eine Einladung.",
  "admin.methodsError":
    "Ob dieser Server Passwörter annimmt, ließ sich nicht lesen, daher kann noch kein Konto angelegt werden.",
  "admin.methodsRetry": "Erneut versuchen",
  "admin.create": "Konto erstellen",
  "admin.enable": "Aktivieren",
  "admin.disable": "Deaktivieren",
  "admin.currentAccount": "Du kannst dein aktuelles Konto nicht deaktivieren",
  "admin.libraryError": "Der Bibliothekspfad konnte nicht angelegt werden.",
  "admin.accountError": "Das Konto konnte nicht erstellt werden.",
  "admin.statusError": "Der Kontostatus konnte nicht geändert werden.",
  "admin.accountDelete": "Konto löschen",
  "admin.accountDeleteWarning":
    "Das Löschen von {username} entfernt das Konto und alles, was ihm gehört: Playlists, Favoriten, Bewertungen, Verlauf, Freigaben, Geräte und Tokens. Nichts stellt es wieder her; Deaktivieren behält alles.",
  "admin.accountDeleteConfirm": "{username} löschen",
  "admin.accountDeleteOwnsLibrary":
    "Dieses Konto besitzt eine Bibliothek, die mit ihm verschwinden würde. Deaktiviere es stattdessen.",
  "admin.accountDeleteError": "Das Konto konnte nicht gelöscht werden.",
  "admin.scanError": "Der Scan konnte nicht gestartet werden.",
  "admin.scanQueued": "Scan {id} ist eingereiht.",
  "admin.initialScan": "Erster Scan {id} ist eingereiht.",
  "admin.scanning": "Scan läuft",
  "admin.nowPlaying": "Läuft gerade",
  "admin.nobodyListening": "Gerade hört niemand zu.",
  "admin.transcoding": "Transkodierung",
  "admin.transcodingOpen": "Verfügbar",
  "admin.transcodingFull": "Alle Plätze belegt",
  "admin.transcodingUnavailable": "Nicht verfügbar",
  "admin.transcodingOriginals":
    "Dieser Server kann nicht transkodieren. Alle Hörer erhalten die Originaldatei, egal welches Format ihr Client anfordert.",
  "admin.transcodingRefused":
    "Neue Transkodierungen werden abgelehnt, bis eine laufende abgeschlossen ist. Originale und bereits zwischengespeicherte Transkodierungen lassen sich weiterhin abspielen.",
  "admin.transcodingActive": "Laufend",
  "admin.transcodingCount": "{active} von {limit}",
  "admin.transcodingPerAccount": "Pro Konto",
  "admin.transcodingPerAccountLimit": {
    one: "{count} gleichzeitig",
    other: "{count} gleichzeitig",
  },
  "admin.transcodingFormats": "Ausgabeformate",
  "admin.transcodingError":
    "Der Status der Transkodierung konnte nicht gelesen werden.",
  "admin.tokens": "API-Token für {username}",
  "admin.tokenName": "Wofür ist es?",
  "admin.tokenCreate": "Ausstellen",
  "admin.tokenOnce": "Kopiere es jetzt. Es wird nur dieses eine Mal angezeigt:",
  "admin.tokenError": "Das Token konnte nicht ausgestellt werden.",
  "admin.tokenRevoke": "Widerrufen",
  "admin.tokenUsed": "bereits verwendet",
  "admin.tokenUnused": "nie verwendet",
  "admin.tokenNone": "Kein Token für dieses Konto.",
  "admin.members": "Wer diese Bibliothek sehen darf",
  "admin.memberRole": "Rolle",
  "admin.memberRemove": "Entfernen",
  "admin.memberOwner": "Eigentümer, und bleibt es",
  "admin.memberAdd": "Zugriff geben für",
  "admin.memberChoose": "Konto auswählen…",
  "admin.memberError": "Diese Mitgliedschaft konnte nicht geändert werden.",
  "admin.roleAdmin": "Administrator",
  "admin.roleUser": "Benutzer",
  "admin.roleOwner": "Eigentümer",
  "admin.roleManager": "Verwalter",
  "admin.roleListener": "Hörer",
  "admin.accountLibraries": {
    one: "{count} Bibliothek",
    other: "{count} Bibliotheken",
  },
  "admin.manage": "Name, Ordner und Löschen",
  "admin.rename": "Name",
  "admin.path": "Ordner auf dem Server",
  "admin.followLinks":
    "Symbolischen Links folgen, deren Ziel innerhalb der Bibliothek bleibt",
  "admin.watch":
    "Ordner überwachen und Änderungen scannen (aus bei einer Netzwerkfreigabe, die von anderen Rechnern geändert wird)",
  "admin.acceptsUploads":
    "Uploads annehmen: Eigentümer und Verwaltende können hier Dateien hinzufügen. Der Server schreibt sie in diesen Ordner, er muss also beschreibbar sein (mit Docker ohne :ro einbinden)",
  "admin.fileFromDisk":
    "Nach jedem Scan einordnen: Nicht eingeordnete Titel kommen in Ordner, die die Festplatte abbilden, und empfangene Dateien zu ihrem Album. Ein aus seinem Ordner genommener Titel wird wieder eingeordnet; zum Sortieren von Hand ausschalten. Dateien direkt im Stammordner der Bibliothek bleiben unter „Unsortiert“",
  "admin.save": "Speichern",
  "admin.saved": "Gespeichert.",
  "admin.savedScan": "Gespeichert. Scan {id} ist eingereiht.",
  "admin.saveError":
    "Die Änderung konnte nicht gespeichert werden. Der Ordner muss auf dem Server existieren und darf kein symbolischer Link sein.",
  "admin.notWritable":
    "Der Server kann nicht in den Ordner dieser Bibliothek schreiben, daher wurde nichts gespeichert. Geben Sie dem Konto, unter dem der Server läuft, Schreibrechte im Stammordner der Bibliothek und in deren Ordner .waveflow-managed, falls vorhanden, und binden Sie ihn in einem Container ohne :ro ein.",
  "admin.saveBusy":
    "Die Bibliothek wird gerade gescannt, oder eine andere Bibliothek nutzt diesen Ordner bereits. Versuch es nach dem Scan noch einmal.",
  "admin.delete": "Diese Bibliothek löschen",
  "admin.deleteNote":
    "Entfernt die Bibliothek für alle Mitglieder aus dem Katalog: ihre Titel, Alben und Künstler samt Playlist-Einträgen, Favoriten und Wiedergaben. Keine Datei auf der Festplatte wird angerührt. Gib zur Bestätigung den Namen der Bibliothek ein.",
  "admin.deleteConfirm": "Name der Bibliothek, zur Bestätigung",
  "admin.deleteButton": "Endgültig löschen",
  "admin.deleted":
    "{name} wurde gelöscht: {tracks} Titel sind aus dem Katalog verschwunden.",
  "admin.deleteError": "Die Bibliothek konnte nicht gelöscht werden.",
  "scan.connecting": "Warte auf die erste Statusmeldung…",
  "scan.queued": "Eingereiht",
  "scan.running": "Wird gescannt",
  "scan.completed": "Fertig",
  "scan.failed": "Fehlgeschlagen",
  "scan.progress": "Scan-Fortschritt",
  "scan.counted": "{processed} von {total} Dateien",
  "scan.tally":
    "{added} hinzugefügt · {updated} aktualisiert · {moved} verschoben · {skipped} unverändert · {errors} Fehler",
  "scan.lost":
    "Der Fortschritt konnte nicht abgerufen werden. Der Scan selbst läuft normal weiter.",
  "scan.leftOut": "{excluded} ausgelassen · {links} Links übersprungen",
  "manage.sections": "Bereiche der Verwaltung",
  "manage.overview": "Übersicht",
  "manage.librariesDetail":
    "Die Ordner, die dieser Server liest, ihre Scans und wer sie sehen darf",
  "manage.accountsDetail": "Wer sich an diesem Server anmelden kann und womit",
  "manage.newAccount": "Neues Konto",
  "manage.activityDetail":
    "Wer gerade hört und wie viel der Server transkodiert",
  "overview.detail":
    "Was in dieser Bibliothek ansteht und was der Server gerade tut",
  "overview.lastScan": "letzter Scan: {when}",
  "overview.neverScanned": "noch nie gescannt",
  "overview.notCompared": "Nicht mit MusicBrainz verglichen",
  "maintenance.none": "In dieser Bibliothek gibt es für dich nichts zu warten.",
  "missing.total": {
    one: "{count} Datei, die die Scans nicht mehr finden",
    other: "{count} Dateien, die die Scans nicht mehr finden",
  },
  "missing.nothing": "Jede Datei liegt dort, wo der Katalog sie erwartet.",
  "missing.notYours":
    "Nur Eigentümer und Verwalter dieser Bibliothek sowie Administratoren sehen ihre fehlenden Dateien.",
  "missing.note":
    "Diese Titel bleiben samt Favoriten, Playlist-Einträgen und Wiedergaben im Katalog, bis sie aus dem Katalog entfernt werden; taucht eine Datei vorher wieder auf, behält sie ihren Titel. Das Entfernen lässt sich eine Zeit lang rückgängig machen, danach verschwindet der Titel endgültig – mit allem, was für jedes Mitglied daran hängt.",
  "missing.since": "fehlt seit {date}",
  "missing.cost":
    "{playlists} in Playlists · {favorites} Favoriten · {plays} Wiedergaben",
  "missing.select": "{title} auswählen",
  "missing.purgeSelected": "Auswahl aus dem Katalog entfernen ({count})",
  "missing.purgeAll": "Alle aus dem Katalog entfernen",
  "missing.confirm": "Bestätigen: {count} aus dem Katalog entfernen",
  "missing.purged": {
    one: "{count} Titel aus dem Katalog entfernt.",
    other: "{count} Titel aus dem Katalog entfernt.",
  },
  "missing.scanning":
    "Die Bibliothek wird gerade gescannt. Versuch es nach dem Scan noch einmal.",
  "missing.failed": "Das Entfernen hat nicht geklappt. Versuch es noch einmal.",
  "missing.more": "Mehr anzeigen",
  "missing.purgedUntil": {
    one: "{count} Titel aus dem Katalog entfernt. Er kann bis {date} wiederhergestellt werden.",
    other:
      "{count} Titel aus dem Katalog entfernt. Sie können bis {date} wiederhergestellt werden.",
  },
  "missing.purgedTitle": {
    one: "Entfernt, noch wiederherstellbar ({count})",
    other: "Entfernt, noch wiederherstellbar ({count})",
  },
  "missing.purgedNote":
    "Davon ist noch nichts verloren. Ein wiederhergestellter Titel kehrt mit allem, was an ihm hing, zu den fehlenden Dateien zurück; taucht eine Datei wieder auf, stellt sie ihren Titel von selbst wieder her.",
  "missing.deletedAfter": "endgültig gelöscht nach {date}",
  "missing.restore": "Wiederherstellen",
  "missing.restoreOne": "{title} wiederherstellen",
  "missing.restoreAll": "Alle wiederherstellen",
  "missing.restored": {
    one: "{count} Titel wiederhergestellt.",
    other: "{count} Titel wiederhergestellt.",
  },
  "missing.restoreFailed":
    "Das Wiederherstellen hat nicht geklappt. Versuch es noch einmal.",
  // The update check (RFC-028).
  "update.askTitle": "Nach neuen Versionen suchen?",
  "update.askBody":
    "Einmal am Tag kann dieser Server bei download.waveflow.app nachfragen, welche Version die neueste ist, und Administratoren Bescheid geben, wenn eine erscheint. Die Anfrage enthält die Version dieses Servers und sonst nichts über ihn. Du kannst das später unter Verwaltung › Updates ändern.",
  "update.askYes": "Einmal am Tag prüfen",
  "update.askNo": "Nicht prüfen",
  "update.title": "WaveFlow Server {version} ist verfügbar",
  "update.current": "Dieser Server läuft mit {current}.",
  "update.howTo":
    "Mit Docker: das neue Image holen und den Container neu erstellen. Mit einem Archiv: das neue herunterladen und den Ordner ersetzen, deinen Datenordner aber behalten.",
  "update.notes": "Versionshinweise und Downloads",
  "update.later": "Später",
  "update.dismiss": "Diese Version nicht mehr anzeigen",
  "update.panel": "Updates",
  "update.enabled":
    "Dieser Server sucht einmal am Tag auf download.waveflow.app nach neuen Versionen.",
  "update.disabled": "Dieser Server sucht nicht nach neuen Versionen.",
  "update.policyOn": "Eingeschaltet durch WAVEFLOW_UPDATE_CHECK=on.",
  "update.policyOff": "Ausgeschaltet durch WAVEFLOW_UPDATE_CHECK=off.",
  "update.turnOn": "Einmal am Tag prüfen",
  "update.turnOff": "Nicht mehr prüfen",
  "update.lastChecked": "Zuletzt geprüft: {when}.",
  "update.failed": "Die letzte Prüfung konnte die Versionsliste nicht lesen.",
  "update.upToDate": "{current} ist die neueste Version.",
  "update.available": "{version} ist verfügbar.",
  "update.saveError": "Die Einstellung konnte nicht gespeichert werden.",
  "update.never": "Noch nicht geprüft.",
};
