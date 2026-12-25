# Phases

A project's plan is its phases: a `PHS` page each, with a *Goal*, a *Progress* checklist and *Notes*, listed on one line
of the project page's *Progress*. **A phase's work is a set of commits**: those that changed its page since it started, and
those its `commits:` names. What was committed in between does not matter, so work on several phases can alternate. The
phase's review reads exactly that set, and a commit in neither is work nobody reviews. Do this every time:

1. **Start it when you take it up.** Read the page (`yajna show PHS-…`), and before you change anything run `yajna phase
   start PHS-…`: the phase is `active`, and the review its work goes under is opened. Do not open another.
2. **Record every commit**, in this order:
   - commit the work, its tests and its documents;
   - `yajna phase claim PHS-…` for that commit (HEAD), or `yajna phase claim PHS-… <sha>…` for several: they are written
     into `commits:`, and the review moves to them;
   - tick the item on the phase's *Progress*, or add one the plan grew by; never delete an item that is done;
   - commit the page and the other notes (`docs(notes): …`). That commit changes the page, so it is the phase's by itself.

   Work and notes committed together need no claim. A commit that serves two phases is claimed on both; one that serves
   none, on none.
3. **Check it**: `yajna phase log PHS-…` lists the phase's commits. Claim what is missing; late is fine.
4. **Close it as soon as every item is ticked**, in the same session: `yajna phase done PHS-…`. The phase is `done`, its line
   on the project page is ticked and the review has all of it. Commit those pages, write the review's
   overview (`yajna review overview`), then have it pre-reviewed.
   If you may not commit, say in your report that it is ready to close, with the command.
5. **A check only a person can make is theirs** (`Verified: …`, a week of real use, their data or hardware): never tick it on
   your own. When such items are all that is left, report which, and that `yajna phase done PHS-…` closes the phase once
   they are made. When the person says one is verified, or asks you to close the phase, tick it, noting that the check was
   theirs, and close it.

`yajna new phase "<title>" --project PRJ-…` adds a phase. `phase start` and `phase done` take `--at <commit>` when they were
run late. A page without `commits:` (older, or made by `phase migrate`) is read as `since..until`, so `since` is the commit
before its work and `until` its last, until the first claim makes it a set. A project page with a flat checklist
is turned into phases by `yajna phase migrate PRJ-…`, only when its owner asks.
