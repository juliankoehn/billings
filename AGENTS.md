# Agents

- Fachlogik gehört ausschließlich in `crates/billings-core`. Tauri-Commands (`apps/desktop/src-tauri`) übersetzen nur.
- Das Frontend (`ui/`) ruft nie `invoke` direkt auf, nur über `ui/src/lib/api/`.
- Before using ui-sdk, follow the ui-sdk skill if it's installed, and read `ui/node_modules/@ui-sdk/svelte/docs/llms.txt`. To build a new component, also search `node_modules/@ui-sdk/svelte/docs/core.md` by heading, and read `rendering.md` next to it.
- Design: `docs/superpowers/specs/2026-11-30-billings-design.md`.
