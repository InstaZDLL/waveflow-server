// What this deployment offers beyond the API itself.

import { call } from "./client";

export type Capabilities = {
  /**
   * An acquisition sidecar is deployed under `/acquire/`. The server neither
   * runs nor proxies it; this only says an operator put it there.
   */
  acquisition: boolean;
};

export const getCapabilities = () => call<Capabilities>("/api/v2/capabilities");
