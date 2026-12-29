// Signing out from the shell, and saying so when the server did not confirm.
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";

import { ApiError, currentUser, SESSION_CHANGED } from "../api";
import { signOut } from "../lib/sign-out";

/**
 * The shell's way out, shared by the account menu and the phone's sheet.
 *
 * `refused` is a sign-out the server did not confirm: said beside the control
 * that asked, and taken back by the next try. Each caller holds its own, so
 * the refusal is read where the press was made.
 */
export function useSignOut(): { leave: () => void; refused: boolean } {
  const navigate = useNavigate();
  const user = currentUser();
  const [refused, setRefused] = useState(false);
  const leave = () => {
    setRefused(false);
    void signOut(
      () => navigate({ to: "/login" }),
      undefined,
      (failure) => {
        // The browser is another account's by now, signed in from another
        // tab: this page shows the wrong one, and is read again.
        if (failure instanceof ApiError && failure.code === SESSION_CHANGED) {
          window.location.reload();
          return;
        }
        setRefused(true);
      },
      // The account drawn here, which a renewal in the background may have
      // made another than the one this document holds by now.
      user?.id,
    );
  };
  return { leave, refused };
}
