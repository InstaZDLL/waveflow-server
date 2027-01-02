import { describe, expect, it, vi } from "vitest";

import { type PlaylistVerbs, playlistMenuItems } from "./playlist-menu";

const verbs = (): Required<PlaylistVerbs> => ({
  play: vi.fn(),
  addQueue: vi.fn(),
  save: vi.fn(),
  rename: vi.fn(),
  publish: vi.fn(),
  remove: vi.fn(),
});
const playlist = { id: "p", name: "Evening", public: false, songCount: 3 };
const keys = (items: { key: string }[]) => items.map((item) => item.key);
const t = (key: string) => key;

describe("playlistMenuItems", () => {
  it("offers its owner every action the list used to lay out", () => {
    const items = playlistMenuItems({
      playlist,
      mine: true,
      queueLength: 2,
      verbs: verbs(),
      t,
    });
    expect(keys(items)).toEqual([
      "play",
      "add-queue",
      "save",
      "rename",
      "public",
      "delete",
    ]);
    expect(items.at(-1)?.danger).toBe(true);
  });

  it("offers another account only what reads the playlist", () => {
    const items = playlistMenuItems({
      playlist: { ...playlist, public: true },
      mine: false,
      queueLength: 2,
      verbs: verbs(),
      t,
    });
    expect(keys(items)).toEqual(["play", "save"]);
  });

  it("leaves out what could not be done", () => {
    // Nothing to play or to save in an empty playlist, and no queue to add.
    const items = playlistMenuItems({
      playlist: { ...playlist, songCount: 0 },
      mine: true,
      queueLength: 0,
      verbs: verbs(),
      t,
    });
    expect(keys(items)).toEqual(["rename", "public", "delete"]);
  });

  it("has no Play where the screen has one of its own", () => {
    const { play: _play, ...rest } = verbs();
    const items = playlistMenuItems({
      playlist,
      mine: false,
      queueLength: 0,
      verbs: rest,
      t,
    });
    expect(keys(items)).toEqual(["save"]);
  });

  it("says whether the playlist is published, and asks for the other", () => {
    for (const published of [false, true]) {
      const bound = verbs();
      const entry = playlistMenuItems({
        playlist: { ...playlist, public: published },
        mine: true,
        queueLength: 0,
        verbs: bound,
        t,
      }).find((item) => item.key === "public");
      expect(entry?.checked).toBe(published);
      entry?.run();
      expect(bound.publish).toHaveBeenCalledWith(!published);
    }
  });
});
