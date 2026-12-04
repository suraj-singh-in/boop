/** Block parser for the small Markdown renderer (components/Markdown.tsx). */

export type Block =
  | { kind: "heading"; level: 1 | 2 | 3; text: string }
  | { kind: "item"; depth: number; marker: "bullet" | "number" | "todo" | "done"; text: string }
  | { kind: "para"; text: string };

export function parseBlocks(md: string): Block[] {
  const blocks: Block[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) blocks.push({ kind: "para", text: para.join(" ") });
    para = [];
  };
  for (const raw of md.replace(/\r\n/g, "\n").split("\n")) {
    const line = raw.replace(/\t/g, "  ");
    if (line.trim() === "") {
      flush();
      continue;
    }
    const h = /^(#{1,3})\s+(.*)$/.exec(line.trim());
    if (h?.[1] && h[2] !== undefined) {
      flush();
      blocks.push({ kind: "heading", level: h[1].length as 1 | 2 | 3, text: h[2] });
      continue;
    }
    const indent = line.match(/^ */)?.[0].length ?? 0;
    const depth = Math.min(4, Math.floor(indent / 2));
    const body = line.trim();
    const task = /^[-*+]\s+\[( |x|X)\]\s+(.*)$/.exec(body);
    if (task?.[2] !== undefined) {
      flush();
      blocks.push({
        kind: "item",
        depth,
        marker: task[1] === " " ? "todo" : "done",
        text: task[2],
      });
      continue;
    }
    const bullet = /^[-*+]\s+(.*)$/.exec(body);
    if (bullet?.[1] !== undefined) {
      flush();
      blocks.push({ kind: "item", depth, marker: "bullet", text: bullet[1] });
      continue;
    }
    const num = /^\d+[.)]\s+(.*)$/.exec(body);
    if (num?.[1] !== undefined) {
      flush();
      blocks.push({ kind: "item", depth, marker: "number", text: num[1] });
      continue;
    }
    para.push(body);
  }
  flush();
  return blocks;
}

/** The number to show for each ordered item (1, 2, …; restarts after any other block). */
export function ordinals(blocks: Block[]): number[] {
  const out: number[] = [];
  let n = 0;
  for (const b of blocks) {
    n = b.kind === "item" && b.marker === "number" ? n + 1 : 0;
    out.push(n);
  }
  return out;
}
