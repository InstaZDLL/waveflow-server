import { queryOptions } from "@tanstack/react-query";

import { getCapabilities } from "../index";

/**
 * What the deployment offers. Held for five minutes: it changes with an
 * operator's configuration, not with a person's actions, and every search
 * asking again would be a round trip to answer a constant.
 */
export const capabilitiesQuery = () =>
  queryOptions({
    queryKey: ["capabilities"],
    queryFn: getCapabilities,
    staleTime: 5 * 60_000,
  });
