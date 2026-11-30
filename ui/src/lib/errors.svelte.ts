import { ApiError, toApiError } from "./api/client"
import { toast } from "./toast"

export function createErrors() {
  let issues = $state<Record<string, string>>({})
  return {
    for(field: string): string | undefined {
      return issues[field]
    },
    get any() {
      return Object.keys(issues).length > 0
    },
    get all() {
      return Object.entries(issues).map(([field, message]) => ({ field, message }))
    },
    clear() {
      issues = {}
    },
    take(e: unknown): ApiError {
      const err = toApiError(e)
      issues = Object.fromEntries(err.issues.map((i) => [i.field, i.message]))
      if (!err.issues.length) toast(err.message, { description: `Fehler (${err.code})` })
      return err
    },
  }
}
