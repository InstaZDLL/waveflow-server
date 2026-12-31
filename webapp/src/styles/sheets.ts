// The stylesheet as the tests read it: the entry with its parts inlined.

/**
 * `styles.css` is only a list of `@import`s, which Vite resolves at build
 * time and `?raw` does not: read raw, it would hand a test a list of paths and
 * not one rule. So it is rebuilt here from its parts, in the order it imports
 * them, which is the order the cascade sees.
 *
 * **Every part is read, or this throws.** A part the entry does not import
 * ships nowhere and would be checked by nothing; one it names that does not
 * exist would leave a hole; a second sheet beside it would be a second
 * cascade. All three fail at import, before any assertion runs.
 */
const entries = import.meta.glob<string>("./*.css", {
  query: "?raw",
  import: "default",
  eager: true,
});
const parts = import.meta.glob<string>("./*/*.css", {
  query: "?raw",
  import: "default",
  eager: true,
});

const ENTRY = "./styles.css";
const IMPORT = /^@import "(\.\/[^"]+)";$/gm;
const unread = new Set([...Object.keys(entries), ...Object.keys(parts)]);

function inline(entry: string): string {
  const source = entries[entry];
  if (source === undefined) throw new Error(`no stylesheet ${entry}`);
  unread.delete(entry);
  return source.replace(IMPORT, (_line, path: string) => {
    const part = parts[path];
    if (part === undefined) throw new Error(`${entry} imports ${path}`);
    unread.delete(path);
    return part;
  });
}

export const styles = inline(ENTRY);

if (unread.size > 0) {
  throw new Error(`${ENTRY} does not import ${[...unread].join(", ")}`);
}
