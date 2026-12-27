// The versions of a track, and a library's duplicates (RFC-036).
export const versions = {
  "versions.mark": { one: "{count} version", other: "{count} versions" },
  "versions.title": "Versions",
  "versions.note":
    "The same recording in several files. One of them stands for the track wherever it is listed; the others stay playable by their own links and in the playlists that hold them.",
  "versions.standing": "Shown",
  "versions.pinned": "Pinned",
  "versions.received": "Received",
  "versions.filed": "On disk",
  "versions.pin": "Show this one",
  "versions.unpin": "Unpin",
  "versions.pinOne": "Show the version at {path}",
  "versions.unpinOne": "Unpin the version at {path}",
  "versions.pinFailed": "The choice could not be saved.",
  "versions.loadError": "The versions could not be loaded.",
  "duplicates.total": {
    one: "{count} track with several versions",
    other: "{count} tracks with several versions",
  },
  "duplicates.nothing": "No track has several versions.",
  "duplicates.note":
    "Each group is one recording held in several files. Pinning a version makes it the one every listing shows. Only a file the server received can be deleted here, never one filed on disk, and never the last version of a track.",
  "duplicates.notYours":
    "Only the owners and managers of a library see its duplicates.",
  "duplicates.exact": "Same bytes",
  "duplicates.more": "Show more",
  "duplicates.delete": "Delete file",
  "duplicates.deleteOne": "Delete the file at {path}",
  "duplicates.confirmTitle": "Delete this file?",
  "duplicates.confirmBody":
    "The file and its track are deleted and are not restored. The same file sent again would be a new track.",
  "duplicates.cost":
    "Going with it, across every account: {favorites} favourites, {ratings} ratings, {playlists} playlist entries. They are not carried to the version that stays.",
  "duplicates.costNone":
    "Nothing is set on this version: no favourite, no rating, no playlist entry.",
  "duplicates.blocked.last":
    "This is the only version of its track. It is not deleted from here.",
  "duplicates.blocked.upload":
    "An upload of the same file is in progress. Try again once it is over.",
  "duplicates.blocked.expired":
    "An upload of the same file has expired. Deleting clears it first, and is refused if it cannot.",
  "duplicates.blocked.publishing":
    "A worker is publishing this file. Try again once it is over.",
  "duplicates.confirm": "Delete",
  "duplicates.deleted": "Deleted, with what was set on it.",
  "duplicates.deletedPending":
    "The track is deleted. The disk has not let go of the file yet; the server will try again on its own.",
  "duplicates.deletedLeft":
    "The track is deleted. The file is no longer one the server may remove, and stays on disk.",
  "duplicates.refused":
    "Not deleted: the library is being scanned, this is the last version, or the file is in use. Try again in a moment.",
  "duplicates.unavailable":
    "The disk did not answer. Nothing was deleted; try again.",
  "duplicates.failed": "The file could not be deleted.",
  "duplicates.previewFailed": "What the deletion would take could not be read.",
};
