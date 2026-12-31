/** Cuts by the characters a reader sees. Firefox has had it since 125 only. */
const segmenter =
  "Segmenter" in Intl
    ? new Intl.Segmenter(undefined, { granularity: "grapheme" })
    : null;

/**
 * The letter that stands for a name with no picture: its first character as
 * it is seen. An emoji is two units of a string and often several joined ones,
 * an accent can be a mark of its own, and a part alone draws as something
 * else, or as `�`.
 */
export function initial(name: string | undefined): string {
  const text = name?.trim() ?? "";
  const [seen] = segmenter?.segment(text) ?? [];
  const [point = ""] = text;
  return (seen?.segment ?? point).toLocaleUpperCase();
}
