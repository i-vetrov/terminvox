<script lang="ts">
  // Web preview pane: the page itself is a separate system web view that the app lays over `body`
  // (see src-tauri/src/preview.rs for what a page in it can and cannot do). This file is the frame around it.
  import { onDestroy, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { preview } from "./store.svelte";

  // covered: a dialog is open. The web view is a native layer above the whole page, so it must step aside.
  let { onClose, covered }: { onClose: () => void; covered: boolean } = $props();

  const PHONE = { w: 390, h: 844 };
  let body = $state<HTMLDivElement>();
  let mobile = $state(false);
  let current = $state(""); // where the page really is, after redirects and clicks
  let loading = $state(false);
  let error = $state("");

  const host = $derived.by(() => {
    try {
      return new URL(current).host;
    } catch {
      return "";
    }
  });

  function rect() {
    const r = body!.getBoundingClientRect();
    const w = mobile ? Math.min(PHONE.w, r.width) : r.width;
    const h = mobile ? Math.min(PHONE.h, r.height) : r.height;
    return { x: r.left + (r.width - w) / 2, y: r.top, w, h };
  }
  const place = () => body && invoke("preview_place", { rect: rect(), visible: !covered }).catch(() => {});

  function open(url: string) {
    current = url;
    loading = true;
    error = "";
    invoke("preview_open", { url, rect: rect(), mobile })
      .then(place) // the pane may have moved while the web view was being made
      .catch((e) => ((error = String(e)), (loading = false)));
  }

  // a link was ⌘⇧-clicked (again): show it
  $effect(() => {
    preview.n;
    const url = preview.url;
    if (body && url) untrack(() => open(url));
  });

  $effect(() => {
    covered;
    untrack(place);
  });

  $effect(() => {
    if (!body) return;
    const ro = new ResizeObserver(place);
    ro.observe(body);
    ro.observe(document.body); // the pane can move without changing size
    return () => ro.disconnect();
  });

  const page = listen<[string, string, boolean]>("preview-page", ({ payload: [, url, finished] }) => {
    current = url;
    loading = !finished;
  });
  onDestroy(() => {
    page.then((off) => off());
    invoke("preview_close").catch(() => {});
  });

  function toggleMobile() {
    mobile = !mobile;
    open(current || preview.url!); // a phone needs its own user agent, which is fixed when the web view is made
  }
</script>

<aside class="preview" aria-label="Web preview">
  <header>
    <b>Preview</b>
    <span class="host" title={current}>{host}</span>
    <span class="grow"></span>
    <button title="Phone-sized view" aria-label="Phone-sized view" aria-pressed={mobile} class:on={mobile} onclick={toggleMobile}>
      <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
        <rect x="4.5" y="1.5" width="7" height="13" rx="1.5" /><path d="M7.3 12.3h1.4" />
      </svg>
    </button>
    <button title="Open in your browser" aria-label="Open in your browser" onclick={() => openUrl(current).catch(() => {})}>
      <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
        <path d="M9 2.5h4.5V7M13.3 2.7 7.5 8.5M11.5 9.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3" />
      </svg>
    </button>
    <button title="Reload" aria-label="Reload" class:loading onclick={() => invoke("preview_reload").catch(() => {})}>
      <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
        <path d="M13.5 8a5.5 5.5 0 1 1-1.7-4M13.7 2v2.3h-2.3" />
      </svg>
    </button>
    <button title="Close" aria-label="Close preview" onclick={onClose}>✕</button>
  </header>
  <div class="body" bind:this={body}>
    {#if error}<p class="note">{error}</p>{/if}
  </div>
</aside>

<style>
  /* same frame as the changes pane (Diff.svelte) */
  .preview {
    flex: 1.2;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    color: var(--fg);
    border-left: 1px solid var(--border);
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 24px;
    flex-shrink: 0;
    padding: 0 4px 0 10px;
    font-size: 12px;
    white-space: nowrap;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }
  .host {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--muted);
  }
  .grow {
    flex: 1;
  }
  header button {
    display: grid;
    place-items: center;
    height: 20px;
    background: none;
    border: none;
    color: var(--muted);
    font-size: 12px;
    border-radius: 3px;
    padding: 2px 5px;
    cursor: pointer;
  }
  header button:hover,
  header button.on {
    background: var(--hover);
    color: var(--fg);
  }
  header button.loading {
    opacity: 0.4;
  }
  .body {
    flex: 1;
    min-height: 0;
  }
  .note {
    margin: 0;
    padding: 14px;
    color: var(--muted);
    font-size: 12px;
  }
</style>
