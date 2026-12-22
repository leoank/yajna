# Publishing a static site

`yajna site` writes the whole notebook as plain HTML, to put on any static host or to hand to someone. To look at your
own notebook, use [the web app](web-app.md): it is live, and it searches.

```console
$ yajna site --out site/
site/: 6 pages
```

Without `--out` it goes to the cache, beside the index. Like the index it is made from the pages, and is not committed.

## What is on it

It has the app's colours, light or dark as the reader's system is, works on a phone and needs no JavaScript.

- **The front page**: the projects, with their experiment counts, and a list of every other type of page.
- **A page each**, with its fields, its text, `[[links]]` and `@citations` as links, the pages that link to it, and the log
  lines that name it. A project's has its experiments and a drawing of the **experiment tree**: themes as rows,
  outcome as colour, `influenced_by` as dotted edges, a conclusion nobody has approved yet drawn faded with a dashed ring.
  An experiment's has its runs with their metrics.
- **The log** and **the open tasks**.
- **Images and videos** a page shows from beside it are copied along. A path that leaves the repository is left as written.
  Mermaid diagrams are shown as their source.

## Before you publish

A notebook is usually private. The site is all of it: every page, every log line. Publish only what you mean to share.

When you do, set `[sync] site_url` in [`yajna.toml`](../reference/config.md#sync), so that [Google Docs](docs-and-sync.md) link
to its pages.
