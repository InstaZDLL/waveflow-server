// Completing a library's albums from MusicBrainz (RFC-032).
export const musicbrainz = {
  "mb.detail":
    "The genres and original dates your files leave out, from the release each album matches. Your files are never changed, and a tag always wins.",
  "mb.givesCredits":
    "The tracks a match pairs with the release are also given the credits MusicBrainz has for them, shown in their properties.",
  "mb.givesCovers":
    "An album with no cover is given the front cover of its release, or failing that of its release group, from the Cover Art Archive, when the archive has one. A cover found in your files always replaces it.",
  "mb.notYours":
    "Only an owner or a manager of this library decides what is completed.",
  "mb.enrol": "Compare this library with MusicBrainz",
  "mb.enrolDetail":
    "The title and artist of each album are sent to musicbrainz.org, one request a second. Nothing about you or what you listen to is.",
  "mb.unavailable":
    "Turned off on this server. An administrator allows it with WAVEFLOW_MUSICBRAINZ.",
  "mb.fillsNothing":
    "This server fills neither genres, dates, covers nor credits: accepting an album changes nothing for now.",
  "mb.autoApply": "This server applies the sure matches on its own.",
  "mb.filters": "Matches",
  "mb.state.confident": "Sure",
  "mb.state.pending": "To check",
  "mb.state.applied": "Applied",
  "mb.state.rejected": "Refused",
  "mb.state.no_match": "Nothing found",
  "mb.reason.noLongerConfident":
    "It changed, and no longer fits this release as surely.",
  "mb.reason.datedEarlier":
    "Your files date it from before this record came out: it may be another record of the same title.",
  "mb.status.accepting": {
    one: "{count} accepted album still to apply.",
    other: "{count} accepted albums still to apply.",
  },
  "mb.status.running": "Comparing now: {done} of {total} albums.",
  "mb.status.unreachable":
    "MusicBrainz did not answer. What is left will be asked about later.",
  "mb.status.asked": "Asked for. It starts once no scan is running.",
  "mb.status.left": {
    one: "{count} album not compared yet.",
    other: "{count} albums not compared yet.",
  },
  "mb.status.done": {
    one: "{count} album compared.",
    other: "{count} albums compared.",
  },
  "mb.run": "Compare now",
  "mb.acceptAll": "Accept all",
  "mb.confirmAcceptAll": {
    one: "Confirm: accept {count} album",
    other: "Confirm: accept {count} albums",
  },
  "mb.empty": "No album here.",
  "mb.more": "More albums",
  "mb.tracks": { one: "{count} track", other: "{count} tracks" },
  "mb.paired": {
    one: "{paired} of {count} track matched",
    other: "{paired} of {count} tracks matched",
  },
  "mb.openRelease": "See “{title}” on MusicBrainz",
  "mb.gave": "Fills what is missing with: {facts}",
  "mb.wouldGive": "Would give where it is missing: {facts}",
  "mb.credits": "track credits",
  "mb.givesNothing": "Nothing to complete from this release",
  "mb.score": "match {score}",
  "mb.namedByFiles": "named by your files",
  "mb.nothingFound": "Nothing found on MusicBrainz",
  "mb.outdated": "The album changed since it was compared.",
  "mb.accepting": "Accepted, waiting its turn",
  "mb.accept": "Accept",
  "mb.reject": "Refuse",
  "mb.undo": "Undo",
  "mb.retry": "Look again",
  "mb.failed": "That did not work. Try again.",
  "mb.off": "MusicBrainz is off for this server or this library.",
  "mb.unfit":
    "MusicBrainz no longer has this release, or none of its tracks is in this album. Look again to find another.",
  "mb.unreachable": "MusicBrainz did not answer. Try again in a moment.",
  "mb.moved": "This album had changed meanwhile. Here it is as it is now.",
  "mb.kinds": "What is compared",
  "mb.kind.albums": "Albums",
  "mb.kind.artists": "Artists",
  "mb.state.accepted": "Accepted",
  "mb.artists.detail":
    "An artist is never accepted on its own: two bands can share a name. Read what tells this one from its namesakes before you accept it.",
  "mb.artists.empty": "No artist here.",
  "mb.artists.more": "More artists",
  "mb.artists.evidence": {
    one: "{count} matched album credits this artist",
    other: "{count} matched albums credit this artist",
  },
  "mb.artists.byName": "found by name alone",
  "mb.artists.open": "See “{name}” on MusicBrainz",
  "mb.artists.acceptCredited": "Accept those your albums vouch for",
  "mb.artists.confirmAcceptCredited": {
    one: "Confirm: accept {count} artist",
    other: "Confirm: accept {count} artists",
  },
  "mb.artists.unfit":
    "MusicBrainz no longer has this artist. Look again to find another.",
  "mb.artists.moved":
    "This artist had changed meanwhile. Here it is as it is now. If its files have changed, look again.",
  "mb.artists.batchMoved":
    "The artists your albums vouch for have changed meanwhile. Check the number, then confirm again.",
} as const;
