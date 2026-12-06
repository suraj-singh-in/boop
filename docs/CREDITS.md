# Credits and third-party design references

## Figma reference (UI layout)
- **File:** "WisprFlow / Voice to Text Tool (Community)", a community recreation of the Wispr Flow UI, used as a layout reference (duplicated to the developer's Figma drafts).
- **Used:** layout, spacing, type scale, neutral colours, component structure (ADR-014).
- **Not used:** name, logo, wordmark, illustrations, screenshots, marketing copy, brand purple (#753DB0 / #A16AFF). No assets were exported.
- **License:** not yet verified on the Figma Community page. Until it is, nothing from the file is copied into the repo beyond measured values (colours, sizes); treat it as reference only.

## Fonts
- Crimson Text: SIL Open Font License 1.1 (display headings).
- Inter: SIL Open Font License 1.1 (UI). Replaces the reference's SF Pro Text, which is Apple-licensed.
- JetBrains Mono: SIL Open Font License 1.1.

Bundling the font files happens in T-060.

## Speech models

- **Hinglish (Swift)**: [Oriserve Whisper-Hindi2Hinglish-Swift](https://huggingface.co/Oriserve/Whisper-Hindi2Hinglish-Swift), Apache-2.0, fine-tuned from OpenAI Whisper (MIT). Boop converts it to whisper.cpp format in its release workflow and hosts it as a release asset.
- **Test data**: the Hinglish benchmark uses clips from the MUCS 2021 Hindi-English test set ([OpenSLR 104](https://www.openslr.org/104), CC BY-SA 4.0), kept outside the repo.
