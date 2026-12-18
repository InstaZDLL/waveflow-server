import { describe, expect, it } from "vitest";

import { en } from "../state/i18n/en";
import {
  CREDIT_ROLES,
  fileCreditGroups,
  musicBrainzCreditGroups,
} from "./track-credits";

describe("a track's credits", () => {
  it("groups MusicBrainz's by role, in the order the roles first come", () => {
    expect(
      musicBrainzCreditGroups([
        { role: "composer", name: "Kurt Cobain", detail: null },
        { role: "producer", name: "Butch Vig", detail: null },
        { role: "instrument", name: "Dave Grohl", detail: "drums (drum set)" },
        { role: "composer", name: "Krist Novoselic", detail: null },
        { role: "instrument", name: "Krist Novoselic", detail: "bass guitar" },
      ]),
    ).toEqual([
      {
        role: "composer",
        people: [
          { name: "Kurt Cobain", detail: null },
          { name: "Krist Novoselic", detail: null },
        ],
      },
      { role: "producer", people: [{ name: "Butch Vig", detail: null }] },
      {
        role: "instrument",
        people: [
          { name: "Dave Grohl", detail: "drums (drum set)" },
          { name: "Krist Novoselic", detail: "bass guitar" },
        ],
      },
    ]);
  });

  it("reads the file's from the artist and the instrument", () => {
    expect(
      fileCreditGroups([
        { role: "performer", sub_role: "guitar", artist: { name: "Ann" } },
        { role: "performer", sub_role: null, artist: { name: "Bea" } },
        { role: "composer", sub_role: null, artist: { name: "Ann" } },
      ]),
    ).toEqual([
      {
        role: "performer",
        people: [
          { name: "Ann", detail: "guitar" },
          { name: "Bea", detail: null },
        ],
      },
      { role: "composer", people: [{ name: "Ann", detail: null }] },
    ]);
  });

  it("says once what is said twice, and keeps one name in two parts", () => {
    expect(
      musicBrainzCreditGroups([
        { role: "vocal", name: "Ann", detail: "lead vocals" },
        { role: "vocal", name: "Ann", detail: "lead vocals" },
        { role: "vocal", name: "Ann", detail: "background vocals" },
        // An empty detail is no detail.
        { role: "producer", name: "Ann", detail: "" },
        { role: "producer", name: "Ann", detail: null },
      ]),
    ).toEqual([
      {
        role: "vocal",
        people: [
          { name: "Ann", detail: "lead vocals" },
          { name: "Ann", detail: "background vocals" },
        ],
      },
      { role: "producer", people: [{ name: "Ann", detail: null }] },
    ]);
  });

  it("has nothing to list for a track nobody is credited on", () => {
    expect(fileCreditGroups(undefined)).toEqual([]);
    expect(fileCreditGroups(null)).toEqual([]);
    expect(musicBrainzCreditGroups([])).toEqual([]);
  });

  it("names every role it claims to know", () => {
    for (const role of CREDIT_ROLES) {
      expect(en, role).toHaveProperty([`credits.role.${role}`]);
    }
  });
});
