// The registry of external workers on the administration page (RFC-033).

import { expect, test } from "@playwright/test";

import { resetAndMockApi } from "./fixtures/api";
import { seenWorker, workers } from "./fixtures/workers";

test.beforeEach(resetAndMockApi);

/**
 * Registering hands the token over once, beside the name it belongs to, and
 * a name already taken says so rather than failing in general. Off, the panel
 * says that no worker can connect yet.
 */
test("registers a worker and shows its token once", async ({ page }) => {
  await page.goto("/settings/admin/workers");
  const panel = page.locator(".workers-panel");
  await expect(panel.getByText("WAVEFLOW_WORKERS is off")).toBeVisible();
  await expect(panel.getByText("No worker registered.")).toBeVisible();

  await panel.getByRole("textbox", { name: "Worker name" }).fill("acquisition");
  await panel
    .getByRole("textbox", { name: "What it is for (optional)" })
    .fill("Finds records");
  await panel.getByRole("button", { name: "Register", exact: true }).click();

  await expect(
    panel.getByText("Copy the token of acquisition now"),
  ).toBeVisible();
  await expect(panel.locator(".secret-output")).toHaveText(
    "wfw_fixture-token-1",
  );
  const row = panel.getByRole("listitem").filter({ hasText: "acquisition" });
  await expect(row.getByText("Finds records")).toBeVisible();
  await expect(row.getByText("Never connected")).toBeVisible();

  await panel.getByRole("textbox", { name: "Worker name" }).fill("ACQUISITION");
  await panel.getByRole("button", { name: "Register", exact: true }).click();
  await expect(panel.getByRole("alert")).toHaveText(
    "Another worker already has that name.",
  );
  expect(workers.list).toHaveLength(1);
});

/**
 * A worker that has said hello shows what it runs and what the server
 * recognised; disabling, a new token and deleting each reach the server once,
 * and deleting asks first.
 */
test("disables, rotates and deletes a worker", async ({ page }) => {
  workers.enabled = true;
  workers.list = [seenWorker("clips")];
  await page.goto("/settings/admin/workers");
  const panel = page.locator(".workers-panel");
  await expect(panel.getByText("WAVEFLOW_WORKERS is off")).toHaveCount(0);
  const row = panel.getByRole("listitem").filter({ hasText: "clips" });
  await expect(row.getByText("fixture-worker 0.1.0")).toBeVisible();
  await expect(
    row.getByText("Recognised: job:acquire.release, library:deliver"),
  ).toBeVisible();

  await row.getByRole("button", { name: "Disable: clips" }).click();
  await expect(row.getByText("disabled")).toBeVisible();
  await expect(
    row.getByRole("button", { name: "Enable: clips" }),
  ).toBeVisible();

  // The list fails to reload after the rotation: the row must take the new
  // token's state from the rotation's own answer.
  workers.listFails = true;
  await row.getByRole("button", { name: "New token: clips" }).click();
  await expect(panel.locator(".secret-output")).toHaveText(
    "wfw_fixture-token-1",
  );
  // What the old token last said is history until the new one says hello.
  await expect(
    row.getByText("not connected since its new token"),
  ).toBeVisible();
  workers.listFails = false;

  await row.getByRole("button", { name: "Delete: clips" }).click();
  expect(workers.writes.filter((write) => write.startsWith("DELETE"))).toEqual(
    [],
  );
  await row.getByRole("button", { name: "Delete clips for good" }).click();
  await expect(panel.getByText("No worker registered.")).toBeVisible();
  // The token of a worker that no longer exists is not left on screen.
  await expect(panel.locator(".secret-output")).toHaveCount(0);
  expect(workers.writes).toEqual([
    "PATCH /api/v2/admin/workers/worker-clips",
    "POST /api/v2/admin/workers/worker-clips/token",
    "DELETE /api/v2/admin/workers/worker-clips",
  ]);
});

/**
 * A worker deleted is gone from the panel at once, even when the reading that
 * follows fails: the panel would otherwise keep showing the registry it had,
 * and a second click would ask for a worker that no longer exists.
 */
test("keeps a deleted worker gone when the registry cannot be read again", async ({
  page,
}) => {
  workers.enabled = true;
  workers.list = [seenWorker("clips"), seenWorker("radar")];
  await page.goto("/settings/admin/workers");
  const panel = page.locator(".workers-panel");
  const row = panel.getByRole("listitem").filter({ hasText: "clips" });
  await expect(row).toBeVisible();

  workers.listFails = true;
  await row.getByRole("button", { name: "Delete: clips" }).click();
  await row.getByRole("button", { name: "Delete clips for good" }).click();
  await expect(
    panel.getByRole("listitem").filter({ hasText: "clips" }),
  ).toHaveCount(0);
  await expect(
    panel.getByRole("listitem").filter({ hasText: "radar" }),
  ).toBeVisible();
  expect(workers.writes).toEqual(["DELETE /api/v2/admin/workers/worker-clips"]);
});

/**
 * A token shown here and then replaced from another panel no longer works:
 * once the registry shows the newer one, it is not left on offer to copy.
 */
test("drops a shown token another rotation replaced", async ({ page }) => {
  workers.enabled = true;
  workers.list = [seenWorker("clips")];
  await page.goto("/settings/admin/workers");
  const panel = page.locator(".workers-panel");
  const row = panel.getByRole("listitem").filter({ hasText: "clips" });
  await row.getByRole("button", { name: "New token: clips" }).click();
  await expect(panel.locator(".secret-output")).toHaveText(
    "wfw_fixture-token-1",
  );

  workers.list[0].token_issued_at += 1;
  await row.getByRole("button", { name: "Disable: clips" }).click();
  await expect(row.getByText("disabled")).toBeVisible();
  await expect(panel.locator(".secret-output")).toHaveCount(0);
});

/**
 * A token shown here whose worker another panel deleted no longer works
 * either; a worker registered here, though, is not taken for a deleted one
 * when the registry cannot be read again.
 */
test("drops a shown token whose worker was deleted elsewhere", async ({
  page,
}) => {
  workers.enabled = true;
  workers.list = [seenWorker("radar")];
  await page.goto("/settings/admin/workers");
  const panel = page.locator(".workers-panel");
  await expect(panel.getByRole("listitem")).toHaveCount(1);

  workers.listFails = true;
  await panel.getByRole("textbox", { name: "Worker name" }).fill("clips");
  await panel.getByRole("button", { name: "Register", exact: true }).click();
  await expect(panel.locator(".secret-output")).toHaveText(
    "wfw_fixture-token-1",
  );
  await expect(
    panel.getByRole("listitem").filter({ hasText: "clips" }),
  ).toBeVisible();

  workers.listFails = false;
  workers.list = workers.list.filter((worker) => worker.name !== "clips");
  const radar = panel.getByRole("listitem").filter({ hasText: "radar" });
  await radar.getByRole("button", { name: "Disable: radar" }).click();
  await expect(
    panel.getByRole("listitem").filter({ hasText: "clips" }),
  ).toHaveCount(0);
  await expect(panel.locator(".secret-output")).toHaveCount(0);
});

/** Enabling shows what the server answered, even if the list then fails. */
test("shows a worker enabled when the registry cannot be read again", async ({
  page,
}) => {
  workers.enabled = true;
  workers.list = [{ ...seenWorker("clips"), disabled: true }];
  await page.goto("/settings/admin/workers");
  const row = page
    .locator(".workers-panel")
    .getByRole("listitem")
    .filter({ hasText: "clips" });
  await expect(
    row.getByRole("button", { name: "Enable: clips" }),
  ).toBeVisible();

  workers.listFails = true;
  await row.getByRole("button", { name: "Enable: clips" }).click();
  await expect(
    row.getByRole("button", { name: "Disable: clips" }),
  ).toBeVisible();
  await expect(row.getByText("disabled")).toHaveCount(0);
});
