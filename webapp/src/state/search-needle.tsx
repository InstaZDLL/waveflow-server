// What is being searched for: one needle, typed in the bar or on the page.
import { useMatches, useNavigate, useSearch } from "@tanstack/react-router";
import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

/**
 * How long the typing has to settle before the search is asked.
 *
 * A quarter of a second: long enough that a word typed at speed asks once,
 * short enough that the answer feels like a consequence of the typing rather
 * than of stopping. Submitting the form does not wait.
 */
export const SEARCH_DEBOUNCE_MS = 250;

/** Marks the fields the shortcut may focus; only the one drawn is taken. */
export const SEARCH_FIELD = "data-search-field";

type SearchNeedle = {
  /** What is in the field, as typed. */
  text: string;
  setText: (text: string) => void;
  /** Ask now, without waiting for the typing to settle. */
  submit: () => void;
};

const SearchNeedleContext = createContext<SearchNeedle | null>(null);

/**
 * Holds the search field's text for the top bar and for the search page, and
 * keeps the address in step with it as `/search?q=…`.
 *
 * There is one search and two places to type it: the bar, wherever the
 * visitor is, and the page's own form where the bar is not drawn (a phone).
 * Both are this one text, so neither can disagree with the other.
 *
 * The first letter typed away from the search page opens it, as a new entry
 * of the history, so Back returns to the page that was left; every later
 * change replaces that entry instead of stacking one per pause. Arriving at
 * an address by any other road — Back, Forward, a link — sets the text from
 * it, and leaving the page empties the field.
 */
export function SearchNeedleProvider({ children }: { children: ReactNode }) {
  const navigate = useNavigate();
  const onSearch = useMatches({
    select: (matches) =>
      matches.some((match) => match.staticData.search === true),
  });
  const asked = useSearch({
    strict: false,
    select: (search) => (typeof search.q === "string" ? search.q : ""),
  });
  // What the address says is being searched for; nothing, off the page.
  const current = onSearch ? asked : "";
  const [text, setText] = useState(current);
  // The needle this provider last sent to the address. The address catching
  // up with it is not news, and must not overwrite what was typed since.
  const sent = useRef<string | null>(null);
  // The pause being waited out, so that submitting can call it off: left to
  // fire, it would open the search page a second time.
  const pause = useRef<ReturnType<typeof setTimeout> | null>(null);

  const go = useCallback(
    (needle: string) => {
      if (pause.current !== null) clearTimeout(pause.current);
      pause.current = null;
      sent.current = needle;
      void navigate({
        to: "/search",
        search: needle ? { q: needle } : {},
        replace: onSearch,
      });
    },
    [navigate, onSearch],
  );

  useEffect(() => {
    if (sent.current === current) {
      sent.current = null;
      return;
    }
    setText(current);
  }, [current]);

  useEffect(() => {
    const needle = text.trim();
    if (needle === current) return;
    const timer = setTimeout(() => go(needle), SEARCH_DEBOUNCE_MS);
    pause.current = timer;
    return () => clearTimeout(timer);
  }, [text, current, go]);

  const submit = useCallback(() => {
    const needle = text.trim();
    if (needle !== current) go(needle);
  }, [text, current, go]);

  const value = useMemo(() => ({ text, setText, submit }), [text, submit]);
  return (
    <SearchNeedleContext.Provider value={value}>
      {children}
    </SearchNeedleContext.Provider>
  );
}

export function useSearchNeedle(): SearchNeedle {
  const needle = useContext(SearchNeedleContext);
  if (!needle) throw new Error("useSearchNeedle requires SearchNeedleProvider");
  return needle;
}

/** The search field on screen, if one is drawn at this width. */
export function drawnSearchField(): HTMLInputElement | null {
  for (const field of document.querySelectorAll<HTMLInputElement>(
    `input[${SEARCH_FIELD}]`,
  )) {
    if (field.getClientRects().length > 0) return field;
  }
  return null;
}
