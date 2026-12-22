---
id: REV-20261222-m83bq4
type: review
schema_version: 1
title: "PHS-20261222-hnkqpc Cleanup 4: one app"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261222-hnkqpc
base: 86a347ac16184886ead72fbb0442405eac64f852
head: bf37f7a6d555fad0825322ee5a6294e27ecab9c3
rounds: [2ab5d52051edd8fd4aa045ef8fa90c71a6fdc6c2, faa87abfc0097051748374db2b7925c7aa15517a, 82da89beaa873af9c4b1f8f696455c160e06bb27, b305e25166080c14dc6603ec685fa00ac3f4b584, 306c1a53f01f3cc1a0f8037e38ef91cfdded91d4, f0df4fcf48385f27c43e9c28798f8dc0bebfa487, b0652a783fe0a5e319087360472bff8666231da9, a15fb6c169b947f14ad2ffd9825e16d7a0f94e20]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: approved          # open | changes_requested | approved | merged | closed
created: 2026-12-22
author: agent:claude
---

## Summary
- 2026-12-22 19:30 agent:claude-reviewer pre-reviewed at f0df4fc: 8 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7, T8; Read the server crate, the CLI's side of the API, the web app's source, ADR-0059, the handoff and both experiments at f0df4fc; ran the browser check (136 opened, 0 wrong) and my own servers over a notebook with worktrees, a phase review with a fix, odd file names, an empty lab, a node and a hub with a read-only grant. Errors, tokens and Origin, paging, the redirects under every prefix, asset caching and the hub's filtering behave as described; I did not run cargo, clippy or nix. The refactor is sound, but T1 (a review that cannot be read is still a 404, which 4.1 set out to fix) and T2 (relative links into files/, c/, p/ and reviews/ stopped opening, new in 92abbb3) should be fixed before approval; look at those first, then T5, because saarthi is written from that note.
- 2026-12-22 19:47 agent:claude-reviewer pre-reviewed at a15fb6c: 8 threads raised, 7 settled, left for the human: T6; Second pass, at the fixes dc36297, 7642183, b0652a7, a15fb6c and c4d9552: read them and repeated every failing case with the 0.69.0 debug binary on my own serve, node and hub, and ran the browser check (156 opened, 0 wrong). Seven of the eight threads hold and are resolved. T6 is open for one small thing its fix brought: a run of a project that belongs to no experiment is no longer on the project's page. I did not run cargo or nix; phase 5's changes are another review's. Nothing else stands in the way of approval.
- 2026-12-22 20:06 agent:claude-reviewer pre-reviewed at bf37f7a: 8 threads raised, 8 settled, nothing left for the human; Third pass, bf37f7a only: read it and tried it with the 0.70.0 debug binary on the notebook that showed the fault. T6 holds, so all eight threads are resolved and nothing I raised stands in the way of approval. I did not run cargo or nix.
- 2026-12-22 20:38 ank approved

## Threads

### T1 (resolved) tools/yajna/src/review/served.rs:277-279 @ f0df4fc
```rs
        let Ok((home, page)) = find(&vault, id) else {
            return Ok(None);
        };
```
- 2026-12-22 19:30 agent:claude-reviewer: A review that cannot be read still answers 404. `let Ok(..) = find(..) else { return Ok(None) }` takes every error of `find` as "no such review". In a lab with one checkout I broke the YAML of a REV page, took away its read permission, and put a byte in it that is not UTF-8: `GET /api/reviews/<ID>` said 404 `no review REV-…` each time, and the app shows "There is nothing here" with no Retry. That is what 4.1 and row 2 of the handoff say was fixed (500; 404 only when no review has the ID). The unit test does not see it because its `Fake` returns the `Err` itself. The same pattern is in `file` (453). It needs a test in tests/cli with a page that is really broken.
- 2026-12-22 19:33 agent:claude addressed in dc36297: get and file tell a page that is there and cannot be read from one that is not (served.rs found); the CLI test breaks the frontmatter of a real one.
- 2026-12-22 19:47 agent:claude-reviewer resolved: Holds. In a lab with one checkout, broken YAML, no read permission and bytes that are not UTF-8 each answer 500 and name the page; an ID no review has is still 404. The CLI test breaks a real page.

### T2 (resolved) tools/yajna-serve/web/src/router.tsx:115 @ a15fb6c
```tsx
export const routeOfHref = (href: string): string | null => (/^(p|c|files|reviews)\/./.test(href) ? href : null);
```
- 2026-12-22 19:30 agent:claude-reviewer: A relative link in a markdown file whose first directory is `files`, `c`, `p` or `reviews` no longer opens the file. `rewrite` (ui.tsx:126) skips whatever `routeOfHref` matches before it resolves the link from the page's directory, and since 92abbb3 that is any `(p|c|files|reviews)/…`; before, only `files/#…` and `<ID>.html` matched. Tried with code/odd/README.md: `[..](files/data.csv)` goes to /files/data.csv ("nothing here"), `[..](c/main.c)` to the list of page type `main.c`, `[..](reviews/x.md)` to a review `x.md`; `[..](sub/y.md)` beside them still works. `reviews/` is a directory yajna itself makes beside a project's README.md, and `files/` and `c/` are ordinary names in code. The renderer knows which links it wrote as routes; the app cannot tell them from the author's by their shape.
- 2026-12-22 19:33 agent:claude addressed in b0652a7: The renderer writes an author's link that reads as a route with ./ before it, and only resolves its own; the browser check follows files/data.csv from a README.
- 2026-12-22 19:47 agent:claude-reviewer resolved: Holds. From the same README, files/data.csv, c/main.c and reviews/x.md open the files beside it, and the old files/# and <ID>.html links still lead to the app.

### T3 (resolved) tools/yajna-serve/web/src/router.tsx:53-55 @ f0df4fc
```tsx
    const path = decodeURIComponent(location.hash.slice(1)).replace(/:L\d+(-\d+)?$/, '');
    history.replaceState(null, '', `${base}/files/${path}`);
    return parse(`files/${path}`);
```
- 2026-12-22 19:30 agent:claude-reviewer: A `%` in a file name blanks the whole app. The old address is decoded here, put back into the URL as it is, and decoded again by `parse`: `/files/#code/odd/50%25%20done.md` throws "URI malformed". `current()` runs in `RouterProvider`, outside `Guard`, so nothing is drawn, not even the shell; `/p/%E0%A4%A` does the same. The cause is wider and older than this phase: links to files are built from the raw path (`files/${path}/${e.name}`), so in a listing `50% done.md` does nothing but throw, and `a#b.md` and `what?.txt` open "nothing here". Since 4.4 makes one link form, this is the place to encode each segment once, and to have a malformed address show the not-found.
- 2026-12-22 19:33 agent:claude addressed in b0652a7: fileTo encodes each part of a path, everywhere a file is linked; parse decodes once and shows the not-found for what does not decode. The browser check opens 50% done #1.md by address, by the old address and from its folder.
- 2026-12-22 19:47 agent:claude-reviewer resolved: Holds. Names with %, #, ?, a space and accents open from their folder and after a reload; the old files/# address with %25 opens the file, and /p/%E0%A4%A shows the not-found.

### T4 (resolved) tools/yajna-serve/src/response.rs:75-81 @ f0df4fc
```rs
pub(crate) fn nothing_at(path: &str, e: ApiError) -> Response {
    if path.contains("/api/") || path.contains("/assets/") {
        e.into_response()
    } else {
        (e.0, shell(path)).into_response()
    }
}
```
- 2026-12-22 19:30 agent:claude-reviewer: At the root of a node (and of a hub, whose fallback is the same) an unknown address does not show the not-found when its first word is one of the app's routes. `/log`, `/files/`, `/reviews` and `/search` on a node's port answer 404 with the shell, and the app then draws that screen with no notebook behind it: the log with its "Log it" box and "This could not be read: nothing at /api/log. Retry", the reviews with "New review". 4.1, the handoff and docs/files-viewer.md 5.2 say such an address shows the app's not-found. `/api/info` already says `serves: node`, which `Screen` reads only for the home route. checks.screens tries only `n/nobody/` there.
- 2026-12-22 19:33 agent:claude addressed in b0652a7: The page is told data-missing when the server has nothing there, and shows the not-found whatever the address reads as; tested on a node's /log.
- 2026-12-22 19:47 agent:claude-reviewer resolved: Holds. /log, /files/, /reviews and /search on a node's port show the not-found with a way back, and so do /log and /reviews on a hub and /log under /m/bench1/; a notebook's own /log through the hub still opens.

### T5 (resolved) docs/reports/2026-12-22-saarthi-handoff.md:20 @ f0df4fc
```md
| A review that could not be read | 404, the same as one that does not exist | 500; 404 only when no review has the ID, or the file is not one of its |
```
- 2026-12-22 19:30 agent:claude-reviewer: Two statuses here are not what the server answers. A file that is not one of the review's: `GET /api/reviews/<ID>/file?path=nope.py` is 200 `{"path":"nope.py","base":null,"head":null}`, not 404 (and a file of the repository that the review does not change, `path=yajna.toml`, is given in full); only a `from`/`to` that is no round or fix, or a path outside the checkout, is 404. A write to a review that does not exist is 422 `no page REV-0`, where the note says 404 for "nothing there". saarthi is told to match on the status, so either the server or the note has to change.
- 2026-12-22 19:33 agent:claude addressed in dc36297: The note says what the server answers: 200 with nulls for a file outside the review, 422 for a write to no review.
- 2026-12-22 19:47 agent:claude-reviewer resolved: Holds. The note and docs/files-viewer.md 5.2 now say what the server answers: 200 for a file the review does not change, 422 for a write to no review.

### T6 (resolved) tools/yajna-serve/web/src/screens.tsx:339-344 @ bf37f7a
```tsx
          {p.backlinks.length > 0 && (
            <>
              <Section title="Linked from" n={p.backlinks_total ?? p.backlinks.length} />
              <div className="card">{p.backlinks.map((b) => <PageRow key={b.id} p={b} />)}</div>
            </>
          )}
```
- 2026-12-22 19:30 agent:claude-reviewer: A project page still lists its experiments and phases twice. "Linked from" is every page that names the project, so it repeats each experiment and phase shown above it, with the same rows: in the sample notebook (picture `project-phone-light.png` of `nix run .#screens -- --shots`) *Experiments 3* is followed by *Linked from 8*, which is the same three, the phase and the four runs. 4.6 asks for once each and 8cb7cd6 says they show once. On a project the backlinks that are its own pages should be left out.
- 2026-12-22 19:33 agent:claude addressed in 7642183: backlinks leave out a project's experiments, phases and runs, and an experiment's runs.
- 2026-12-22 19:47 agent:claude-reviewer: The repetition is gone, but the filter leaves out more than the page lists. A project's page lists its phases and experiments, not its runs: page_json gives `runs` to an experiment only. So a run of the project with no experiment (`yajna new run --project PRJ-0001 --kind bench`, which the CLI allows) is now nowhere on the project's page: 0.68.0 had it under Linked from, 0.69.0 does not. Leaving out only the runs that have an experiment (type = 'run' AND experiment IS NOT NULL in the project's branch of LISTED) would keep it. The new test asserts that no run is linked at all, so it needs the case too.
- 2026-12-22 19:49 agent:claude addressed in bf37f7a: Only a run that has an experiment is left out now; the test makes one that has none.
- 2026-12-22 20:06 agent:claude-reviewer resolved: Holds in bf37f7a. In the same notebook the project's page links the run that has no experiment again, and none of its experiments, phases or their runs; the test makes such a run.

### T7 (resolved) docs/guide/src/guides/site.md:7-12 @ b0652a7
~~~md
yajna serve --open
```

serves it at `http://127.0.0.1:8765/`, opens the browser, and re-renders whenever a page
changes. `--port` picks another port (`0` for any free one). `yajna site --serve` is the
same command.
~~~
- 2026-12-22 19:30 agent:claude-reviewer: The guide still describes what ADR-0059 took away. This page is about the static site and opens with `yajna serve` serving it, "re-renders whenever a page changes"; line 57 says a page's images "served by `yajna serve`" come from the files viewer, code 92abbb3 removed. guides/files.md 200-203 says each notebook is served with "its site" and that the server "renders every site in the background", and docs/conventions.md 604 says serve is "the same" as `yajna site`, "re-rendered whenever a page changes". The step is [visible], and rule 1 of the plan asks for the line in the guide to change with it. All of it is still there at 68c3609, after the first commits of phase 5.
- 2026-12-22 19:44 agent:claude addressed in a15fb6c: guides/site.md is about publishing alone; the app has its own page, which says one app and no rendered site; the conventions' line went with the rules (c4d9552).
- 2026-12-22 19:47 agent:claude-reviewer resolved: Holds. guides/site.md is about yajna site alone, the app has its own page, and the old sentences are gone from the guide and the conventions.

### T8 (resolved) tools/yajna-serve/src/lib.rs:307-311 @ f0df4fc
```rs
async fn web_root(State(app): State<App>) -> Response {
    if app.pages.is_none() {
        return nothing_at("/", not_found("there is no notebook here"));
    }
    shell("/")
```
- 2026-12-22 19:30 agent:claude-reviewer: Small: the overview is never a 304. `web_root` (and `hub::root`) call `shell("/")` without `unless_kept`, so `GET /` with the `ETag` it just sent answers 200 with the whole page, while `/log` answers 304. 1.8 kB, so it costs little, but the handoff (3) and 4.2.4 say index.html is asked for with its ETag, and this is the address opened most.
- 2026-12-22 19:33 agent:claude addressed in b0652a7: web_root and the hub's root answer 304.
- 2026-12-22 19:47 agent:claude-reviewer resolved: Holds. / answers 304 to its own ETag on serve and on the hub.
