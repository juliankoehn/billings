<script lang="ts">
  import type { InvoiceStatus } from "../lib/api/generated/InvoiceStatus"

  interface Props {
    status: InvoiceStatus
    overdue?: boolean
  }

  const { status, overdue = false }: Props = $props()
  const labels: Record<InvoiceStatus, string> = {
    draft: "Entwurf",
    issued: "Offen",
    paid: "Bezahlt",
    cancelled: "Storniert",
  }
  const label = $derived(status === "issued" && overdue ? "Überfällig" : labels[status])
</script>

<span class="badge" data-status={status === "issued" && overdue ? "overdue" : status}>{label}</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.85rem;
    font-weight: 600;
  }
  .badge::before {
    content: "";
    width: 0.5rem;
    height: 0.5rem;
    border: 1.5px solid currentColor;
  }
  [data-status="draft"] {
    color: var(--quiet);
  }
  [data-status="draft"]::before {
    border-style: dashed;
  }
  [data-status="issued"]::before {
    background: var(--band);
    border-color: var(--ink);
  }
  [data-status="paid"]::before {
    background: var(--ink);
  }
  [data-status="overdue"] {
    color: var(--alert);
  }
  [data-status="overdue"]::before {
    background: var(--alert);
  }
  [data-status="cancelled"] {
    color: var(--quiet);
  }
  [data-status="cancelled"]::before {
    border-color: var(--quiet);
    background: linear-gradient(to top right, transparent 45%, var(--quiet) 45% 55%, transparent 55%);
  }
</style>
