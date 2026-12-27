# The web app

`yajna serve` shows the notebook in a browser, live, and writes to it: what waits for you, the log, the reviews, what
agents have changed and not committed, and the files on the disk of the machine it runs on. It is the same on a phone.

```sh
yajna serve --open        # http://127.0.0.1:8765/, --port for another
yajna serve --review      # may write too, at the address it prints
```

To have it always on for every notebook of a machine, or of several, see [the node and the hub](node.md).

## Finding things

- **The sidebar** has the overview, the log, tasks, changes, files and reviews, then the projects and the page types. On a
  phone it is behind the menu button.
- **Search** is under the notebook's name; `/` or ⌘K (Ctrl-K) goes to it. It answers as you type with the best few pages;
  Enter shows every page and log line with all the words.
- **A page** shows its fields, its text, what belongs to it, what links to it and the log lines that name it.
- **A link in a text** shows what it leads to while the pointer rests on it: the page, or the file at the lines it names. *Keep open*
  puts it beside the page you are on, *Open* goes there, Escape closes it.
- What a screen last showed stays while it asks again, so a slow connection shows a page at once. A quiet
  *Reconnecting…* says the server cannot be reached.
- Light, dark and density are chosen at the foot of the sidebar, for this browser.

## Reviews

*Reviews* opens with what waits for you, first what unblocks most, each with *Approve* when it is ready. Tap a line of a
diff, then another, to comment on them. [Reviews](review.md#in-the-app) has the rest.

## Lessons

*Learn* starts a lesson, on something you ask or from *Learn this* on a page or a file, and is where you answer. A lesson
opens where you left off, with the plan beside it as a map: choose a station to go back to it.

- **Ask about anything shown**: select the words and *Ask about this*, or use the button at a block's corner. *Go off on a tangent* opens a talk beside
  the lesson with a teacher who knows all that was said so far; ask on for as long as you like, and the lesson stays where
  it was. *Have it answered in the lesson* is for a word that needs a sentence.
- **A tangent that grew** is put on the plan, by its teacher or with *Put it on the plan*, and the lesson's teacher is told of it with your
  next answer. The others stay listed under the map.
- **The first questions find out where to start**, so you see how you did when they are over, all of them together.
- A link opens beside the lesson, so that you do not lose your place.

What starts a teacher on this machine is [`learn.toml`](../reference/config.md#learntoml).

## What an agent is changing

*Changes* lists the notebook's worktrees with what is uncommitted in each, then one worktree's files and commits, then a
file's diff. It keeps itself current. A round with an agent goes like this:

1. **Read** the diff as it grows.
2. **Comment** on lines. The comment becomes a thread on the review of the agent's branch, opened for you when there is
   none, and is anchored `@ work`, because the lines are not committed. The agent finds it with `yajna review todo`.
3. **See the fix** arrive, and the thread's answer.
4. **Stage** a file, or one hunk. A hunk is staged only as you saw it: when the agent changed it meanwhile it is refused and
   you see the new text. Nothing is ever discarded from here.
5. **Commit** what is staged. A pre-commit hook that refuses says why.

## Files

*Files* shows directories on the disk as they are, ignored files included, because those are what runs produce: by default
`notes` and `code`, or the whole repository of a project notebook. Add others, such as a cluster's scratch storage, in
[`yajna.toml`](../reference/config.md#files).

- Markdown is rendered with its links; images, videos and mermaid diagrams are shown; text and code are highlighted;
  anything else has a download link. HTML from a file is shown as text, never run.
- **What is open stays current.** A log opens at its end and follows, fetching only the new bytes, while you stay at the
  end. A plot that is rewritten is drawn again. Over 4 MB a text file opens at its last megabyte.
- Changes arrive in about a quarter of a second. Network storage, which reports none, is looked at every two.
- The address names the file, `/files/code/fit.py`, so it can be pasted into a log line.

## Projects and worktrees

In a lab, a project is usually worked on in [a worktree of its own](parallel.md), and that is where it is current. The
picker at the top of the sidebar shows *All projects*, or one of them from its own worktree:

- the overview is the project's: its phases, what waits for you, its folders, its latest lines;
- pages, tasks, changes and reviews are the project's; protocols, materials and equipment stay listed as *Lab-wide*;
- the log has the lines that name one of its pages. A line that names none shows under *All projects* only, so name the
  pages a line is about.

*All projects* reads each project from its own worktree too, and says which. In a notebook without projects of its own the
picker shows worktrees. `[serve] worktrees = "this"` serves the one checkout only.

On a [node](node.md), *All notebooks* above the picker goes back to the machine's home page, and that page, reached through a
hub, to *All machines*.

## Writing

Reading is always on. Writing needs `--review` and the address it prints, or a [node](node.md). The address carries a token
the page keeps for as long as the tab is open.

*Log* and *Tasks* have a box: a line each entry, Enter to send. In a project's scope the entry is tagged with the
project. What you write is signed as you, even when an agent started the server, and is not committed for you. A write that
would go over someone else's is refused, with your text kept.

## From another machine

`yajna serve` listens on this machine only. To look at a server's notebook from a laptop:

```sh
ssh -L 8765:localhost:8765 bench1    # then, on bench1: yajna serve
```

and open `http://localhost:8765/`. A proxy on the server works too; say the name requests are addressed to, since any
other is refused:

```sh
yajna serve --host bench1.example.org
```

## For programs

Everything the app does goes through an API at the same address, under `/api/`, and another program may use it. Lists are
`{items, next, total}`, errors `{"error": "…"}`. [The web app and `yajna serve`](../design/files-viewer.md#52-routes) lists
the routes.

`yajna serve --socket <path>` serves every notebook of the machine on a unix socket only you can open, each under
`/n/<namespace>/`, and may write without a token:

```console
$ curl --unix-socket ~/.local/state/yajna/serve.sock http://x/n/mylab/api/log \
    -H 'content-type: application/json' \
    -d '{"id": "2f1c9a4e", "text": "plated the transformants [[EXP-20261022-cwr123]]"}'
```

`id` is yours to choose, so a write sent again after a lost answer is not applied twice.
