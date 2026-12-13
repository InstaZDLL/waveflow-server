// A library's requests and the workers that fetch them (RFC-033).
export const jobs = {
  "jobs.detail":
    "What members ask this library for, and the workers that fetch it.",
  "jobs.notYours":
    "Only this library's owners and managers decide its requests.",
  "jobs.kind.release": "Albums and other releases",
  "jobs.policy.title": "Asking for records",
  "jobs.policy.detail":
    "Whether members of this library can ask for music it does not hold, and whether each request waits for you.",
  "jobs.policy.off": "Off: nobody can ask",
  "jobs.policy.manual": "Each request waits for an approval",
  "jobs.policy.auto": "Queued at once when the request names its edition",
  "jobs.policy.error": "The choice could not be saved.",
  "jobs.grants.title": "Workers in this library",
  "jobs.grants.detail":
    "A worker does here only what you grant it, among what it declared. Nothing is granted until you tick it.",
  "jobs.grants.error": "The grant could not be saved.",
  "jobs.grants.none":
    "No worker is registered on this server. An administrator registers them.",
  "jobs.grants.disabled": "turned off by an administrator",
  "jobs.grants.of": "What {name} may do in this library",
  "jobs.grants.notInForce": "not in force",
  "jobs.grants.declaresNothing": "It has declared nothing it could be granted.",
  "jobs.capability.acquireRelease": "Fetch albums and other releases",
  "jobs.capability.acquireRecording": "Fetch single recordings",
  "jobs.capability.acquireClip": "Fetch music videos",
  "jobs.capability.catalogRead": "Read this library's catalogue",
  "jobs.capability.audioRead": "Read this library's audio",
  "jobs.capability.deliver": "Deliver files to this library",
  "jobs.capability.requestCreate": "Propose requests of its own",
  "jobs.state.pending": "To decide",
  "jobs.state.queued": "Queued",
  "jobs.state.claimed": "Being fetched",
  "jobs.state.delivering": "Delivering",
  "jobs.state.publishing": "Publishing",
  "jobs.state.blocked": "Stopped",
  "jobs.state.succeeded": "Done",
  "jobs.state.notFound": "Not found",
  "jobs.state.failed": "Failed",
  "jobs.state.refused": "Refused",
  "jobs.state.cancelled": "Cancelled",
  "jobs.state.expired": "Gave up",
  "jobs.state.merged": "Merged",
  "jobs.phase.searching": "searching",
  "jobs.phase.downloading": "downloading",
  "jobs.phase.converting": "converting",
  "jobs.phase.delivering": "delivering",
  "jobs.blocked.finalPathTaken":
    "A different file already has the name one of its files would take.",
  "jobs.blocked.fileMissing": "One of its files is no longer there.",
  "jobs.blocked.unreadable": "One of its files cannot be read as music.",
  "jobs.blocked.fileChanged":
    "One of its files is no longer the one that was delivered.",
  "jobs.blocked.diskError": "The disk refused one of its files.",
  "jobs.blocked.serverError": "The server failed while writing its tracks.",
  "jobs.error.unavailable": "The worker could not find it.",
  "jobs.error.qualityUnavailable":
    "Not available in a quality the worker accepts.",
  "jobs.error.rejectedContent": "What the worker found was not this record.",
  "jobs.error.timedOut": "The worker ran out of time.",
  "jobs.error.internal": "The worker failed.",
  "jobs.error.publicationAbandoned": "Its publication was abandoned.",
  "jobs.error.editionUnknown":
    "MusicBrainz does not know the edition that was asked for.",
  "jobs.error.editionNotInGroup":
    "The edition that was asked for belongs to another record.",
  "jobs.someone": "a former member",
  "jobs.untitled": "Untitled request",
  "jobs.askedBy": "Asked by {names}",
  "jobs.nobodyLeft": "Nobody is asking for it any more",
  "jobs.editionNamed": "The request names its edition.",
  "jobs.heldBy": "with {name}",
  "jobs.attempt": "attempt {count}",
  "jobs.progress": "Progress of {title}",
  "jobs.delivered": {
    one: "{delivered} of {count} track delivered",
    other: "{delivered} of {count} tracks delivered",
  },
  "jobs.missing": {
    one: "{count} track missing",
    other: "{count} tracks missing",
  },
  "jobs.approve": "Approve",
  "jobs.refuse": "Refuse",
  "jobs.cancel": "Stop",
  "jobs.retry": "Try again",
  "jobs.abandon": "Abandon",
  "jobs.confirm": "Click again to confirm",
  "jobs.toDecide": "To decide",
  "jobs.running": "In progress",
  "jobs.done": "Finished",
  "jobs.none": "Nobody has asked this library for anything yet.",
  "jobs.incomplete":
    "Some requests could not be read. The lists below may be missing a request to decide or a publication that stopped.",
  "jobs.cut":
    "The lists below may be missing older requests. They are under “Older requests”, below the lists.",
  "jobs.older": "Older requests",
  "jobs.olderFailed": "Older requests could not be read.",
  "jobs.actionFailed": "That could not be done.",
  "jobs.catalogueDown":
    "MusicBrainz cannot be asked right now. Try again in a moment.",
  "jobs.changed": "This request had already moved on.",
  "jobs.abandonRunning":
    "Its files are still being taken back. The list will say when it is over.",
  "jobs.abandonAgain":
    "It could not be abandoned to the end this time. Abandon it again.",
  "jobs.namedEditionRefused":
    "The edition this request names cannot be fetched: MusicBrainz does not know it, or it belongs to another record. The request can only be refused.",
  "jobs.edition.title": "Edition of {title}",
  "jobs.edition.close": "Close",
  "jobs.edition.detail":
    "A record comes in several editions, each with its own tracks. The worker fetches the one you choose and no other.",
  "jobs.edition.none":
    "MusicBrainz lists no edition of this record under that title. Paste one below.",
  "jobs.edition.paste":
    "Not listed? Paste the address or identifier of a MusicBrainz release",
  "jobs.edition.pasteUnread": "That is not a MusicBrainz release.",
  "jobs.edition.otherRecord":
    "This edition belongs to another record than the one that was asked for.",
  "jobs.edition.unknown": "MusicBrainz knows no such release.",
  "jobs.edition.refused": "This edition cannot be fetched as it is listed.",
  "jobs.edition.conflict":
    "This edition could not be approved: the request changed meanwhile, or another request already names this edition.",
  "jobs.edition.approve": "Approve with this edition",
};
