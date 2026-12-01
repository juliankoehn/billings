import "@fontsource/barlow/400.css"
import "@fontsource/barlow/500.css"
import "@fontsource/barlow/600.css"
import "@fontsource/barlow/700.css"
import "@fontsource/barlow-semi-condensed/600.css"
import "@fontsource/barlow-semi-condensed/700.css"
import "@ui-sdk/core/web.css"
import "./app.css"
import "./motion.css"
import { mount } from "svelte"
import App from "./App.svelte"
import type { BillingsApi } from "./lib/api/client"
import { createTauriApi } from "./lib/api/tauri"
import { initWindowFrame } from "./lib/desktop"

async function pickApi(): Promise<BillingsApi> {
  if ("__TAURI_INTERNALS__" in window || !import.meta.env.DEV) return createTauriApi()
  const { createSampleApi } = await import("./lib/api/sample")
  return createSampleApi()
}

void initWindowFrame()

pickApi().then((api) => mount(App, { target: document.getElementById("app")!, props: { api } }))
