# ADR-0059: A page has one address on a server, the app's; the classic pages are what `yajna site` writes

Status: accepted
Date: 2026-12-22
Decided by ank on 2026-12-22 (the cleanup plan's D4)
Supersedes in part: ADR-0041 (the classic pages beside the app), ADR-0054 (a classic page rendered when it
is asked for)

## Context
`yajna serve` and the node answered a page twice: the web app at `/p/<ID>`, and the page the static site has
at `/<ID>.html`, with another navigation, other chips and a stylesheet copied by hand. The renderer wrote
links in the static form (`EXP-….html`, `files/#root/path`) and the app translated them on a click, so a link
opened in a new tab left the app. Every link was written in one form, stripped in four places and read back
in three (audit D2). saarthi, which shows the app in a web view, links to no `.html` page.

## Decision
1. **On a server a page is the app's.** `/<ID>.html`, `/ref-<key>.html`, `/index.html`, `/log.html` and
   `/tasks.html` redirect to the app's routes, permanently and relative to where they were asked for.
2. **The renderer is told who it renders for.** For the app a link is an app route (`p/<ID>`,
   `files/<root>/<path>`); for a static site and a snapshot it is `<ID>.html`. A link written by hand in the
   old form, in a page's text, is rewritten for the app; an address with `#root/path` is read by it.
3. **`yajna site` and `yajna export` are unchanged**: files, one a page, for publishing and for an ELN.
4. **One palette**, `tools/yajna-serve/web/src/tokens.css`: the app imports it, the static site embeds it, the
   guide's theme names mdBook's variables from it. What a status means as a colour is one table there.

Not chosen: keeping both and making them agree (two interfaces to keep, for no reader); redirecting the app to
the classic pages (it reads, writes and follows changes; they do not).

## Consequences
- The server renders no page and keeps none, and knows nothing of a site directory. `yajna serve --out` has no
  effect; it is accepted and says so. `Config::site` and `site_page` are gone from the crate.
- `html` in the API's answers holds app routes. A client that showed it elsewhere has to resolve them against
  the notebook's address.
- A link to a page opens the app from any tab.
