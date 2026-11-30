import "@ui-sdk/core/web.css"
import "./app.css"
import { mount } from "svelte"
import App from "./App.svelte"
import { createTauriApi } from "./lib/api/tauri"

mount(App, { target: document.getElementById("app")!, props: { api: createTauriApi() } })
