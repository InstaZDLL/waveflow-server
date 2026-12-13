// Under a search, the records the library does not have (RFC-033): looked up
// on MusicBrainz when the member asks, drawn as the catalogue draws its own
// albums, each with one button to ask the library for it.

import {
  useInfiniteQuery,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useId, useMemo, useState } from "react";

import {
  ApiError,
  type CatalogueRelease,
  type RequestableKind,
} from "../../api";
import {
  catalogueRecordsQuery,
  myRequestsQuery,
  olderRequestsQuery,
  searchQuery,
} from "../../api/queries";
import {
  type CatalogueRecord,
  type LibraryFinds,
  mergedRequests,
  missingRecords,
  recordsOf,
  requestIsLive,
  requestsByRecord,
} from "../../lib/catalogue-records";
import { REQUEST_STATE_LABEL, requestTone } from "../../lib/job-labels";
import { useI18n } from "../../state/i18n";
import { Icon } from "../layout/icons";
import { RequestDialog, recordLine } from "./request-dialog";

/** The longest title or artist the server searches for. */
const SEARCH_TEXT_MAX = 200;

/** What was asked, and what MusicBrainz and the library each answered. */
type Answer = {
  title: string;
  artist: string;
  releases: CatalogueRelease[];
  /** The library's own answer for that title; nothing, when it gave none. */
  held: LibraryFinds;
};

/**
 * The section a search ends with where the library takes requests.
 *
 * MusicBrainz is asked on a click and not as the member types: every question
 * takes a turn of the one request a second the whole server is allowed,
 * approvals included, so it is spent when somebody wants it. The question is
 * fetched once and its answer kept here, where no screen observes the query:
 * a star given to a track below reads every observed question again, and
 * this one must not be among them.
 *
 * It is asked for a record by its title, and by its artist to narrow it: the
 * server's search knows those two fields and no free text, so the library's
 * own needle, which may be a track or an artist, is only where the title
 * starts. The library is asked the same title, so that what it holds is set
 * aside from what MusicBrainz lists for that question and not for the one
 * the page above was asked. The caller keys this component by its needle,
 * so another search starts it over.
 */
export function RecordRequests({
  query,
  libraryId,
  offer,
}: {
  /** The search as the library was asked it. */
  query: string;
  libraryId: string;
  /** What the library says of taking a record: whether a worker is online. */
  offer: RequestableKind;
}) {
  const { t } = useI18n();
  const client = useQueryClient();
  const titleId = useId();
  const artistId = useId();
  const [title, setTitle] = useState(query.slice(0, SEARCH_TEXT_MAX));
  const [artist, setArtist] = useState("");
  const [looking, setLooking] = useState(false);
  const [failure, setFailure] = useState<unknown>(null);
  const [answer, setAnswer] = useState<Answer | null>(null);
  // Records that look like the library's own are set aside by their names,
  // which can be wrong: the member may list them all the same.
  const [all, setAll] = useState(false);
  const [asking, setAsking] = useState<CatalogueRecord | null>(null);
  // The member's own requests, so a card says what became of one after the
  // page was left, and an approval shows without another search.
  const mine = useInfiniteQuery(myRequestsQuery());
  // That list holds its first pages. A request still waiting can be older
  // than a hundred that ended, and its record must not be offered as if
  // nobody had asked: the rest is read once there are cards to say it on.
  const after = mine.data?.pages.at(-1)?.next_cursor ?? null;
  const older = useQuery({
    ...olderRequestsQuery(after),
    enabled: answer !== null && after !== null,
  });
  // Whether every request has been read, or could not be: until then a
  // card offers nothing, and after a failure of either reading the server
  // is the one to say that a record is already asked for. What was read
  // under another cursor is shown meanwhile and proves nothing: a request
  // that just left the first page is in neither reading until the new one
  // arrives. A reading that has failed is tried again every minute, and is
  // counted as failed while it is: the buttons do not leave for each try.
  const requestsRead =
    (mine.data !== undefined || mine.isError) &&
    (after === null ||
      (older.data !== undefined && !older.isPlaceholderData) ||
      older.isError ||
      older.errorUpdateCount > 0);
  const standing = useMemo(
    () =>
      requestsByRecord(
        mergedRequests(
          older.data ?? [],
          mine.data?.pages.flatMap((page) => page.requests) ?? [],
        ),
        libraryId,
      ),
    [mine.data, older.data, libraryId],
  );
  const known = useMemo(() => recordsOf(answer?.releases ?? []), [answer]);
  const missing = useMemo(
    () => missingRecords(known, answer?.held ?? { albums: [], songs: [] }),
    [known, answer],
  );
  const records = all ? known : missing;
  const setAside = known.length - missing.length;

  async function look() {
    const next = { title: title.trim(), artist: artist.trim() };
    if (!next.title || looking) return;
    // The same question, already answered, stays as it is on screen: its
    // answer is the cache's for ten minutes whoever asks again.
    if (answer?.title === next.title && answer.artist === next.artist) return;
    setLooking(true);
    setFailure(null);
    setAnswer(null);
    setAll(false);
    try {
      const [releases, held] = await Promise.all([
        client.fetchQuery(catalogueRecordsQuery(next.title, next.artist)),
        // A library that does not answer sets nothing aside.
        client
          .fetchQuery(searchQuery(next.title, libraryId))
          .catch(() => ({ albums: [], songs: [] })),
      ]);
      setAnswer({ ...next, releases, held });
    } catch (cause) {
      setFailure(cause);
    } finally {
      setLooking(false);
    }
  }

  return (
    <section className="record-requests">
      <h3>{t("requests.section")}</h3>
      <p className="muted record-requests-detail">
        {t("requests.sectionDetail")}{" "}
        <Link to="/my-requests">{t("requests.mine")}</Link>
      </p>
      {offer.worker_online ? null : (
        <p className="muted">{t("requests.offline")}</p>
      )}
      <form
        className="record-search"
        onSubmit={(event) => {
          event.preventDefault();
          void look();
        }}
      >
        <div>
          <label htmlFor={titleId}>{t("requests.recordTitle")}</label>
          <input
            id={titleId}
            value={title}
            maxLength={SEARCH_TEXT_MAX}
            onChange={(event) => setTitle(event.target.value)}
          />
        </div>
        <div>
          <label htmlFor={artistId}>{t("requests.recordArtist")}</label>
          <input
            id={artistId}
            value={artist}
            maxLength={SEARCH_TEXT_MAX}
            onChange={(event) => setArtist(event.target.value)}
          />
        </div>
        <button type="submit" disabled={!title.trim() || looking}>
          {t("requests.look")}
        </button>
      </form>
      {looking ? (
        <p className="muted" role="status">
          {t("requests.looking")}
        </p>
      ) : null}
      {failure ? (
        <p className="error" role="alert">
          {t(
            failure instanceof ApiError &&
              failure.code === "musicbrainz_unavailable"
              ? "requests.lookFailed"
              : "common.loadError",
          )}
        </p>
      ) : null}
      {answer && setAside > 0 && !all ? (
        <p className="muted record-set-aside">
          {t("requests.setAside", { count: setAside })}{" "}
          <button type="button" onClick={() => setAll(true)}>
            {t("requests.showAll")}
          </button>
        </p>
      ) : null}
      {answer && records.length === 0 ? (
        <p className="muted">{t("requests.nothingElse")}</p>
      ) : null}
      {records.length > 0 ? (
        <ul className="grid record-grid">
          {records.map((record) => {
            const request = standing.get(record.releaseGroup);
            const state = request?.job.state;
            const label = state ? REQUEST_STATE_LABEL[state] : undefined;
            return (
              <li key={record.releaseGroup} className="record-item">
                <div className="cover cover-fallback" aria-hidden="true">
                  <span>{(record.title[0] ?? "?").toUpperCase()}</span>
                </div>
                <strong>{record.title}</strong>
                <span className="muted">{recordLine(record)}</span>
                {state ? (
                  <span className={`badge ${requestTone(state)}`}>
                    {label ? t(label) : state}
                  </span>
                ) : null}
                {/* Asked again once a request ended, never while one is
                    under way or the record came in. */}
                {!requestsRead ||
                (request &&
                  (requestIsLive(request) || state === "succeeded")) ? null : (
                  <button
                    type="button"
                    className="record-request"
                    aria-label={`${t("requests.ask")}: ${record.title} — ${record.artist}`}
                    onClick={() => setAsking(record)}
                  >
                    <Icon name="download" size={16} />
                    {t("requests.ask")}
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      ) : null}
      {asking ? (
        <RequestDialog
          libraryId={libraryId}
          record={asking}
          onAsked={() =>
            void client.invalidateQueries({
              queryKey: myRequestsQuery().queryKey,
            })
          }
          onClose={() => setAsking(null)}
        />
      ) : null}
    </section>
  );
}
