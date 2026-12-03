// Fills size_bytes and sha256 in model-catalogue/catalogue.v1.json from the
// Hugging Face tree API. Usage: node scripts/fill-catalogue-hashes.mjs [--check]
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { applyTree, formatTable, checkFails } from "./lib/catalogue-hashes.mjs";

const TREE_URL = "https://huggingface.co/api/models/ggerganov/whisper.cpp/tree/main";
const here = path.dirname(fileURLToPath(import.meta.url));
const cataloguePath = path.resolve(here, "..", "model-catalogue", "catalogue.v1.json");
const checkOnly = process.argv.includes("--check");

async function fetchTree() {
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), 30_000);
  try {
    const res = await fetch(TREE_URL, {
      headers: { "User-Agent": "SayAI-catalogue-script" },
      signal: ctrl.signal,
    });
    if (!res.ok) throw new Error(`HTTP ${res.status} from ${TREE_URL}`);
    return await res.json();
  } finally {
    clearTimeout(timer);
  }
}

try {
  const catalogue = JSON.parse(readFileSync(cataloguePath, "utf8"));
  const tree = await fetchTree();
  const { rows, changed } = applyTree(catalogue, tree);
  console.log(formatTable(rows));

  if (checkOnly) {
    const fails = checkFails(catalogue, rows, changed);
    console.log(fails ? "check: FAILED" : "check: ok");
    process.exitCode = fails ? 1 : 0;
  } else if (changed) {
    writeFileSync(cataloguePath, JSON.stringify(catalogue, null, 2) + "\n");
    console.log("catalogue updated");
  } else {
    console.log("no changes");
  }
} catch (err) {
  console.error(`error: ${err?.message ?? err}`);
  // exitCode (not process.exit) avoids a libuv assertion on Windows with pending fetch handles.
  process.exitCode = 2;
}
