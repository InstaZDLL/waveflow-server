// Which of the two navigations the viewport draws, and the way out beside the rail.

import type { Page } from "@playwright/test";

/**
 * Whether the page shows the phone's bottom navigation rather than the
 * sidebar.
 *
 * `isVisible()` answers at once, without waiting. Asked while the shell was
 * still mounting, it saw neither navigation, and a test on a phone then looked
 * for its links in the sidebar a phone never draws, until it timed out — on a
 * loaded machine, now and then. This waits for whichever one the viewport
 * draws, then asks.
 */
export async function onPhoneNavigation(page: Page): Promise<boolean> {
  await page
    .locator(".mobile-navigation:visible, .primary-navigation:visible")
    .first()
    .waitFor();
  return page.locator(".mobile-navigation").isVisible();
}

/**
 * Signs out the way a visitor beside the rail does: the account's button in
 * the top bar, then the menu's last entry. A phone has no top bar; its way
 * out is the More sheet's.
 */
export async function signOutFromAccountMenu(page: Page): Promise<void> {
  await page.getByRole("button", { name: /^Account: / }).click();
  await page.getByRole("menuitem", { name: "Sign out" }).click();
}
