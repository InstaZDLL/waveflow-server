// The player bar, now playing, radio and offline listening.
import type { TranslationValue } from "..";
import type { player as en } from "../en/player";

export const player: Record<keyof typeof en, TranslationValue> = {
  "player.error":
    "Die Wiedergabe konnte nicht starten. Prüf den Server und versuch es noch einmal.",
  "player.previous": "Vorheriger Titel",
  "player.play": "Abspielen",
  "player.pause": "Pause",
  "player.next": "Nächster Titel",
  "player.seek": "Spulen",
  "player.shuffle": "Zufallswiedergabe",
  "player.repeatOff": "Wiederholen: aus",
  "player.repeatAll": "Wiederholen: ganze Warteschlange",
  "player.repeatOne": "Wiederholen: dieser Titel",
  "player.volume": "Lautstärke",
  "player.mute": "Stummschalten",
  "player.unmute": "Ton an",
  "player.openAlbum": "Album öffnen",
  "player.live": "Live",
  "player.liveRadio": "Liveradio",
  "player.stopLive": "Sender stoppen",
  "player.liveError": "Dieser Sender konnte nicht abgespielt werden.",
  "player.closeAside": "Stoppen und schließen",
  "player.expand": "Höransicht öffnen",
  "player.collapse": "Höransicht schließen",
  "player.elsewhere": "Gehe zu",
  "player.fullPage": "Ganze Seite",
  "playing.idle": "Gerade läuft nichts.",
  "playing.empty":
    "Starte einen Titel, dann erscheint er hier – mit seinem Songtext.",
  "playing.viewLabel": "Ansicht für diesen Titel",
  "playing.viewDetail": "Details",
  "playing.viewLyrics": "Songtext",
  "playing.viewImmersive": "Vollbild",
  "playing.immersiveTitle": "Vollbildansicht",
  "playing.leaveImmersive": "Vollbildansicht verlassen",
  "playing.watchClip": "Musikvideo ansehen",
  "playing.backToTrack": "Zurück zum Titel",
  "playing.clipLabel": "Musikvideo",
  "playing.clipGone": "Dieses Musikvideo ist nicht mehr auf dem Server.",
  "playing.clipError": "Dieser Browser konnte das Musikvideo nicht abspielen.",
  "radio.detail": "Internetradiosender, in deinem Konto gespeichert",
  "radio.name": "Sendername",
  "radio.address": "Stream-Adresse",
  "radio.homepage": "Website des Senders (optional)",
  "radio.image": "Senderbild (optional)",
  "radio.imageHint":
    "Der Server lädt es beim Speichern einmal herunter und bewahrt es bei den Covern auf: Dein Browser kontaktiert den Host des Bildes nie.",
  "radio.imageMissing":
    "Das Bild konnte nicht abgerufen werden; speichere den Sender, um es erneut zu versuchen.",
  "radio.add": "Sender hinzufügen",
  "radio.save": "Sender speichern",
  "radio.edit": "Bearbeiten",
  "radio.replacing":
    "Beim Speichern werden alle Felder ersetzt, eine leere Website-Adresse löscht also die gespeicherte.",
  "radio.listen": "Anhören",
  "radio.stop": "Stoppen",
  "radio.visit": "Website des Senders",
  "radio.empty":
    "Noch keine Sender. Füge einen hinzu, um ihn hier zu speichern.",
  "radio.addressRefused":
    "Eine Adresse muss mit http:// oder https:// beginnen.",
  "radio.mixedContent":
    "Diese Seite wird über HTTPS ausgeliefert, daher lehnt dein Browser einen unverschlüsselten Stream ab.",
  "radio.full": "Die maximale Anzahl an Sendern für dieses Konto ist erreicht.",
  "radio.saveError": "Der Sender konnte nicht gespeichert werden.",
  "radio.deleteError": "Der Sender konnte nicht gelöscht werden.",
  "radio.playbackError":
    "Dieser Sender konnte nicht abgespielt werden. Die Verbindung zum Sender läuft direkt über deinen Browser, ohne den Server.",
  "radio.stations": "Sender",
  "radio.newTitle": "Sender hinzufügen",
  "radio.editTitle": "„{name}“ bearbeiten",
  "radio.listenTo": "{name} anhören",
  "radio.stopNamed": "{name} stoppen",
  "radio.actions": "Aktionen für {name}",
  "radio.confirmDelete":
    "Den Sender „{name}“ löschen? Seine Adresse und sein Bild werden entfernt.",
  "radio.directory.title": "Sender finden",
  "radio.directory.detail":
    "Aus dem Verzeichnis radio-browser.info, abgefragt von diesem Server statt von deinem Browser.",
  "radio.directory.search": "Sendername",
  "radio.directory.order": "Reihenfolge",
  "radio.directory.popular": "Meistgehört",
  "radio.directory.trending": "Im Trend",
  "radio.directory.genre": "Genre",
  "radio.directory.anyGenre": "Alle Genres",
  "radio.directory.country": "Land",
  "radio.directory.anyCountry": "Alle Länder",
  "radio.directory.find": "Suchen",
  "radio.directory.results": "Sender aus dem Verzeichnis",
  "radio.directory.loading": "Suche im Verzeichnis…",
  "radio.directory.none": "Kein Sender passt.",
  "radio.directory.unreached":
    "Das Verzeichnis hat nicht geantwortet. Versuche es gleich noch einmal.",
  "radio.directory.hls": "HLS-Stream: Dieser Browser kann ihn nicht abspielen.",
  "radio.directory.add": "Hinzufügen",
  "radio.directory.adding": "Wird hinzugefügt…",
  "radio.directory.kept": "In deinen Sendern",
  "radio.directory.addError": "Der Sender konnte nicht hinzugefügt werden.",
  "radio.directory.changed":
    "Dieser Sender hat sich im Verzeichnis geändert. Die Liste wurde aktualisiert.",
  "radio.directory.budgetSpent":
    "Sie haben das Verzeichnis in dieser Stunde oft durchsucht. Versuchen Sie es später erneut.",
  "radio.directory.more": "Mehr laden",
  "radio.directory.filtersUnreached":
    "Genres und Länder konnten nicht geladen werden.",
  "radio.directory.retry": "Erneut versuchen",
  "offline.kicker": "In diesem Browser",
  "offline.title": "Offline verfügbar",
  "offline.detail":
    "Diese Titel wurden in diesem Browser für das zuletzt angemeldete Konto gespeichert und laufen ohne Verbindung. Beim Abmelden werden sie aus diesem Browser gelöscht. Weitere Titel speicherst du über ihr Menü.",
  "offline.unsupported":
    "Dieser Browser kann keine Titel zum Offline-Hören speichern.",
  "offline.back": "Zurück zur Bibliothek",
  "offline.empty":
    "Noch nichts gespeichert. Im Menü eines Titels kannst du ihn speichern.",
  "offline.player": "Offline-Player",
  "offline.gone": "Diese Kopie ist nicht mehr in diesem Browser.",
  "offline.forget": "Offline-Kopie von {title} entfernen",
  "offline.forgetShort": "Entfernen",
  "offline.forgetDetail": "Gibt {size} frei",
};
