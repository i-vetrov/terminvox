<script lang="ts">
  // File preview pane: a text file read-only, with syntax colors; Markdown also as a formatted page.
  // The file's content is untrusted and this page can run every app command, so nothing from it may become
  // markup: highlight.js escapes its input, and markdown-it runs with html off (raw HTML shows as text)
  // and without images (no requests to other servers just because a file was opened).
  import MarkdownIt from "markdown-it";
  import hljs from "highlight.js/lib/common";
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { app } from "./store.svelte";

  let { file, onClose }: { file: { path: string; text: string }; onClose: () => void } = $props();

  const ALIAS: Record<string, string> = { svelte: "xml", vue: "xml", mdx: "markdown", jsonc: "json", zsh: "bash", dockerfile: "bash", mjs: "javascript", cjs: "javascript", mts: "typescript", cts: "typescript" };
  // ponytail: files over 300 KB are shown without colors (highlighting them blocks the page for too long)
  function paint(text: string, lang: string): string {
    const l = ALIAS[lang] ?? lang;
    return text.length < 300_000 && hljs.getLanguage(l) ? hljs.highlight(text, { language: l, ignoreIllegals: true }).value : md.utils.escapeHtml(text);
  }
  const md = new MarkdownIt({ html: false, linkify: true, highlight: (text, lang) => paint(text, lang.toLowerCase()) }).disable("image");

  let raw = $state(false);
  let scroll = $state<HTMLDivElement>();
  // another file, or the other view of this one: start at the top
  $effect(() => {
    file.path, raw;
    scroll?.scrollTo(0, 0);
  });
  const name = $derived(file.path.split(/[\\/]/).pop() ?? "");
  const ext = $derived((name.includes(".") ? name.split(".").pop()! : name).toLowerCase()); // Makefile, Dockerfile: the name is the type
  const isMd = $derived(["md", "markdown", "mdx"].includes(ext));
  const formatted = $derived(isMd && !raw);
  const html = $derived(formatted ? md.render(file.text) : paint(file.text, ext));
  const numbers = $derived(Array.from({ length: file.text.replace(/\n$/, "").split("\n").length }, (_, i) => i + 1).join("\n"));

  // a link in a formatted page must never navigate the app itself: web links go to the browser, the rest do nothing
  function click(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute("href") ?? "";
    if (/^https?:/i.test(href)) openUrl(href).catch(() => {});
  }
</script>

<aside class="fileview" aria-label="File preview">
  <header>
    <b title={file.path}>{name}</b>
    <span class="grow"></span>
    {#if isMd}
      <button aria-pressed={raw} class:on={raw} title={raw ? "Show the formatted page" : "Show the Markdown source"} onclick={() => (raw = !raw)}>Raw</button>
    {/if}
    <button title="Show in the file manager" aria-label="Show in the file manager" onclick={() => invoke("reveal_path", { cwd: "/", path: file.path }).catch(() => {})}>
      <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
        <path d="M1.5 4.5v8a1 1 0 0 0 1 1h11a1 1 0 0 0 1-1v-6a1 1 0 0 0-1-1H8L6.5 3.5h-4a1 1 0 0 0-1 1Z" />
      </svg>
    </button>
    <button title="Close" aria-label="Close file preview" onclick={onClose}>✕</button>
  </header>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scroll" bind:this={scroll} onclick={click}>
    {#if formatted}
      <div class="md">{@html html}</div>
    {:else}
      <div class="code" style:font-family={app.settings.fontFamily} style:font-size="{Math.max(10, app.settings.fontSize - 1)}px">
        <pre class="no" aria-hidden="true">{numbers}</pre>
        <pre class="src">{@html html}</pre>
      </div>
    {/if}
  </div>
</aside>

<style>
  /* same frame as the changes pane (Diff.svelte) */
  .fileview {
    --kw: #cf8e6d;
    --str: #6aab73;
    --num: #2aacb8;
    --fn: #56a8f5;
    --type: #c77dbb;
    flex: 1.2;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    color: var(--fg);
    border-left: 1px solid var(--border);
  }
  :global(:root[data-mode="light"]) .fileview {
    --kw: #0033b3;
    --str: #067d17;
    --num: #1750eb;
    --fn: #00627a;
    --type: #871094;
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
  header b {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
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
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    user-select: text;
    -webkit-user-select: text;
  }
  .code {
    display: flex;
    min-width: max-content;
    min-height: 100%;
    line-height: 1.45;
  }
  pre {
    margin: 0;
    font: inherit;
    padding: 8px 12px;
  }
  .no {
    position: sticky;
    left: 0;
    text-align: right;
    color: var(--muted);
    background: var(--bg);
    border-right: 1px solid var(--border);
    user-select: none;
    -webkit-user-select: none;
  }

  .fileview :global(:is(.hljs-keyword, .hljs-literal, .hljs-built_in, .hljs-selector-tag, .hljs-meta, .hljs-name)) {
    color: var(--kw);
  }
  .fileview :global(:is(.hljs-string, .hljs-regexp, .hljs-addition, .hljs-attr, .hljs-symbol)) {
    color: var(--str);
  }
  .fileview :global(:is(.hljs-number, .hljs-bullet, .hljs-link)) {
    color: var(--num);
  }
  .fileview :global(:is(.hljs-title, .hljs-section, .hljs-selector-id, .hljs-selector-class)) {
    color: var(--fn);
  }
  .fileview :global(:is(.hljs-type, .hljs-attribute, .hljs-variable, .hljs-template-variable, .hljs-property)) {
    color: var(--type);
  }
  .fileview :global(:is(.hljs-comment, .hljs-quote, .hljs-deletion)) {
    color: var(--muted);
  }
  .fileview :global(.hljs-comment) {
    font-style: italic;
  }
  .fileview :global(.hljs-strong) {
    font-weight: 600;
  }
  .fileview :global(.hljs-emphasis) {
    font-style: italic;
  }

  .md {
    max-width: 78ch;
    padding: 16px 24px 40px;
    font-size: 14px;
    line-height: 1.6;
    overflow-wrap: break-word;
  }
  .md :global(:is(h1, h2, h3, h4)) {
    margin: 1.4em 0 0.5em;
    line-height: 1.25;
  }
  .md :global(:is(h1, h2)) {
    padding-bottom: 0.3em;
    border-bottom: 1px solid var(--border);
  }
  .md :global(h1) {
    font-size: 1.7em;
  }
  .md :global(h2) {
    font-size: 1.35em;
  }
  .md :global(h3) {
    font-size: 1.15em;
  }
  .md :global(:first-child) {
    margin-top: 0;
  }
  .md :global(a) {
    color: var(--accent);
  }
  .md :global(code) {
    font-size: 0.9em;
    padding: 0.1em 0.35em;
    border-radius: 4px;
    background: var(--panel);
  }
  .md :global(pre) {
    padding: 10px 12px;
    overflow-x: auto;
    border-radius: 6px;
    background: var(--panel);
    line-height: 1.45;
  }
  .md :global(pre code) {
    padding: 0;
    background: none;
  }
  .md :global(blockquote) {
    margin: 1em 0;
    padding-left: 1em;
    color: var(--muted);
    border-left: 3px solid var(--border);
  }
  .md :global(table) {
    display: block;
    overflow-x: auto;
    border-collapse: collapse;
  }
  .md :global(:is(th, td)) {
    padding: 4px 10px;
    border: 1px solid var(--border);
  }
  .md :global(hr) {
    border: none;
    border-top: 1px solid var(--border);
  }
  .md :global(:is(ul, ol)) {
    padding-left: 1.6em;
  }
</style>
