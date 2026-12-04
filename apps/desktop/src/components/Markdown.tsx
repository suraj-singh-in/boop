import type { ReactNode } from "react";
import { cx } from "@/components/ui/cx";
import { ordinals, parseBlocks } from "@/lib/markdown";

/**
 * Small Markdown renderer for AI output (UI_SPEC §8: "Markdown rendered without raw
 * HTML"). It builds React elements only — HTML in the text is shown as text, never run.
 * Supports headings (#–###), bullet / numbered / task lists with indentation,
 * paragraphs, **bold**, *italic* and `code`.
 */

/** Inline **bold**, *italic*, `code`; everything else is plain text. */
function renderInline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  const re = /(`[^`]+`|\*\*[^*]+\*\*|\*[^*\s][^*]*\*)/g;
  let last = 0;
  let key = 0;
  for (let m = re.exec(text); m !== null; m = re.exec(text)) {
    if (m.index > last) out.push(text.slice(last, m.index));
    const tok = m[0];
    if (tok.startsWith("`")) {
      out.push(
        <code key={key++} className="rounded-sm bg-surface-muted px-1 font-mono text-sm">
          {tok.slice(1, -1)}
        </code>,
      );
    } else if (tok.startsWith("**")) {
      out.push(<strong key={key++}>{tok.slice(2, -2)}</strong>);
    } else {
      out.push(<em key={key++}>{tok.slice(1, -1)}</em>);
    }
    last = m.index + tok.length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

const MARK: Record<string, string> = { bullet: "•", todo: "☐", done: "☑" };

export function Markdown({ text, className }: { text: string; className?: string }) {
  const blocks = parseBlocks(text);
  const nums = ordinals(blocks);
  return (
    <div className={cx("flex flex-col gap-2 text-sm text-text", className)}>
      {blocks.map((b, i) => {
        if (b.kind === "heading") {
          const size = b.level === 1 ? "text-lg" : b.level === 2 ? "text-base" : "text-sm";
          const H = `h${b.level + 2}` as "h3" | "h4" | "h5";
          return (
            <H key={i} className={cx("font-semibold", size)}>
              {renderInline(b.text)}
            </H>
          );
        }
        if (b.kind === "item") {
          return (
            <div key={i} className="flex gap-2" style={{ paddingLeft: `${b.depth * 1.25}rem` }}>
              <span aria-hidden="true" className="w-4 shrink-0 text-text-muted">
                {b.marker === "number" ? `${nums[i]}.` : MARK[b.marker]}
              </span>
              <span>
                {b.marker === "done" && <span className="sr-only">Done: </span>}
                {b.marker === "todo" && <span className="sr-only">To do: </span>}
                {renderInline(b.text)}
              </span>
            </div>
          );
        }
        return <p key={i}>{renderInline(b.text)}</p>;
      })}
    </div>
  );
}
