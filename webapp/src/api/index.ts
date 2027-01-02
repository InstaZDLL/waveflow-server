/**
 * The client over /api/v2, one file per resource.
 *
 * Import from here rather than from a file beside it: this is the surface the
 * rest of the app sees. `client.ts` holds the session and the transport every
 * other file sends through, and what it shares with them alone stays off this
 * list.
 */

export type { ApiToken, SubsonicCredential } from "./account";
export {
  createOwnApiToken,
  listOwnApiTokens,
  readOwnSubsonicCredential,
  revokeOwnApiToken,
  revokeOwnSubsonicCredential,
  rotateOwnSubsonicCredential,
  SUBSONIC_DISABLED,
} from "./account";
export { artworkUrl, cachedArtworkUrl } from "./artwork";
export type {
  AttentionCategory,
  AttentionCount,
  AttentionTrack,
  CreditCandidate,
  CreditDecision,
  CreditDecisionKind,
  CreditFragment,
  TrackCategory,
} from "./attention";
export {
  ATTENTION_TRACKS_PAGE,
  decideCredit,
  getAttentionSummary,
  listAttentionTracks,
  listCreditCandidates,
  listCreditDecisions,
  removeCreditDecision,
} from "./attention";
export { serverBase, serverUrl, underPrefix } from "./base";
export type { CanvasBlob } from "./canvas";
export { canvasUrl, placeCanvas, removeCanvas } from "./canvas";
export type {
  Album,
  AlbumDetail,
  AlbumSort,
  Artist,
  ArtistDetail,
  ArtistEnrichment,
  ArtistImageCandidate,
  ArtistImageKind,
  EnrichmentSource,
  Genre,
  SearchResult,
  Song,
  SongSort,
} from "./catalog";
export {
  artistTopSongs,
  formatDuration,
  getAlbum,
  getArtist,
  getArtistImageCandidates,
  getTrack,
  getTracks,
  listAlbums,
  listArtistAlbums,
  listArtistSongs,
  listArtists,
  listGenreSongs,
  listGenres,
  listNewestAlbums,
  listRandomSongs,
  listSongs,
  pickDeezerPortrait,
  removeArtistImage,
  SEARCH_MAX,
  SONG_PAGE,
  search,
  setArtistImage,
} from "./catalog";
export type {
  CatalogueEdition,
  CatalogueRelease,
  CatalogueReleaseGroup,
  CatalogueSearch,
} from "./catalog-search";
export {
  getCatalogueRelease,
  pastedRelease,
  searchCatalogueReleases,
} from "./catalog-search";
export type { SessionUser, WebSession } from "./client";
export {
  ApiError,
  completeOidcSignIn,
  currentUser,
  ensureSession,
  forgetOnSessionChange,
  hasSession,
  login,
  logout,
  ORIGIN_REJECTED,
  onSessionOwner,
  renewSession,
  SESSION_CHANGED,
  SETUP_TOKEN_REJECTED,
  sessionGeneration,
  setupRequired,
} from "./client";
export type { ClipSummary } from "./clip";
export { clipUrl } from "./clip";
export type {
  ListeningStats,
  Mix,
  MixKind,
  MixSummary,
  StatsBucket,
  StatsPeriod,
} from "./discovery";
export {
  getListeningStats,
  getMix,
  listMixes,
  listSimilarSongs,
  utcOffsetMinutes,
} from "./discovery";
export type {
  EnrichmentAct,
  EnrichmentAlbum,
  EnrichmentRelease,
  EnrichmentState,
  EnrichmentStatus,
} from "./enrichment";
export {
  acceptConfidentAlbums,
  decideEnrichmentAlbum,
  ENRICHMENT_PAGE,
  ENRICHMENT_STATES,
  getEnrichmentStatus,
  listEnrichmentAlbums,
  runEnrichment,
  setEnrichment,
} from "./enrichment";
export type {
  EnrichmentArtist,
  EnrichmentArtistCounts,
  EnrichmentArtistState,
  MusicBrainzArtist,
} from "./enrichment-artists";
export {
  acceptCreditedArtists,
  decideEnrichmentArtist,
  ENRICHMENT_ARTIST_STATES,
  listEnrichmentArtists,
} from "./enrichment-artists";
export type { EntityKind, Favorite, Rating } from "./favorites";
export {
  listFavorites,
  listRatings,
  setFavorite,
  setRating,
} from "./favorites";
export type { FiledFolder, FiledFromDisk, FiledTree } from "./folders";
export {
  createFolder,
  deleteFolder,
  FOLDER_TRACKS_PAGE,
  fileByDiskFolders,
  folderOutline,
  folderTrail,
  isWithin,
  listFolders,
  listFolderTracks,
  MAX_PLACEMENTS,
  placeTracks,
  UNFILED,
  updateFolder,
} from "./folders";
export type {
  Job,
  JobDelivery,
  JobPage,
  JobPolicy,
  JobPolicyValue,
  JobRequest,
  JobState,
  LibraryWorker,
  ReleaseEdition,
  ReleaseTrack,
} from "./jobs";
export {
  abandonJobPublication,
  approveLibraryJob,
  cancelLibraryJob,
  getJobPolicies,
  grantLibraryWorker,
  JOB_PAGE,
  listLibraryJobs,
  listLibraryWorkers,
  putJobPolicies,
  refuseLibraryJob,
  retryJobPublication,
} from "./jobs";
export type {
  Library,
  LibraryEvent,
  LibraryEventPage,
  LibraryMember,
  LibrarySettings,
  ScanJob,
  UnavailableTrack,
} from "./libraries";
export {
  addLibrary,
  deleteLibrary,
  drainEventStream,
  getLibrarySettings,
  getScan,
  LIBRARY_EVENT_PAGE,
  listLibraries,
  listLibraryEvents,
  listLibraryMembers,
  listPurgedTracks,
  listUnavailableTracks,
  purgeUnavailableTracks,
  removeLibraryMember,
  restorePurgedTracks,
  setLibraryMember,
  startScan,
  UNAVAILABLE_PAGE,
  updateLibrary,
  watchScan,
} from "./libraries";
export type { AuthorizeRequest } from "./oauth";
export {
  authorize,
  deniedRedirect,
  isAllowedRedirect,
  safeInternalPath,
} from "./oauth";
export type {
  KeptAttempt,
  OidcLink,
  OwnOidcLink,
  SignInMethods,
} from "./oidc";
export {
  issueOidcInvitation,
  linkOidcSubject,
  ownOidcLink,
  signInMethods,
  startOidcInvitation,
  startOidcLink,
  startOidcSetup,
  startOidcSignIn,
  takeOidcAttempt,
  unlinkOidc,
  unlinkOwnOidc,
} from "./oidc";
export type {
  Bookmark,
  NowPlaying,
  Play,
  Queue,
  TranscodeStatus,
} from "./playback";
export {
  deleteBookmark,
  getQueue,
  getTranscodeStatus,
  listBookmarks,
  listHistory,
  listNowPlaying,
  saveQueue,
  setBookmark,
} from "./playback";
export type {
  Playlist,
  PlaylistImport,
  PlaylistMembership,
  PlaylistSummary,
  UnresolvedEntry,
} from "./playlists";
export {
  addMissingToPlaylist,
  appendToPlaylist,
  createPlaylist,
  deletePlaylist,
  exportPlaylist,
  getPlaylist,
  importPlaylist,
  listPlaylistSummaries,
  listPlaylists,
  MAX_PLAYLIST_TRACKS,
  movePlaylistEntry,
  playlistCoverArtworkId,
  playlistMembership,
  removePlaylistEntry,
  removeTracksFromPlaylist,
  renamePlaylist,
  setPlaylistPublic,
} from "./playlists";
export type {
  PodcastDirectoryListing,
  PodcastDirectoryShow,
  PodcastDirectoryStatus,
} from "./podcast-directory";
export {
  channelWasRemoved,
  getPodcastDirectoryChart,
  getPodcastDirectoryStatus,
  noteChannelRemoved,
  podcastShowArtworkId,
  searchPodcastDirectory,
  subscribeDirectoryShow,
  withoutRemovedChannels,
} from "./podcast-directory";
export type {
  PodcastChannel,
  PodcastDownloads,
  PodcastEpisode,
  PodcastEpisodeStatus,
  PodcastOverview,
} from "./podcasts";
export {
  deletePodcastEpisode,
  downloadPodcastEpisode,
  getPodcastChannel,
  getPodcastOverview,
  refreshPodcasts,
  removePodcastDownload,
  subscribePodcast,
  unsubscribePodcast,
} from "./podcasts";
export type { PublicShare, PublicShareTrack } from "./public-share";
export { openPublicShare } from "./public-share";
export type {
  AnalysisState,
  QualityAnalysis,
  QualitySummary,
  QualityTrack,
  QualityVerdict,
  TrackQuality,
  TrackQualityDetail,
} from "./quality";
export {
  getQualitySummary,
  getTrackQuality,
  listQualityTracks,
  QUALITY_TRACKS_PAGE,
  QUALITY_VERDICTS,
  requestQualityAnalysis,
  spectrogramUrl,
} from "./quality";
export type {
  DirectoryCountry,
  DirectoryFilter,
  DirectoryStation,
  DirectoryStationPage,
  DirectoryTag,
  RadioDirectoryStatus,
  RadioStation,
  RadioStationDraft,
} from "./radio";
export {
  addDirectoryStation,
  createRadioStation,
  DIRECTORY_PAGE_SIZE,
  deleteRadioStation,
  getRadioDirectoryStatus,
  listDirectoryCountries,
  listDirectoryStations,
  listDirectoryTags,
  listRadioStations,
  replaceRadioStation,
} from "./radio";
export type {
  MemberRequest,
  MemberRequestPage,
  RecordRequest,
  RequestableKind,
  RequestCapabilities,
  RequestJob,
} from "./requests";
export {
  getRequestCapabilities,
  listMyRequests,
  RELEASE_KIND,
  REQUEST_NOTE_MAX,
  REQUEST_PAGE,
  requestRecord,
  withdrawRequest,
} from "./requests";
export type {
  KnownScrobbleUnavailable,
  ScrobbleDestination,
  ScrobbleLink,
  ScrobbleProvider,
  ScrobbleUnavailable,
  UncertainScrobble,
} from "./scrobbling";
export {
  authorizeLastFm,
  discardUncertainScrobble,
  linkScrobble,
  listScrobbleDestinations,
  listScrobbleLinks,
  listUncertainScrobbles,
  retryUncertainScrobble,
  scrobble,
  unlinkScrobble,
} from "./scrobbling";
export type { ServerIdentity } from "./server";
export { getServerIdentity } from "./server";
export type { UpdateManifest, UpdateStatus } from "./server-update";
export { getUpdateStatus, setUpdateCheck } from "./server-update";
export { bootstrapAdmin } from "./setup";
export type { Share } from "./shares";
export { createShare, deleteShare, listShares } from "./shares";
export type {
  SmartCondition,
  SmartConditionValue,
  SmartField,
  SmartOperator,
  SmartPlaylist,
  SmartPlaylistDraft,
  SmartPreview,
  SmartRules,
  SmartSort,
} from "./smart-playlists";
export {
  createSmartPlaylist,
  deleteSmartPlaylist,
  getSmartPlaylist,
  listSmartPlaylists,
  previewSmartPlaylist,
  updateSmartPlaylist,
} from "./smart-playlists";
export type { StreamUrl } from "./stream";
export { streamUrl } from "./stream";
export type {
  LyricsFormat,
  LyricsLine,
  LyricsList,
  LyricsSource,
  SongCredits,
  StructuredLyrics,
  TrackCorrectionPatch,
  TrackOverrides,
  TrackOverrideValues,
  TrackProperties,
  TrackSourceTags,
} from "./tracks";
export {
  correctTrack,
  deleteLyricsUpload,
  fetchLyricsFile,
  getLyrics,
  getTrackCredits,
  getTrackOverrides,
  getTrackProperties,
  uploadLyrics,
} from "./tracks";
export type {
  TranscodingProfile,
  TranscodingProfileDraft,
  TranscodingProfiles,
} from "./transcoding-profiles";
export {
  deleteTranscodingProfile,
  getTranscodingProfiles,
  saveTranscodingProfile,
} from "./transcoding-profiles";
export type {
  CommittedUpload,
  UploadDecision,
  UploadOffer,
  UploadSessionState,
  UploadVerdict,
} from "./uploads";
export {
  commitUpload,
  getUploadSession,
  negotiateUploads,
  putUploadChunk,
} from "./uploads";
export type { User } from "./users";
export {
  createApiToken,
  createUser,
  deleteUser,
  listApiTokens,
  listUsers,
  revokeApiToken,
  setSubsonicCredential,
  setUserDisabled,
} from "./users";
export type {
  DuplicateGroup,
  DuplicateGroups,
  ReceivedFileRemoval,
  ReceivedFileRemoved,
  TrackVersion,
} from "./versions";
export {
  DUPLICATES_PAGE,
  deleteReceivedFile,
  getReceivedFileRemoval,
  getTrackVersions,
  listDuplicates,
  pinTrackVersion,
  unpinTrackVersion,
} from "./versions";
export type {
  Worker,
  WorkerChange,
  WorkerRegistry,
  WorkerWithSecret,
} from "./workers";
export {
  deleteWorker,
  listWorkers,
  registerWorker,
  rotateWorkerToken,
  updateWorker,
} from "./workers";
