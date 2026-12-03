import test from "node:test";
import assert from "node:assert/strict";
import { applyTree } from "./catalogue-hashes.mjs";

const SHA = "a".repeat(64);
const make = () => ({
  schema_version: 1,
  _comment: "keep me",
  artifacts: [
    { id: "x", file_name: "ggml-x.bin", size_bytes: 0, sha256: null, sha1_upstream: "abc" },
  ],
});
const entry = (over = {}) => ({
  type: "file",
  path: "ggml-x.bin",
  size: 134,
  lfs: { oid: SHA, size: 1000, pointerSize: 134 },
  ...over,
});

test("matches and updates size and sha256", () => {
  const { catalogue, rows, changed } = applyTree(make(), [entry()]);
  assert.equal(catalogue.artifacts[0].sha256, SHA);
  assert.equal(catalogue.artifacts[0].size_bytes, 1000);
  assert.equal(rows[0].status, "updated");
  assert.equal(rows[0].sha1, "not checkable");
  assert.equal(changed, true);
});

test("second run is unchanged", () => {
  const first = applyTree(make(), [entry()]);
  const second = applyTree(first.catalogue, [entry()]);
  assert.equal(second.changed, false);
  assert.equal(second.rows[0].status, "unchanged");
});

test("missing file is reported and left alone", () => {
  const { catalogue, rows, changed } = applyTree(make(), []);
  assert.equal(rows[0].status, "MISSING");
  assert.equal(catalogue.artifacts[0].sha256, null);
  assert.equal(changed, false);
});

test("entry without lfs never gets a hash", () => {
  const { catalogue, rows } = applyTree(make(), [entry({ lfs: undefined })]);
  assert.equal(rows[0].status, "MISSING-HASH");
  assert.equal(catalogue.artifacts[0].sha256, null);
});

test("invalid lfs.oid is rejected", () => {
  for (const oid of ["xyz", "A".repeat(64), "a".repeat(63)]) {
    const { catalogue, rows } = applyTree(make(), [entry({ lfs: { oid, size: 5 } })]);
    assert.equal(rows[0].status, "MISSING-HASH");
    assert.equal(catalogue.artifacts[0].sha256, null);
  }
});

test("unknown top-level fields are preserved", () => {
  const { catalogue } = applyTree(make(), [entry()]);
  assert.equal(catalogue._comment, "keep me");
  assert.equal(catalogue.schema_version, 1);
});
