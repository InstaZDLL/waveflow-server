import { Outlet } from "@tanstack/react-router";

import { ManageStrip } from "../../app/manage-rail";
import { SourceOffer } from "../../components/layout/source-offer";

/**
 * The frame every page of Manage is drawn in: on a phone, the row of its
 * places; then the page; then the server's offer of its own source, which
 * these pages carried under Settings.
 */
export function ManageFrame() {
  return (
    <>
      <ManageStrip />
      <Outlet />
      <SourceOffer />
    </>
  );
}
