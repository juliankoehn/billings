import "@ui-sdk/core/web.css"
import "./app.css"
import { mount } from "svelte"
import App from "./App.svelte"
import type { BillingsApi } from "./lib/api/client"
import { createTauriApi } from "./lib/api/tauri"

async function pickApi(): Promise<BillingsApi> {
  if ("__TAURI_INTERNALS__" in window || !import.meta.env.DEV) return createTauriApi()
  const { createFakeApi } = await import("./lib/api/fake")
  return createFakeApi({
    customers: [{ companyName: "ACME GmbH" }, { contactName: "Wladimir Petrov", city: "Köln" }],
    nextNumber: 43,
    settings: { company: { name: "Julian Köhn Software", ownerName: "", legalForm: "", street: "Musterweg 5", postalCode: "50667", city: "Köln", country: "DE", phone: "", email: "", website: "", taxNumber: "215/5555/1234", vatId: "", registerCourt: "", registerNumber: "", managingDirectors: "" } },
  })
}

pickApi().then((api) => mount(App, { target: document.getElementById("app")!, props: { api } }))
