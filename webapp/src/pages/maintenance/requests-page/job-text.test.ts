import { describe, expect, it } from "vitest";

import type { Job } from "../../../api";
import {
  blocked,
  jobGroup,
  jobSubject,
  mergedJobs,
  progressOf,
  stateTone,
  trackLength,
} from "./job-text";

function job(change: Partial<Job>): Job {
  return {
    id: "job",
    kind: "acquire.release",
    library_id: "lib",
    state: "pending",
    release_group_mbid: "group",
    release_mbid: null,
    payload: null,
    attempts: 0,
    worker: null,
    phase: null,
    progress_bytes: null,
    progress_total: null,
    error_code: null,
    error_detail: null,
    requests: [
      {
        id: "request",
        user_id: "user",
        username: "mina",
        release_mbid: null,
        title: "Asked Title",
        artist: "Asked Artist",
        note: "",
        created_at: 1,
        withdrawn_at: null,
      },
    ],
    withdrawn_requests: 0,
    created_at: 1,
    updated_at: 1,
    queued_at: null,
    decided_at: null,
    finished_at: null,
    merged_into: null,
    delivery: null,
    publication_blocked: null,
    publication_blocked_at: null,
    ...change,
  };
}

describe("where a job stands", () => {
  it("waits for a decision only while it is pending", () => {
    expect(jobGroup(job({ state: "pending" }))).toBe("decide");
    for (const state of ["queued", "claimed", "delivering", "publishing"]) {
      expect(jobGroup(job({ state }))).toBe("running");
    }
    expect(jobGroup(job({ state: "succeeded" }))).toBe("done");
  });

  it("files a state it does not know with the finished ones", () => {
    // A newer server's state offers no decision this client could send.
    expect(jobGroup(job({ state: "archived" }))).toBe("done");
    expect(stateTone(job({ state: "archived" }))).toBe("");
  });

  it("is blocked only as a publication that says why", () => {
    expect(
      blocked(job({ state: "publishing", publication_blocked: "disk_error" })),
    ).toBe(true);
    expect(blocked(job({ state: "publishing" }))).toBe(false);
    // A reason left on a job that has since ended decides nothing.
    expect(
      blocked(job({ state: "failed", publication_blocked: "disk_error" })),
    ).toBe(false);
    expect(
      stateTone(
        job({ state: "publishing", publication_blocked: "disk_error" }),
      ),
    ).toBe("health-broken");
    expect(stateTone(job({ state: "publishing" }))).toBe("health-healthy");
  });
});

describe("what a job is about", () => {
  it("is the frozen edition once there is one", () => {
    expect(
      jobSubject(
        job({
          payload: {
            release: {
              release_mbid: "rel",
              title: "Frozen Title",
              artist: "Frozen Artist",
              tracks: [],
            },
          },
        }),
      ),
    ).toEqual({ title: "Frozen Title", artist: "Frozen Artist" });
  });

  it("is what the first request said until then, and empty with none", () => {
    expect(jobSubject(job({}))).toEqual({
      title: "Asked Title",
      artist: "Asked Artist",
    });
    expect(jobSubject(job({ requests: [] }))).toEqual({
      title: "",
      artist: "",
    });
  });
});

describe("a transfer's progress", () => {
  it("needs a total, and never passes it", () => {
    expect(progressOf(job({ progress_bytes: 5, progress_total: 10 }))).toEqual({
      value: 5,
      max: 10,
    });
    expect(progressOf(job({ progress_bytes: 15, progress_total: 10 }))).toEqual(
      { value: 10, max: 10 },
    );
    expect(progressOf(job({ progress_bytes: 5 }))).toBeNull();
    expect(
      progressOf(job({ progress_bytes: 5, progress_total: 0 })),
    ).toBeNull();
    expect(
      progressOf(job({ progress_bytes: -1, progress_total: 10 })),
    ).toBeNull();
  });
});

describe("a track's length", () => {
  it("is minutes and two digits of seconds, or nothing", () => {
    expect(trackLength(200_000)).toBe("3:20");
    expect(trackLength(59_600)).toBe("1:00");
    expect(trackLength(5_000)).toBe("0:05");
    expect(trackLength(null)).toBe("");
  });
});

describe("several readings of one library's jobs", () => {
  it("list each job once, as its newest reading has it", () => {
    const stale = job({ id: "a", state: "pending", updated_at: 5 });
    const fresh = job({ id: "a", state: "queued", updated_at: 9 });
    const other = job({ id: "b", created_at: 7 });

    const listed = mergedJobs([stale, other], [fresh], [stale]);

    // The newest job first, and the job read three times only once.
    expect(listed.map((each) => each.id)).toEqual(["b", "a"]);
    expect(listed[1]?.state).toBe("queued");
  });

  it("keep a job only the reading of one state brought", () => {
    // Older than everything the first page of the whole list holds.
    const old = job({ id: "old", created_at: 0 });

    expect(mergedJobs([job({ id: "new", created_at: 9 })], [old])).toHaveLength(
      2,
    );
  });

  it("tell the later reading by who asked where the job's date says nothing", () => {
    // Who asked changes without the job's own date moving, and the two
    // answers can arrive in either order.
    const [asked] = job({}).requests;
    const one = job({});
    const joined = job({
      requests: [asked, { ...asked, id: "second", username: "noa" }],
    });
    const withdrawn = job({ requests: [asked], withdrawn_requests: 1 });

    for (const [earlier, latest] of [
      [one, joined],
      [joined, withdrawn],
      [one, withdrawn],
    ]) {
      expect(mergedJobs([earlier], [latest])).toEqual([latest]);
      expect(mergedJobs([latest], [earlier])).toEqual([latest]);
    }
    // A state that moved still tells more than a count.
    const decided = job({ state: "queued", updated_at: 2 });
    expect(mergedJobs([withdrawn], [decided], [joined])).toEqual([decided]);
  });
});
