<script lang="ts">
  // File preview pane, read-only: source code with syntax colors, Markdown also as a formatted page, pictures.
  // The file's content is untrusted and this page can run every app command, so nothing from it may become
  // markup: highlight.js escapes its input, markdown-it runs with html off (raw HTML shows as text), and a
  // picture (SVG included) is only ever shown in an <img>, where its scripts do not run.
  import MarkdownIt from "markdown-it";
  import hljs from "highlight.js/lib/common";
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { app, openFile, readImage, extOf, type FileView } from "./store.svelte";

  let { file, onClose }: { file: FileView; onClose: () => void } = $props();

  const ALIAS: Record<string, string> = { svelte: "xml", vue: "xml", mdx: "markdown", jsonc: "json", zsh: "bash", dockerfile: "bash", mjs: "javascript", cjs: "javascript", mts: "typescript", cts: "typescript" };
  function paint(text: string, lang: string): string {
    const l = ALIAS[lang] ?? lang;
    return hljs.getLanguage(l) ? hljs.highlight(text, { language: l, ignoreIllegals: true }).value : md.utils.escapeHtml(text);
  }
  const md = new MarkdownIt({ html: false, linkify: true, highlight: (text, lang) => paint(text, lang.toLowerCase()) });
  // Pictures in a Markdown page: the ones on this machine are shown (loaded below, next to the file).
  // One on a server stays a link you click: loading it by itself would tell that server whatever the
  // address carries, and an agent that was tricked can write a secret into such an address.
  md.renderer.rules.image = (tokens, i) => {
    const { escapeHtml } = md.utils;
    const src = String(tokens[i].attrGet("src") ?? "");
    const alt = escapeHtml(tokens[i].content);
    return /^([a-z][\w+.-]+:|\/\/)/i.test(src) ? `<a href="${escapeHtml(src)}">${alt || escapeHtml(src)}</a>` : `<img data-src="${escapeHtml(src)}" alt="${alt}">`;
  };

  let raw = $state(false);
  let scroll = $state<HTMLDivElement>();
  let size = $state(""); // a picture's width × height
  let mark = $state<{ top: number; height: number } | null>(null); // the line you asked for

  const name = $derived(file.path.split(/[\\/]/).pop() ?? "");
  const dir = $derived(file.path.replace(/[\\/][^\\/]*$/, "") || "/"); // links and pictures in a page are relative to it
  const ext = $derived(extOf(name) || name.toLowerCase()); // Makefile, Dockerfile: the name is the type
  const isMd = $derived(["md", "markdown", "mdx"].includes(ext));
  const isSvg = $derived(ext === "svg" && file.text != null);
  const formatted = $derived(isMd && !raw);
  const html = $derived(file.text == null ? "" : formatted ? md.render(file.text) : paint(file.text, ext));
  const numbers = $derived(Array.from({ length: (file.text ?? "").replace(/\n$/, "").split("\n").length }, (_, i) => i + 1).join("\n"));

  // an SVG arrives as text; drawing it needs an address
  let drawn = $state<string | null>(null);
  $effect(() => {
    if (!isSvg) return void (drawn = null);
    const url = (drawn = URL.createObjectURL(new Blob([file.text!], { type: "image/svg+xml" })));
    return () => URL.revokeObjectURL(url);
  });
  $effect(() => {
    const url = file.image;
    return () => void (url && URL.revokeObjectURL(url));
  });
  const picture = $derived(raw ? null : (file.image ?? drawn));

  // another file: a path with a line number (src/a.ts:12) shows the source at that line, the rest starts at the top
  $effect(() => {
    file;
    raw = file.line != null;
    size = "";
  });
  $effect(() => {
    html;
    raw;
    const code = scroll?.querySelector<HTMLElement>(".code");
    const height = code ? parseFloat(getComputedStyle(code).lineHeight) : 0;
    mark = height && file.line ? { top: 8 + (file.line - 1) * height, height } : null; // 8: the padding above line 1
    scroll?.scrollTo(0, mark ? mark.top - scroll.clientHeight / 3 : 0);
  });

  // pictures of a formatted page that sit next to the file
  $effect(() => {
    html;
    const made: string[] = [];
    let gone = false;
    for (const img of scroll?.querySelectorAll<HTMLImageElement>("img[data-src]") ?? [])
      readImage(dir, decodeURI(img.dataset.src!)).then((url) => (gone ? URL.revokeObjectURL(url) : (made.push(url), (img.src = url))), () => {});
    return () => ((gone = true), made.forEach((url) => URL.revokeObjectURL(url)));
  });

  const slug = (s: string) => s.trim().toLowerCase().replace(/[^\p{L}\p{N} _-]/gu, "").replace(/ /g, "-"); // a heading's anchor, as GitHub makes it
  // a link in a formatted page must never navigate the app itself
  function click(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute("href") ?? "";
    if (/^(https?|mailto):/i.test(href)) return void openUrl(href).catch(() => {});
    if (/^([a-z][\w+.-]+:|\/\/)/i.test(href)) return; // some other scheme: leave it alone
    const [target, anchor = ""] = href.split("#").map((part) => decodeURIComponent(part));
    if (!target) return void [...(scroll?.querySelectorAll("h1,h2,h3,h4,h5,h6") ?? [])].find((h) => slug(h.textContent ?? "") === anchor.toLowerCase())?.scrollIntoView();
    // another file of the project: read it here, or show it in the file manager when it is not something to read
    const path = target.replace(/\?.*$/, "");
    openFile(dir, path).catch(() => invoke("reveal_path", { cwd: dir, path }).catch(() => {}));
  }
</script>

<aside class="fileview" aria-label="File preview">
  <header>
    <b title={file.path}>{name}</b>
    {#if size}<span class="size">{size}</span>{/if}
    <span class="grow"></span>
    {#if isMd || isSvg}
      <button aria-pressed={raw} class:on={raw} title={raw ? (isSvg ? "Show the picture" : "Show the formatted page") : "Show the source"} onclick={() => (raw = !raw)}>Raw</button>
    {/if}
    <button title="Show in the file manager" aria-label="Show in the file manager" onclick={() => invoke("reveal_path", { cwd: file.cwd, path: file.path }).catch(() => {})}>
      <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
        <path d="M1.5 4.5v8a1 1 0 0 0 1 1h11a1 1 0 0 0 1-1v-6a1 1 0 0 0-1-1H8L6.5 3.5h-4a1 1 0 0 0-1 1Z" />
      </svg>
    </button>
    <button title="Close" aria-label="Close file preview" onclick={onClose}>✕</button>
  </header>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scroll" bind:this={scroll} onclick={click}>
    {#if picture}
      <div class="picture">
        <img src={picture} alt={name} onload={({ currentTarget: i }) => (size = `${(i as HTMLImageElement).naturalWidth} × ${(i as HTMLImageElement).naturalHeight}`)} onerror={() => (size = "cannot be shown")} />
      </div>
    {:else if formatted}
      <div class="md">{@html html}</div>
    {:else if file.text != null}
      <div class="code" style:font-family={app.settings.fontFamily} style:font-size="{Math.max(10, app.settings.fontSize - 1)}px">
        {#if mark}<div class="mark" style:top="{mark.top}px" style:height="{mark.height}px"></div>{/if}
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
    position: relative;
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
  .src {
    position: relative;
  }
  .mark {
    position: absolute;
    left: 0;
    right: 0;
    background: var(--selected);
  }
  .size {
    color: var(--muted);
  }
  .picture {
    display: grid;
    place-items: center;
    min-height: 100%;
    padding: 16px;
    box-sizing: border-box;
  }
  .picture img {
    max-width: 100%;
    /* a checkerboard, so transparent parts and white-on-transparent pictures can be told apart */
    background: repeating-conic-gradient(var(--panel) 0 25%, var(--bg) 0 50%) 0 0 / 16px 16px;
  }
  .no {
    z-index: 1;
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
  .md :global(img) {
    max-width: 100%;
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
