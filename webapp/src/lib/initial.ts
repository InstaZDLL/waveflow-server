/**
 * The letter that stands for a name with no picture. By code point and not by
 * index: an emoji is two units of a string, and the first alone draws as `�`.
 */
export function initial(name: string | undefined): string {
  const [first = ""] = name?.trim() ?? "";
  return first.toLocaleUpperCase();
}
