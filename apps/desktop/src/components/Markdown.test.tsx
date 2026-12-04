import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { parseBlocks } from "@/lib/markdown";
import { Markdown } from "./Markdown";

describe("parseBlocks", () => {
  it("reads headings, lists, tasks, numbers and paragraphs", () => {
    const md =
      "# Plan\n\nIntro line\ncontinues\n\n- one\n  - nested\n- [ ] todo\n- [x] done\n1. first\n2) second";
    expect(parseBlocks(md)).toEqual([
      { kind: "heading", level: 1, text: "Plan" },
      { kind: "para", text: "Intro line continues" },
      { kind: "item", depth: 0, marker: "bullet", text: "one" },
      { kind: "item", depth: 1, marker: "bullet", text: "nested" },
      { kind: "item", depth: 0, marker: "todo", text: "todo" },
      { kind: "item", depth: 0, marker: "done", text: "done" },
      { kind: "item", depth: 0, marker: "number", text: "first" },
      { kind: "item", depth: 0, marker: "number", text: "second" },
    ]);
  });

  it("handles CRLF and an empty string", () => {
    expect(parseBlocks("a\r\nb")).toEqual([{ kind: "para", text: "a b" }]);
    expect(parseBlocks("")).toEqual([]);
  });
});

describe("Markdown", () => {
  it("renders inline bold, italic and code", () => {
    const { container } = render(<Markdown text="Use **bold**, *soft* and `code` here" />);
    expect(container.querySelector("strong")).toHaveTextContent("bold");
    expect(container.querySelector("em")).toHaveTextContent("soft");
    expect(container.querySelector("code")).toHaveTextContent("code");
  });

  it("never renders HTML from the text", () => {
    const { container } = render(
      <Markdown text={'<img src=x onerror="alert(1)"> <script>alert(2)</script> **ok**'} />,
    );
    expect(container.querySelector("img")).toBeNull();
    expect(container.querySelector("script")).toBeNull();
    expect(container).toHaveTextContent('<img src=x onerror="alert(1)">');
  });

  it("numbers ordered items and labels tasks for screen readers", () => {
    render(<Markdown text={"1. a\n2. b\n- [ ] call Priya"} />);
    expect(screen.getByText("2.")).toBeInTheDocument();
    expect(screen.getByText("To do:")).toBeInTheDocument();
  });

  it("headings become h3–h5", () => {
    const { container } = render(<Markdown text={"# A\n## B\n### C"} />);
    expect([...container.querySelectorAll("h3,h4,h5")].map((h) => h.tagName)).toEqual([
      "H3",
      "H4",
      "H5",
    ]);
  });
});
