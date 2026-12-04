import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { sortRows } from "./sortRows";
import { Table, type TableColumn } from "./Table";

interface Row {
  id: string;
  name: string;
  size: number;
}

const columns: TableColumn<Row>[] = [
  { id: "name", header: "Name", cell: (r) => r.name, sortValue: (r) => r.name },
  {
    id: "size",
    header: "Size",
    cell: (r) => `${r.size} MB`,
    sortValue: (r) => r.size,
    align: "right",
  },
  { id: "action", header: "Action", cell: () => "…" },
];

const rows: Row[] = [
  { id: "a", name: "small.en", size: 466 },
  { id: "b", name: "base.en", size: 142 },
  { id: "c", name: "large-v3", size: 2900 },
];

const bodyNames = () =>
  screen
    .getAllByRole("row")
    .slice(1)
    .map((r) => within(r).getAllByRole("cell")[0]?.textContent);

describe("sortRows", () => {
  it("sorts numbers numerically and strings naturally, both directions", () => {
    expect(sortRows([10, 9, 100], (n) => n, "asc")).toEqual([9, 10, 100]);
    expect(sortRows(["m10", "m9"], (s) => s, "asc")).toEqual(["m9", "m10"]);
    expect(sortRows([1, 3, 2], (n) => n, "desc")).toEqual([3, 2, 1]);
  });

  it("returns the input unchanged without a sort value", () => {
    const input = [3, 1];
    expect(sortRows(input, undefined, "asc")).toBe(input);
  });
});

describe("Table", () => {
  it("renders headers, cells and an accessible caption", () => {
    render(<Table caption="Installed models" columns={columns} rows={rows} rowKey={(r) => r.id} />);
    expect(screen.getByRole("table", { name: "Installed models" })).toBeInTheDocument();
    expect(bodyNames()).toEqual(["small.en", "base.en", "large-v3"]);
    expect(screen.getByText("142 MB")).toBeInTheDocument();
  });

  it("sorts by a column and toggles direction", async () => {
    render(<Table caption="Models" columns={columns} rows={rows} rowKey={(r) => r.id} />);
    const sizeHeader = screen.getByRole("columnheader", { name: "Size" });
    expect(sizeHeader).toHaveAttribute("aria-sort", "none");
    await userEvent.click(screen.getByRole("button", { name: "Size" }));
    expect(bodyNames()).toEqual(["base.en", "small.en", "large-v3"]);
    expect(sizeHeader).toHaveAttribute("aria-sort", "ascending");
    await userEvent.click(screen.getByRole("button", { name: "Size" }));
    expect(bodyNames()).toEqual(["large-v3", "small.en", "base.en"]);
    expect(sizeHeader).toHaveAttribute("aria-sort", "descending");
  });

  it("honours an initial sort and leaves unsortable columns as plain text", () => {
    render(
      <Table
        caption="Models"
        columns={columns}
        rows={rows}
        rowKey={(r) => r.id}
        initialSort={{ columnId: "name", direction: "asc" }}
      />,
    );
    expect(bodyNames()).toEqual(["base.en", "large-v3", "small.en"]);
    expect(screen.queryByRole("button", { name: "Action" })).not.toBeInTheDocument();
    expect(screen.getByRole("columnheader", { name: "Action" })).not.toHaveAttribute("aria-sort");
  });

  it("shows the empty message", () => {
    render(
      <Table
        caption="Models"
        columns={columns}
        rows={[]}
        rowKey={(r) => r.id}
        emptyMessage="No models"
      />,
    );
    expect(screen.getByText("No models")).toBeInTheDocument();
  });

  it("calls onRowClick", async () => {
    const onRowClick = vi.fn();
    render(
      <Table
        caption="Models"
        columns={columns}
        rows={rows}
        rowKey={(r) => r.id}
        onRowClick={onRowClick}
      />,
    );
    await userEvent.click(screen.getByText("base.en"));
    expect(onRowClick).toHaveBeenCalledWith(rows[1]);
  });

  it("renders every row up to 50", () => {
    const many = Array.from({ length: 50 }, (_, i) => ({ id: `r${i}`, name: `m${i}`, size: i }));
    render(<Table caption="Models" columns={columns} rows={many} rowKey={(r) => r.id} />);
    expect(screen.getAllByRole("row")).toHaveLength(51);
  });

  it("virtualises more than 50 rows", () => {
    // jsdom has no layout: give the scroll area a real size so the virtualiser renders a window.
    const h = vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(480);
    const w = vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
    const many = Array.from({ length: 1000 }, (_, i) => ({ id: `r${i}`, name: `m${i}`, size: i }));
    render(<Table caption="Models" columns={columns} rows={many} rowKey={(r) => r.id} />);
    h.mockRestore();
    w.mockRestore();
    const rendered = screen.getAllByRole("row").filter((r) => r.getAttribute("aria-rowindex"));
    expect(rendered.length).toBeGreaterThan(0);
    expect(rendered.length).toBeLessThan(100);
    expect(screen.getByRole("table")).toHaveAttribute("aria-rowcount", "1001");
    expect(screen.getByText("m0")).toBeInTheDocument();
    expect(screen.queryByText("m999")).not.toBeInTheDocument();
  });
});
