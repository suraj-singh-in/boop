type Tree = { [key: string]: string | Tree };

/** Deep-merges message trees; later parts add keys to groups an earlier part started. */
export function mergeDeep(...parts: object[]): Tree {
  const out: Tree = {};
  for (const part of parts) {
    for (const [key, value] of Object.entries(part as Tree)) {
      const prev = out[key];
      out[key] =
        typeof value === "string" ? value : mergeDeep(typeof prev === "object" ? prev : {}, value);
    }
  }
  return out;
}
