---
description: Read the SayAI Figma reference through the Figma MCP server and update UI_SPEC.md and design tokens (task T-002 / T-079)
---

Figma file: https://www.figma.com/design/OSyqFNSZvCaWlvOfigwauW/WisprFlow---Voice-to-Text-Tool--Community-?node-id=7002-5433
(file key `OSyqFNSZvCaWlvOfigwauW`, start node `7002:5433`). If the developer gave a different link in $ARGUMENTS (for example their own duplicate), use that.

1. Confirm the `figma` MCP server is connected (`/mcp`). If it isn't, stop and give the developer the T-H02 steps.
2. Get metadata for the start node and its page; list all top-level frames with names and node IDs.
3. Map frames to screens S1–S17 in `docs/UI_SPEC.md` §3. Fill name, node ID and deviations. Screens with no frame: write "No frame — build from components".
4. For representative frames (main window, overlay pill, settings, list views), fetch design context/variables and screenshots. Extract: colour styles/variables, text styles (family, size, weight, line height), spacing scale, radii, shadows, component patterns (buttons, inputs, list rows, sidebar).
5. Write `apps/desktop/src/styles/tokens.css` (light and dark) and map tokens in `tailwind.config.ts`. Follow ADR-014 and UI_SPEC §1: reuse neutrals/spacing/type scale; choose SayAI's own primary colour (different hue from the reference brand colour, WCAG AA on both themes) and record the choice and contrast ratios in UI_SPEC §4.
6. Do not copy the Wispr Flow name, logo, illustrations or marketing copy. Export only generic UI icons, and only if the file's license allows; record the license in `docs/CREDITS.md`.
7. Update UI_SPEC §4 with the final token values. Commit as `T-002: Figma sync (tokens + frame map)` (or `T-079: …` when used for the UI review).
8. Report: frames found, mapping coverage, tokens written, open questions.

If the Figma MCP server can't read the community file, ask the developer to open it in Figma, choose **Duplicate to your drafts**, and send the new link. As a last resort, use Claude in Chrome to view the file and take screenshots, then extract tokens visually and mark them "approximate" in UI_SPEC §4.
