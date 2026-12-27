// The Traditional Chinese strings, assembled from the same domains as the English ones.
import type { TranslationKey, TranslationValue } from "..";
import { admin } from "./admin";
import { attention } from "./attention";
import { clients } from "./clients";
import { common } from "./common";
import { folders } from "./folders";
import { identity } from "./identity";
import { jobs } from "./jobs";
import { library } from "./library";
import { login } from "./login";
import { musicbrainz } from "./musicbrainz";
import { nav } from "./nav";
import { player } from "./player";
import { playlists } from "./playlists";
import { podcasts } from "./podcasts";
import { preferences } from "./preferences";
import { quality } from "./quality";
import { requests } from "./requests";
import { scrobbling } from "./scrobbling";
import { smart } from "./smart";
import { stats } from "./stats";
import { track } from "./track";
import { versions } from "./versions";
import { workers } from "./workers";

export const zhTW: Record<TranslationKey, TranslationValue> = {
  ...nav,
  ...preferences,
  ...common,
  ...library,
  ...clients,
  ...quality,
  ...track,
  ...login,
  ...playlists,
  ...player,
  ...admin,
  ...attention,
  ...folders,
  ...identity,
  ...scrobbling,
  ...stats,
  ...smart,
  ...podcasts,
  ...workers,
  ...jobs,
  ...requests,
  ...musicbrainz,
  ...versions,
};
