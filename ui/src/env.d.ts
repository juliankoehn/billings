// svelte-check 4.7.9 does not resolve .svelte imports from .ts files in this setup.
declare module "*.svelte" {
  import type { Component } from "svelte"
  const component: Component<any>
  export default component
}
