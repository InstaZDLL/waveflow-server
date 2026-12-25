import { describe, expect, it } from "vitest";

import { en } from "../state/i18n/en";
import {
  awaitsDownload,
  downloadRefusal,
  downloadStanding,
  episodeErrorSentence,
  formatBytes,
  formatShare,
  removalRefusal,
} from "./podcast-downloads";

describe("downloadRefusal", () => {
  it("says whose share is full", () => {
    expect(downloadRefusal(409, "podcast_download_share_full")).toBe(
      "podcasts.download.accountFull",
    );
    expect(downloadRefusal(409, "podcast_downloads_share_full")).toBe(
      "podcasts.download.listenersFull",
    );
  });

  it("tells a moment's wait from the hour's", () => {
    expect(downloadRefusal(429, "podcast_downloads_busy")).toBe(
      "podcasts.download.busy",
    );
    expect(downloadRefusal(429, "podcast_downloads_hour_spent")).toBe(
      "podcasts.download.hourSpent",
    );
    // A limit it does not know is still a wait, and the short one.
    expect(downloadRefusal(429, undefined)).toBe("podcasts.download.busy");
  });

  it("reads an episode that may not be asked for, and the rest", () => {
    expect(downloadRefusal(404, "not_found")).toBe("podcasts.download.gone");
    expect(downloadRefusal(409, "conflict")).toBe("podcasts.mutationError");
    expect(downloadRefusal(500, undefined)).toBe("podcasts.mutationError");
    expect(downloadRefusal(null, undefined)).toBe("podcasts.mutationError");
  });

  it("names only sentences the catalogue holds", () => {
    const keys = [
      downloadRefusal(409, "podcast_download_share_full"),
      downloadRefusal(409, "podcast_downloads_share_full"),
      downloadRefusal(429, "podcast_downloads_busy"),
      downloadRefusal(429, "podcast_downloads_hour_spent"),
      downloadRefusal(404, undefined),
      removalRefusal(503),
      removalRefusal(404),
      episodeErrorSentence("share_exceeded"),
    ];
    for (const key of keys) {
      expect(key && en[key], String(key)).toBeTruthy();
    }
  });
});

describe("removalRefusal", () => {
  it("tells a file that would not go from a copy that is not there", () => {
    expect(removalRefusal(503)).toBe("podcasts.download.notRemoved");
    expect(removalRefusal(404)).toBe("podcasts.download.noCopy");
    expect(removalRefusal(500)).toBe("podcasts.mutationError");
    expect(removalRefusal(null)).toBe("podcasts.mutationError");
  });
});

describe("episodeErrorSentence", () => {
  it("has a sentence for a share, and leaves the other words as they are", () => {
    expect(episodeErrorSentence("share_exceeded")).toBe(
      "podcasts.error.shareExceeded",
    );
    expect(episodeErrorSentence("quota_exceeded")).toBeNull();
    expect(episodeErrorSentence("http_404")).toBeNull();
  });
});

describe("formatBytes", () => {
  it("counts in steps of 1,024, as the server's settings do", () => {
    expect(formatBytes(2 * 1024 ** 3, "en")).toBe("2 GB");
    expect(formatBytes(10 * 1024 ** 3, "en")).toBe("10 GB");
    expect(formatBytes(1536 * 1024 ** 2, "en")).toBe("1.5 GB");
    expect(formatBytes(350 * 1024 ** 2, "en")).toBe("350 MB");
    expect(formatBytes(0, "en")).toBe("0 kB");
  });

  it("never reads a negative size, and writes in the reader's language", () => {
    expect(formatBytes(-5, "en")).toBe("0 kB");
    expect(formatBytes(1536 * 1024 ** 2, "fr")).toMatch(/^1,5\s?Go$/);
  });
});

describe("awaitsDownload", () => {
  const at = (status: "new" | "downloading" | "completed" | "error") => [
    { id: "episode-1", status },
  ];

  it("reads again while an episode downloads, and not otherwise", () => {
    expect(awaitsDownload(at("downloading"), new Map(), 0)).toBe(true);
    expect(awaitsDownload(at("completed"), new Map(), 0)).toBe(false);
    expect(awaitsDownload(undefined, new Map(), 0)).toBe(false);
  });

  it("looks for a download that was accepted and has not been seen", () => {
    const asked = new Map([["episode-1", 1000]]);
    // The read after the request failed: the episode still reads as it was.
    expect(awaitsDownload(at("new"), asked, 10)).toBe(true);
    expect(awaitsDownload(at("error"), asked, 10)).toBe(true);
    expect(asked.has("episode-1")).toBe(true);
  });

  it("forgets what it asked for once it started, ended or waited too long", () => {
    const started = new Map([["episode-1", 1000]]);
    expect(awaitsDownload(at("downloading"), started, 10)).toBe(true);
    expect(started.size).toBe(0);

    const ended = new Map([["episode-1", 1000]]);
    expect(awaitsDownload(at("completed"), ended, 10)).toBe(false);
    expect(ended.size).toBe(0);

    const late = new Map([["episode-1", 1000]]);
    expect(awaitsDownload(at("new"), late, 1001)).toBe(false);
    expect(late.size).toBe(0);
  });
});

describe("downloadStanding", () => {
  it("is nothing for an episode that is not downloading", () => {
    expect(downloadStanding({ status: "new" })).toBeNull();
    expect(
      downloadStanding({ status: "completed", downloaded_bytes: 5 }),
    ).toBeNull();
  });

  it("tells one that waits from one that arrives", () => {
    expect(downloadStanding({ status: "downloading" })).toEqual({
      kind: "waiting",
    });
    expect(
      downloadStanding({ status: "downloading", downloaded_bytes: 0 }),
    ).toEqual({ kind: "arriving", received: 0 });
  });

  it("measures a download against what its host announced", () => {
    expect(
      downloadStanding({
        status: "downloading",
        downloaded_bytes: 250,
        download_total_bytes: 1000,
      }),
    ).toEqual({ kind: "measured", received: 250, share: 0.25 });
  });

  it("does not measure against a total that cannot be right", () => {
    expect(
      downloadStanding({
        status: "downloading",
        downloaded_bytes: 250,
        download_total_bytes: 0,
      }),
    ).toEqual({ kind: "arriving", received: 250 });
    expect(
      downloadStanding({
        status: "downloading",
        downloaded_bytes: 1200,
        download_total_bytes: 1000,
      }),
    ).toEqual({ kind: "arriving", received: 1200 });
  });
});

describe("formatShare", () => {
  it("rounds down, so that the end is said only at the end", () => {
    expect(formatShare(0.25, "en")).toBe("25%");
    expect(formatShare(0.999, "en")).toBe("99%");
    // Shares that are not whole in binary read as what they are.
    expect(formatShare(0.29, "en")).toBe("29%");
    expect(formatShare(0.57, "en")).toBe("57%");
    expect(formatShare(1, "en")).toBe("100%");
    expect(formatShare(0, "en")).toBe("0%");
  });

  it("stays between nothing and everything, in the reader's language", () => {
    expect(formatShare(-1, "en")).toBe("0%");
    expect(formatShare(7, "en")).toBe("100%");
    expect(formatShare(0.5, "fr")).toMatch(/^50\s?%$/);
  });
});
