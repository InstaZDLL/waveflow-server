import { describe, expect, it } from "vitest";

import { en } from "../state/i18n/en";
import {
  countryName,
  directoryRefusal,
  GENRE_NAMES,
} from "./podcast-directory";

describe("directoryRefusal", () => {
  it("tells a moment's wait from the hour's", () => {
    expect(directoryRefusal(429, "podcast_directory_busy")).toBe(
      "podcasts.discover.busy",
    );
    expect(directoryRefusal(429, "podcast_subscription_busy")).toBe(
      "podcasts.discover.busy",
    );
    expect(directoryRefusal(429, "podcast_subscriptions_spent")).toBe(
      "podcasts.discover.hourSpent",
    );
    expect(directoryRefusal(429, "podcast_subscriptions_hour_spent")).toBe(
      "podcasts.discover.hourSpent",
    );
  });

  it("says which list is full, and that a conflict is asked again", () => {
    expect(directoryRefusal(409, "podcast_account_full")).toBe(
      "podcasts.discover.accountFull",
    );
    expect(directoryRefusal(409, "podcast_list_full")).toBe(
      "podcasts.discover.full",
    );
    expect(directoryRefusal(409, "podcast_accounts_share_full")).toBe(
      "podcasts.discover.full",
    );
    expect(directoryRefusal(409, "conflict")).toBe("podcasts.discover.changed");
  });

  it("reads a feed that was refused, a show that is gone, and the rest", () => {
    expect(directoryRefusal(422, "feed_rejected")).toBe("podcasts.refused");
    expect(directoryRefusal(404, "not_found")).toBe("podcasts.discover.gone");
    expect(directoryRefusal(502, "podcast_directory_unreached")).toBe(
      "podcasts.discover.unreached",
    );
    expect(directoryRefusal(null, undefined)).toBe(
      "podcasts.discover.unreached",
    );
  });
});

describe("the directory's genres", () => {
  it("each have a name", () => {
    expect(Object.keys(GENRE_NAMES)).toHaveLength(19);
    for (const key of Object.values(GENRE_NAMES)) {
      expect(en[key]).toBeTruthy();
    }
  });
});

describe("countryName", () => {
  it("names a country in the reader's language, and keeps an unknown code", () => {
    expect(countryName("fr", "en")).toBe("France");
    expect(countryName("us", "fr")).toBe("États-Unis");
    expect(countryName("??", "en")).toBe("??");
  });
});
