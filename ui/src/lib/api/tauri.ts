import { invoke } from "@tauri-apps/api/core"
import { open } from "@tauri-apps/plugin-dialog"
import { type BillingsApi, toApiError } from "./client"

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args)
  } catch (e) {
    throw toApiError(e)
  }
}

function fromBase64(b64: string): Uint8Array {
  const bin = atob(b64)
  const out = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i)
  return out
}

export function createTauriApi(): BillingsApi {
  return {
    appOpenDataDir: () => call("app_open_data_dir"),
    settingsGet: () => call("settings_get"),
    settingsSave: (settings) => call("settings_save", { settings }),
    settingsSetLogo: (path) => call("settings_set_logo", { path }),
    pickLogoFile: async () => {
      const path = await open({ multiple: false, filters: [{ name: "Logo", extensions: ["png", "jpg", "jpeg", "svg"] }] })
      return typeof path === "string" ? path : null
    },
    sequenceGet: () => call("sequence_get"),
    sequenceSetNext: (next) => call("sequence_set_next", { next }),
    customersList: (query) => call("customers_list", { query: query ?? null }),
    customersGet: (id) => call("customers_get", { id }),
    customersCreate: (input) => call("customers_create", { input }),
    customersUpdate: (id, input) => call("customers_update", { id, input }),
    customersDelete: (id) => call("customers_delete", { id }),
    invoicesList: (status) => call("invoices_list", { status: status ?? null }),
    invoicesGet: (id) => call("invoices_get", { id }),
    invoicesCreateDraft: (customerId) => call("invoices_create_draft", { customerId }),
    invoicesUpdateDraft: (id, input) => call("invoices_update_draft", { id, input }),
    invoicesDeleteDraft: (id) => call("invoices_delete_draft", { id }),
    invoicesDuplicate: (id) => call("invoices_duplicate", { id }),
    invoicesPreviewPdf: async (id) => fromBase64(await call<string>("invoices_preview_pdf", { id })),
    invoicesIssueCheck: (id) => call("invoices_issue_check", { id }),
    invoicesIssue: (id) => call("invoices_issue", { id }),
    invoicesMarkPaid: (id, paidOn) => call("invoices_mark_paid", { id, paidOn }),
    invoicesMarkUnpaid: (id) => call("invoices_mark_unpaid", { id }),
    invoicesCancel: (id) => call("invoices_cancel", { id }),
    invoicesOpenPdf: (id) => call("invoices_open_pdf", { id }),
  }
}
