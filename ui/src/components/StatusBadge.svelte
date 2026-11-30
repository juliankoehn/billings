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
    display: inline-block;
    padding: 0.1rem 0.55rem;
    border-radius: 999px;
    font-size: 0.8rem;
    font-weight: 600;
    border: 1px solid currentColor;
  }
  [data-status="draft"] {
    color: var(--ui-muted-foreground);
  }
  [data-status="issued"] {
    color: light-dark(#1d4ed8, #93c5fd);
  }
  [data-status="paid"] {
    color: light-dark(#15803d, #86efac);
  }
  [data-status="overdue"] {
    color: light-dark(#b91c1c, #fca5a5);
  }
  [data-status="cancelled"] {
    color: var(--ui-muted-foreground);
    text-decoration: line-through;
  }
</style>
