// Pure logic: merge a Hugging Face tree listing into the model catalogue.
// No I/O here so it can be tested offline.

const SHA256_RE = /^[0-9a-f]{64}$/;

/**
 * @param {object} catalogue parsed catalogue.v1.json (mutated in place)
 * @param {Array<object>} tree HF tree API entries
 * @returns {{catalogue: object, rows: Array<object>, changed: boolean}}
 */
export function applyTree(catalogue, tree) {
  const byPath = new Map();
  for (const entry of Array.isArray(tree) ? tree : []) {
    if (entry && entry.type === "file" && typeof entry.path === "string") {
      byPath.set(entry.path, entry);
    }
  }

  const rows = [];
  let changed = false;

  for (const artifact of catalogue.artifacts ?? []) {
    const row = {
      id: artifact.id,
      file_name: artifact.file_name,
      size_bytes: artifact.size_bytes ?? null,
      sha256: artifact.sha256 ?? null,
      status: "unchanged",
      sha1: artifact.sha1_upstream ? "not checkable" : "n/a",
    };
    rows.push(row);

    const entry = byPath.get(artifact.file_name);
    if (!entry) {
      row.status = "MISSING";
      continue;
    }

    const sha = entry.lfs?.oid;
    if (typeof sha !== "string" || !SHA256_RE.test(sha)) {
      // Never invent a hash: leave the artifact untouched.
      row.status = "MISSING-HASH";
      continue;
    }
    const size = entry.lfs?.size ?? entry.size;
    if (!Number.isInteger(size) || size <= 0) {
      row.status = "MISSING-HASH";
      continue;
    }

    if (artifact.sha256 !== sha || artifact.size_bytes !== size) {
      artifact.sha256 = sha;
      artifact.size_bytes = size;
      row.status = "updated";
      changed = true;
    }
    row.size_bytes = size;
    row.sha256 = sha;
  }

  return { catalogue, rows, changed };
}

export function formatTable(rows) {
  const header = ["id", "file_name", "size_MB", "sha256", "status", "sha1"];
  const body = rows.map((r) => [
    r.id,
    r.file_name,
    r.size_bytes ? (r.size_bytes / 1e6).toFixed(1) : "-",
    r.sha256 ? r.sha256.slice(0, 12) : "-",
    r.status,
    r.sha1,
  ]);
  const all = [header, ...body];
  const widths = header.map((_, i) => Math.max(...all.map((r) => String(r[i]).length)));
  return all.map((r) => r.map((c, i) => String(c).padEnd(widths[i])).join("  ")).join("\n");
}

/** True when --check should fail. */
export function checkFails(catalogue, rows, changed) {
  return (
    changed ||
    rows.some((r) => r.status === "MISSING" || r.status === "MISSING-HASH") ||
    (catalogue.artifacts ?? []).some((a) => a.sha256 == null)
  );
}
