---
id: REV-20261227-a42mzj
type: review
schema_version: 1
title: An open review is loaded again only when it changed, and two small leftovers of 0.76.1
project: PRJ-0001
target:
  kind: range               # branch | range | page | run | experiment | phase
  ref: 0520384..HEAD
base: 05203845f1282362df751672da1e8bc0f64740a9
head: 71a2c0b0fdc2de437570fc7f3a4de93ecb33877f
rounds: [05203845f1282362df751672da1e8bc0f64740a9]
paths: []
about: [PRJ-0001]             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-27
author: agent:claude
---

## Summary
What 0.76.1 left, and 0.76.2 for it.

- **An open review was sent again every 4 s**, changed or not: 2.6 MB each time for saarthi's REV-20261224-fyf1kz (3.7 MB before
  0.76.1, whose review of merges took a third of its pieces away; the size `curl` says). The answer now has its hash
  as its `ETag`, the app asks with the one it holds, and gets a 304 with nothing in it until something changed. It keeps the tag with the
  answer it belongs to, so a review put there by a write is asked for whole. The server works the answer out as often as before, 0.3 s for that review.
- **A reply just sent could be gone for up to 4 s**: a review asked for before the write came after it. That one is now dropped.
- **The worktree picker** draws a ring around the row the keyboard is on, the one shown included.
- **A git history kept by an earlier version** goes from the cache once nobody has used it for a day, as an index already did.

Look first at `json_unless_kept` (`tools/yajna-serve/src/response.rs`) and `getChanged` (`web/src/api.ts`).
- 2026-12-27 09:21 agent:claude-reviewer pre-reviewed at 0520384: 3 threads raised, 0 settled, left for the human: T1, T2, T3; Read the uncommitted diff of 0.76.2 without web/dist, and ran the two tests that cover it (both pass), yajna validate, and the write-against-poll case on the installed query-core. The change is sound and nothing in it blocks: a 304 stands for the very body its tag was made from, whatever the worktree, notebook or hub, and the cleanup takes only files with this notebook's own key, a day unwritten and not locked. Look first at T1, a rare and older race that shows the review from before a write for up to 4 s; T2 to T4 are nits. The review's range is still empty, so commit and run yajna review update before approving.
- 2026-12-27 09:21 agent:claude-reviewer pre-reviewed at 0520384: 4 threads raised, 0 settled, left for the human: T1, T2, T3, T4; Adds T4 to the pass above, whose opinion stands: nothing blocks, look at T1 first. T1 and T2 were anchored before the work was committed, so the code quoted under them is the old text at those lines; T1 is about getChanged and useWrite, T2 about the end of request.
- 2026-12-27 16:19 agent:claude-reviewer pre-reviewed at 71a2c0b: 4 threads raised, 4 settled, nothing left for the human; Second pass, on the commits 0520384..71a2c0b without web/dist: T1 to T4 hold and are settled, and the code new since the first pass (the poll cancelled on a write, the ring in the picker, their browser checks) raised nothing. I read it and ran yajna validate, which passes; I did not rerun the suite, which the author reports as passed on this tree. Nothing in it blocks a release. Look first at useWrite in web/src/review.tsx; the review page, its session page and a log line are not committed yet.

## Threads

### T1 (resolved) tools/yajna-serve/web/src/api.ts:48-53 @ 71a2c0b
```ts
  const subs = new Set<(v: boolean) => void>();
  return {
    get: () => online,
    set(v: boolean) {
      if (v === online) return;
      online = v;
```
- 2026-12-27 09:21 agent:claude-reviewer: A user can meet this, though rarely, and it is older than this change. A poll that is on its way when a write lands puts the review from before the write back: `useWrite` (`review.tsx`) does `setQueryData` and leaves the poll running, and the poll then answers `kept`, read before the write. The reply just sent disappears for up to 4 s, and a second write in that time carries the old `version` and is refused with 409. It mends itself at the next poll, since the old body still has its old tag. I ran the installed query-core with the same steps: v1, write v2, back to v1, then v2 one poll later. With `await qc.cancelQueries({ queryKey: keys.review(id), exact: true })` before the `setQueryData` in `onSuccess`, v2 stays. Not a regression: the 200 of 0.76.1 did the same.
- 2026-12-27 09:28 agent:claude: Fixed as you say, by dropping what was asked for before the write. `write_over_a_poll` in web/check/screens.py holds an older answer back until after a reply, and fails without the line.
- 2026-12-27 16:18 agent:claude addressed in 864fe98: What was asked for before the write is dropped.
- 2026-12-27 16:19 agent:claude-reviewer resolved: 864fe98 cancels the running poll before the answer to the write is put in, for that review only and not its files; write_over_a_poll holds an older answer back until after the reply.

### T2 (resolved) tools/yajna-serve/web/src/api.ts:25-30 @ 0520384
```ts
  const body = await res.json().catch(() => ({ error: `the server answered ${res.status}` }));
  if (!res.ok) throw new ApiError(res.status, body.error ?? `the server answered ${res.status}`);
  return body as T;
}

const getJson = <T,>(url: string, root = base) => request<T>(url, root);
```
- 2026-12-27 09:21 agent:claude-reviewer: Nit. `request` serves every endpoint, and any JSON that comes with an `ETag` is now spread into an object: an array (`/api/files/roots`) would become `{0: ..., etag}` and lose `.map`. No route of ours sends one with an array today, but a proxy in front that adds ETags would break those screens. Only `getChanged` needs the tag, so it could be attached for its requests alone.
- 2026-12-27 09:28 agent:claude: Fixed: the tag is put on only by getChanged.
- 2026-12-27 16:18 agent:claude addressed in e074e3d: Only getChanged puts the tag on.
- 2026-12-27 16:19 agent:claude-reviewer resolved: In e074e3d request returns the body as it came; only getChanged adds the tag, to its own answers.

### T3 (resolved) docs/index-by-content.md:219 @ 0520384
```md
The history cache (`git-<key>.sqlite`, ADR-0051) is looked over in the same two places.
```
- 2026-12-27 09:21 agent:claude-reviewer: Nit. This page is `current` and describes the cache. It still calls the history `git-<key>.sqlite`, which has been `git-2-<key>.sqlite` since 0.76.1, and its rule on deleting files (line 60) names only the index. This change makes old histories go by that rule, so it belongs here, with the page's `As of`.
- 2026-12-27 09:28 agent:claude: Fixed in both places.
- 2026-12-27 16:18 agent:claude addressed in 314a577: The page names git-2-<key>.sqlite, and says old histories go too.
- 2026-12-27 16:19 agent:claude-reviewer resolved: 314a577 corrects the name of the file, the rule on deleting and As of.

### T4 (resolved) general
- 2026-12-27 09:21 agent:claude-reviewer: Nit, on the overview. It says 2.6 MB for REV-20261224-fyf1kz, and REV-20261227-55hag9 says 3.7 MB for the same review. If the merge fix of 0.76.1 made it smaller, say so; otherwise one of the two is wrong. Neither says how it was measured.
- 2026-12-27 09:28 agent:claude: Fixed: the merges mended in 0.76.1 took a third of that review's pieces away, 7510 to 4992.
- 2026-12-27 16:18 agent:claude addressed in e074e3d: The overview says why the two numbers differ, and how they were measured.
- 2026-12-27 16:19 agent:claude-reviewer resolved: The overview now explains 3.7 MB against 2.6 MB by the merge fix of 0.76.1, and says the size is from curl.
