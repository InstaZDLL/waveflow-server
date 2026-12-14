// What a member asks a library for (RFC-033): the section under a search,
// the request itself, and the page where each request is followed.
export const requests = {
  "requests.title": "My requests",
  "requests.detail":
    "The records you asked this server for, and what became of each.",
  "requests.section": "Not in your library?",
  "requests.sectionDetail":
    "Look a record up on MusicBrainz by its title, and by its artist to narrow the search, then ask the library for one it does not have.",
  "requests.look": "Look on MusicBrainz",
  "requests.recordTitle": "Title of the record",
  "requests.recordArtist": "Artist (optional)",
  "requests.setAside": {
    one: "{count} record looks like one the library already has and is not listed.",
    other:
      "{count} records look like ones the library already has and are not listed.",
  },
  "requests.showAll": "List them anyway",
  "requests.libraryUnread":
    "The library could not be asked what it already holds, so nothing is set aside. Look again to ask it.",
  "requests.looking": "Asking MusicBrainz…",
  "requests.lookFailed":
    "MusicBrainz cannot be asked right now. Try again in a moment.",
  "requests.nothingElse":
    "MusicBrainz lists nothing for this search that the library does not already have.",
  "requests.offline":
    "No worker is online right now: a request waits until one is.",
  "requests.ask": "Request",
  "requests.dialogTitle": "Ask for {title}",
  "requests.note": "A note for whoever decides",
  "requests.noteHint": "Optional. Which edition you would like, for instance.",
  "requests.send": "Send the request",
  "requests.mine": "See my requests",
  "requests.error.off": "This library no longer takes requests.",
  "requests.error.already": "You have already asked for this record.",
  "requests.error.limit":
    "You have as many requests under way in this library as one may. Wait for some to end, or withdraw one.",
  "requests.error.failed": "The request could not be sent.",
  "requests.error.unanswered":
    "The server did not answer in time, and the request may have been taken. Check your requests before sending it again.",
  "requests.state.pending": "Awaiting approval",
  "requests.state.queued": "Approved, waiting for a worker",
  "requests.state.claimed": "Being fetched",
  "requests.state.delivering": "Being delivered",
  "requests.state.publishing": "Being added to the library",
  "requests.state.succeeded": "Added to the library",
  "requests.state.notFound": "Not found",
  "requests.state.failed": "Failed",
  "requests.state.refused": "Refused",
  "requests.state.cancelled": "Cancelled",
  "requests.state.expired": "Gave up",
  "requests.state.merged": "Joined another request",
  "requests.state.withdrawn": "Withdrawn",
  "requests.none": "You have not asked for anything yet.",
  "requests.search": "Search for a record",
  "requests.withdraw": "Withdraw",
  "requests.withdrawFailed": "The request could not be withdrawn.",
  "requests.inLibrary": "in {library}",
  "requests.yourNote": "Your note: {note}",
} as const;
