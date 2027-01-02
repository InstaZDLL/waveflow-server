// Podcast subscriptions and episodes.
export const podcasts = {
  // Podcasts (RFC-025).
  "podcasts.detail": "Shows this server follows, for every account",
  "podcasts.off":
    "Podcasts are switched off on this server. What was kept before stays readable; nothing new is fetched.",
  "podcasts.url": "Feed address",
  "podcasts.shared":
    "Visible to every account: anyone on this server sees the show and can play the episodes it downloads. Only administrators see the feed address.",
  "podcasts.subscribe": "Subscribe",
  "podcasts.refresh": "Refresh every feed",
  "podcasts.refreshing": "The feeds are being fetched again.",
  "podcasts.reload": "Reload",
  "podcasts.empty": "No podcasts yet.",
  "podcasts.emptyDetail":
    "An administrator subscribes to a show’s feed here. The server downloads its episodes, and every account on this server can listen to them.",
  "podcasts.addFirst": "Add your first podcast",
  "podcasts.channels": "Shows",
  "podcasts.showing": "Showing the episodes of {title}.",
  "podcasts.noEpisodes": "This feed has no episodes.",
  "podcasts.episodes": {
    one: "{count} episode",
    other: "{count} episodes",
  },
  "podcasts.failed": "last fetch failed: {reason}",
  "podcasts.open": "Episodes",
  "podcasts.hide": "Hide",
  "podcasts.unsubscribe": "Unsubscribe",
  "podcasts.actions": "Actions for {name}",
  "podcasts.download": "Download",
  "podcasts.play": "Play {title}",
  "podcasts.pause": "Pause {title}",
  "podcasts.resumeAt": "resumes at {time}",
  "podcasts.left": "{time} left",
  "podcasts.finished": "Finished",
  "podcasts.status.new": "not downloaded",
  "podcasts.status.downloading": "downloading",
  "podcasts.status.waiting": "waiting to download",
  "podcasts.status.downloadingPart": "downloading · {progress}",
  "podcasts.status.completed": "ready",
  "podcasts.status.error": "download failed",
  "podcasts.status.deleted": "deleted",
  "podcasts.conflict": "This server already follows that feed.",
  "podcasts.refused":
    "The feed could not be fetched or read, or its address is not one this server may reach.",
  "podcasts.subscribeError": "The feed could not be added.",
  "podcasts.mutationError": "That did not work. Try again.",
  "podcasts.playbackError": "This episode could not be played.",
  // Downloads asked by any account (RFC-035).
  "podcasts.removeDownload": "Remove the download",
  "podcasts.download.share": "Your downloads use {used} of {limit}.",
  "podcasts.download.held": "Your downloads use {used}.",
  "podcasts.download.accountFull":
    "Your downloads take as much room as one account may. Remove one to make room.",
  "podcasts.download.listenersFull":
    "There is no room left for downloads on this server. It comes back when a download is removed.",
  "podcasts.download.busy":
    "Too many episodes are waiting to be downloaded. Try again in a moment.",
  "podcasts.download.hourSpent":
    "You have asked for as many downloads as one hour allows. Try again later.",
  "podcasts.download.gone": "This episode can no longer be downloaded.",
  "podcasts.download.notRemoved":
    "The download could not be removed just now. Try again.",
  "podcasts.download.noCopy":
    "There is no longer a download of this episode to remove.",
  "podcasts.error.shareExceeded":
    "it did not fit in the room left for downloads",
  // The directory (RFC-034).
  "podcasts.discover": "Discover",
  "podcasts.discover.browse": "Find a show in the directory",
  "podcasts.discover.chart": "Top shows in {country}",
  "podcasts.discover.resultsFor": "Shows found for “{term}”",
  "podcasts.discover.detail":
    "From the Apple Podcasts directory. This server asks it; your browser never does.",
  "podcasts.discover.search": "Search shows",
  "podcasts.discover.find": "Search",
  "podcasts.discover.genre": "Genre",
  "podcasts.discover.allGenres": "All genres",
  "podcasts.discover.backToChart": "Back to the top shows",
  "podcasts.discover.shared":
    "Subscribing adds the show for everybody on this server.",
  "podcasts.discover.listener":
    "Its episodes can be played once an administrator has downloaded them.",
  "podcasts.discover.added":
    "{title} is now followed by this server, for every account.",
  "podcasts.discover.loading": "Asking the directory…",
  "podcasts.discover.none": "No show found.",
  "podcasts.discover.results": "Shows in the directory",
  "podcasts.discover.explicit": "explicit",
  "podcasts.discover.open": "Open",
  "podcasts.discover.openNamed": "Open {title}",
  "podcasts.discover.subscribeTo": "Subscribe to {title}",
  "podcasts.discover.subscribing": "Subscribing…",
  "podcasts.discover.retry": "Try again",
  "podcasts.discover.busy":
    "The directory is being asked too often. Try again in a moment.",
  "podcasts.discover.hourSpent":
    "No more podcasts can be added this hour. Try again later.",
  "podcasts.discover.full":
    "The list of podcasts is full. An administrator has to remove one first.",
  "podcasts.discover.accountFull":
    "You have added as many podcasts as one account may.",
  "podcasts.discover.changed":
    "The show changed its feed while it was being added. Try again.",
  "podcasts.discover.gone": "The directory no longer lists this show.",
  "podcasts.discover.unreached": "The directory did not answer.",
  // Its genres, as the directory names them.
  "podcasts.genre.arts": "Arts",
  "podcasts.genre.comedy": "Comedy",
  "podcasts.genre.education": "Education",
  "podcasts.genre.kids": "Kids & Family",
  "podcasts.genre.tvFilm": "TV & Film",
  "podcasts.genre.music": "Music",
  "podcasts.genre.religion": "Religion & Spirituality",
  "podcasts.genre.technology": "Technology",
  "podcasts.genre.business": "Business",
  "podcasts.genre.society": "Society & Culture",
  "podcasts.genre.fiction": "Fiction",
  "podcasts.genre.history": "History",
  "podcasts.genre.trueCrime": "True Crime",
  "podcasts.genre.news": "News",
  "podcasts.genre.leisure": "Leisure",
  "podcasts.genre.government": "Government",
  "podcasts.genre.health": "Health & Fitness",
  "podcasts.genre.science": "Science",
  "podcasts.genre.sports": "Sports",
} as const;
