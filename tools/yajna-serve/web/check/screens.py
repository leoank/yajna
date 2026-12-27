"""Every screen of the app, opened in a browser at a phone's and a desktop's width, light and
dark (`checks.screens`, `nix run .#screens`).

    screens.py [--shots <dir>] [--only <text>]

`yajna` from PATH makes a notebook (`notebook.py`) and serves it: writable, read-only, on a node
and through a hub. A screen fails when it scrolls sideways, when text is squeezed into a column
narrower than 120 px, when it still shows its skeletons, when something on it throws, or when it
does not show the words it is there for. With --shots, a picture of each is kept.
"""

import argparse
import asyncio
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from playwright.async_api import async_playwright

from notebook import Notebook

SIZES = {"phone": (390, 844), "desktop": (1280, 900)}
# what is wrong with how a page is laid out, measured in it
MEASURE = """() => {
  const wrong = [];
  const wide = document.documentElement.scrollWidth - innerWidth;
  if (wide > 0) {
    const out = [...document.querySelectorAll('body *')].filter((e) => e.getBoundingClientRect().right > innerWidth + 1);
    wrong.push(`scrolls ${wide} px sideways: ${out.slice(-1).map((e) => e.outerHTML.slice(0, 120))}`);
  }
  // text that wraps three times or more in a column this narrow is squeezed, not short
  for (const e of document.querySelectorAll('#root *')) {
    const text = [...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data.trim()).join('');
    if (text.length < 12 || !e.checkVisibility({ visibilityProperty: true })) continue;
    const lines = new Set([...e.getClientRects()].map((r) => Math.round(r.top))).size;
    const box = e.getBoundingClientRect();
    const tall = box.height / parseFloat(getComputedStyle(e).lineHeight || 20);
    let b = e;
    while (getComputedStyle(b).display === 'inline') b = b.parentElement;
    if (Math.max(lines, tall) >= 3 && b.clientWidth < 120 && !e.closest('table, svg')) wrong.push(`text in ${b.clientWidth} px: ${text.slice(0, 60)}`);
  }
  return wrong;
}"""


class Server:
    """A `yajna` that serves, and the address it printed."""

    def __init__(self, nb: Notebook, prefix: str, *args: str):
        self.process = subprocess.Popen(["yajna", *args], cwd=nb.root, env=nb.env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        for line in self.process.stdout:
            if line.startswith(prefix + "http"):
                self.url = line[len(prefix):].split()[0].rstrip("/")
                return
        raise SystemExit(f"yajna {' '.join(args)} said no address")

    def stop(self):
        self.process.terminate()
        self.process.wait()


def serve(nb: Notebook) -> tuple[list[Server], dict[str, str]]:
    """Every server the app is reached through: its processes, and each one's address and token."""
    writable = Server(nb, "reviews, writable: ", "serve", "--review", "--port", "0")
    read = Server(nb, "serving ", "serve", "--port", "0")
    hub = Server(nb, "hub on ", "hub", "run", "--listen", "127.0.0.1:0", "--state", str(nb.tmp / "hub"))
    token = lambda *a: nb.run("hub", "token", "new", *a, "--state", str(nb.tmp / "hub")).strip().splitlines()[-1]
    (nb.tmp / "node-token").write_text(token("node", "bench1"))
    phone = token("client", "phone", "--grant", "bench1:*:write")
    node = Server(nb, "node on ", "node", "run", "--port", "0", "--socket", str(nb.tmp / "n.sock"), "--hub", hub.url, "--hub-token-file", str(nb.tmp / "node-token"))
    at, _, writes = writable.url.partition("/?token=")
    key = (nb.tmp / "state/yajna/node.token").read_text().strip()
    return [writable, read, node, hub], {"write": f"{at}/?token={writes}", "read": f"{read.url}/", "node": f"{node.url}/?token={key}", "hub": f"{hub.url}/?token={phone}"}


def screens(nb: Notebook) -> list[tuple[str, str, str, str]]:
    """Each screen: its name, the server it is opened on, its path and words it must show."""
    diff = "changes?wt=main&file=code/fit.py&rel=code/fit.py&from=INDEX&to=WORK&what=changed"
    return [
        ("overview", "write", "", "Yeast heat shock"),
        ("project-home", "write", "project/yeast-heat-shock/", "Phase 1: a curve"),
        ("project", "write", f"p/{nb.project}", "Introduction"),
        ("experiment", "write", f"p/{nb.experiment}", "pulse of thirty minutes"),
        ("experiment-draft", "write", f"p/{nb.draft}", "draft until you approve"),
        ("experiment-draft-read-only", "read", f"p/{nb.draft}", "yajna approve"),
        ("run", "write", f"p/{nb.bench}", "Read at 600 nm"),
        ("phase", "write", f"p/{nb.phase}", "three plates at 42C"),
        ("protocol", "write", f"p/{nb.protocol}", "Growth curve"),
        ("experiments", "write", "c/experiment", "Hsp104"),
        ("runs", "write", "c/run", "RUN-"),
        ("log", "write", "log", "The reader drifts"),
        ("tasks", "write", "tasks", "order more YPD"),
        ("search", "write", "search?q=pulse", "pulse"),
        ("search-nothing", "write", "search?q=zebrafish", "zebrafish"),
        ("reviews", "write", "reviews", "Waiting for you"),
        ("reviews-read-only", "read", "reviews", "yajna adr accept"),
        ("review", "write", f"reviews/{nb.review}", "says nothing about the lag"),
        ("review-threads", "write", f"reviews/{nb.review}?tab=threads", "steepest slope"),
        ("review-files", "write", f"reviews/{nb.review}?tab=files", "fit.py"),
        ("review-file", "write", f"reviews/{nb.review}?tab=files&file=code/fit.py", "Why these two"),
        ("learn", "write", "learn", "Waiting for you"),
        ("learn-about", "write", f"learn?page={nb.experiment}", "about EXP-"),
        ("learn-read-only", "read", "learn", "yajna learn start"),
        ("lesson-waiting", "write", f"learn/{nb.lesson_waiting}", "yajna learn teach"),
        ("lesson-probing", "write", f"learn/{nb.lesson_probing}", "How sure you are"),
        ("lesson-probing-read-only", "read", f"learn/{nb.lesson_probing}", "Answering from here is off"),
        ("lesson-planning", "write", f"learn/{nb.lesson_planning}", "Does this plan fit"),
        ("lesson-teaching", "write", f"learn/{nb.lesson_teaching}", "Check your understanding"),
        ("lesson-done", "write", f"learn/{nb.lesson_done}", "What you hold now"),
        ("lesson-abandoned", "write", f"learn/{nb.lesson_abandoned}", "I know this already"),
        ("lesson-page", "write", f"p/{nb.lesson_done}", "Open the lesson"),
        ("lesson-on-hub", "hub", f"m/bench1/n/mylab/learn/{nb.lesson_done}", "What you hold now"),
        ("changes", "write", "changes?wt=main", "plates.csv"),
        ("changes-file", "write", diff, "step_3"),
        ("files", "write", "files", "notes"),
        ("folder", "write", "files/code", "fit.py"),
        ("file", "write", "files/code/fit.py", "doubling"),
        ("folder-odd-names", "write", "files/code/odd", "50% done #1.md"),
        ("file-odd-name", "write", "files/code/odd/50%25%20done%20%231.md", "Half of the plates"),
        ("file-old-address", "write", "files/#code/odd/50%25%20done%20%231.md", "Half of the plates"),
        ("node", "node", "", "mylab"),
        ("node-notebook", "node", "n/mylab/", "Yeast heat shock"),
        ("hub", "hub", "", "bench1"),
        ("hub-notebook", "hub", "m/bench1/n/mylab/", "Yeast heat shock"),
        ("hub-worktree", "hub", "m/bench1/n/mylab/w/lab%2Fplates/", "Yeast heat shock"),
        ("missing-path", "write", "nowhere/at/all", "There is nothing here"),
        ("missing-page", "write", "p/EXP-20200101-nopage", "There is nothing here"),
        ("missing-notebook", "node", "n/nobody/", "There is nothing here"),
        ("missing-on-node", "node", "log", "There is nothing here"),
        ("missing-malformed", "write", "p/%E0%A4%A", "There is nothing here"),
        ("missing-lesson", "write", "learn/LSN-20200101-nopage", "There is nothing here"),
        ("missing-review", "write", "reviews/REV-20200101-nopage", "There is nothing here"),
    ]


async def look(context, name: str, url: str, words: str, shot: Path | None) -> list[str]:
    page = await context.new_page()
    wrong: list[str] = []
    page.on("pageerror", lambda e: wrong.append(f"throws: {e}"))
    expected = name.startswith("missing")
    page.on("response", lambda r: r.status >= 400 and not expected and wrong.append(f"{r.status} from {r.url.partition('?')[0]}"))
    await page.goto(url, wait_until="load")
    if words:
        try:
            await page.get_by_text(re.compile(re.escape(words))).first.wait_for(state="attached", timeout=10_000)
        except Exception:
            wrong.append(f"does not show {words!r}")
    try:
        await page.wait_for_function("!document.querySelector('.sk, .boot, .progress-bar')", timeout=10_000)
    except Exception:
        wrong.append("still loading after 10 s")
    if name == "lesson-teaching":
        try:
            # an editor measures its lines when it is in sight
            await page.locator(".walk .cm-gutterElement", has_text="5").first.scroll_into_view_if_needed(timeout=10_000)
        except Exception:
            wrong.append("a walk does not number its lines")
    if await page.locator("#root").count():
        wrong += await page.evaluate(MEASURE)
    if shot:
        await page.screenshot(path=shot, full_page=True, animations="disabled")
    await page.close()
    return wrong


async def comment_by_keyboard(context, nb: Notebook, at: str) -> list[str]:
    """Open the review, a file in it and a line, and comment on it, with the keyboard alone."""
    page = await context.new_page()
    await page.goto(f"{at}reviews")

    async def reach(what: str) -> bool:
        """Tab until what has the focus shows or is named `what`."""
        for _ in range(150):
            await page.keyboard.press("Tab")
            has = await page.evaluate("() => { const e = document.activeElement; return `${e.getAttribute('aria-label') ?? ''} ${e.placeholder ?? ''} ${e.hasAttribute('aria-pressed') ? 'choice ' : ''}${e.textContent}` }")
            if what in has:
                return True
        return False

    await page.get_by_text("The fit of the growth curves").first.wait_for()
    steps = [("The fit of the growth", "Threads"), ("choice Files", "Not in the review yet"), ("fit.py", "⋯"), ("def doubling", "Comment on")]
    for what, then in steps:
        if what == "def doubling":
            # the lines are one stop, the arrows move in them
            if not await reach("import csv"):
                return ["no way to a line of the diff by Tab"]
            for _ in range(8):
                await page.keyboard.press("ArrowDown")
                if await page.evaluate("document.activeElement.textContent.includes('def doubling')"):
                    break
        elif not await reach(what):
            return [f"no way to {what!r} by Tab"]
        await page.keyboard.press("Enter")
        try:
            await page.get_by_text(then).first.wait_for(timeout=5000)
        except Exception:
            return [f"Enter on {what!r} does not show {then!r}"]
    await reach("What should change")
    await page.keyboard.type("Said with the keyboard alone.")
    await page.keyboard.press("Tab")
    if not await reach("Comment"):
        return ["no way to the button that sends a comment"]
    await page.keyboard.press("Enter")
    try:
        await page.get_by_text("Said with the keyboard alone.").first.wait_for(timeout=5000)
    except Exception:
        return ["the comment did not arrive"]
    return []


async def take_a_lesson(context, nb: Notebook, at: str) -> list[str]:
    """Start a lesson, and answer a question of another: nothing of a probe's answer is shown, a second
    window hears of it, and a predict's answer shows what was committed to."""
    page, other = await context.new_page(), await context.new_page()

    async def shows(p, words: str, gone: bool = False) -> bool:
        try:
            await p.get_by_text(words).first.wait_for(timeout=8000, state="detached" if gone else "visible")
            return True
        except Exception:
            return False

    await page.goto(f"{at}files/code/fit.py")
    await page.get_by_role("link", name="Learn this").click()
    await page.get_by_label("What do you want to understand?").fill("Why these steps?")
    await page.get_by_role("button", name="Start a lesson").click()
    if not await shows(page, "yajna learn teach LSN-"):
        return ["a lesson started from a file does not open"]
    if not await page.get_by_role("link", name="code/fit.py").count():
        return ["a lesson started from a file does not say it is about it"]
    for p in (page, other):
        await p.goto(f"{at}learn/{nb.lesson_probing}")
    await page.get_by_label("The steepest stretch, wherever it is").check()
    await page.get_by_label("What you are thinking").fill("The line is straight there.")
    await page.reload()
    if await page.get_by_label("What you are thinking").input_value() != "The line is straight there.":
        return ["an answer being written is lost by a reload"]
    await page.get_by_role("button", name="Answer", exact=True).click()
    for p in (page, other):
        if not await shows(p, "You see how you did when"):
            return ["the answer to a probe is not shown in every window"]
        if await p.get_by_text("exponential only where").count() or await p.get_by_text("Right.").count():
            return ["the answer to a probe says how it went"]
    # the teacher goes on, and it arrives
    nb.teach(nb.lesson_probing, "assess", goal="Say why", text="You have it.")
    if not await shows(page, "1 of 1 right") or not await shows(page, "You have it."):
        return ["what a teacher posts does not arrive, or a probe is not told with the assessment"]
    await page.locator(".recap summary").first.click()
    if not await shows(page, "exponential only where"):
        return ["the recap of a probe does not have what the teacher committed to"]
    # a word of the teaching is asked about
    await page.goto(f"{at}learn/{nb.lesson_teaching}")
    await page.get_by_role("region", name="Check your understanding").wait_for()
    # the diagrams of the lesson, its plan's and its teacher's, are drawn, and stay so whatever is drawn again
    await page.wait_for_function("document.querySelectorAll('.mermaid svg').length >= 2")
    await page.get_by_label("Your answer").fill("Nothing")
    await page.locator("article[data-kind=say] strong").first.dblclick()
    await page.get_by_role("button", name="Ask about this", exact=True).last.click()
    await page.get_by_label("Your question").fill("Straight how?")
    if await page.locator("code.language-mermaid").count():
        return ["a diagram is its source again once the lesson was drawn again"]
    await page.get_by_role("button", name="Have it answered in the lesson").click()
    if not await shows(page, "Straight how?") or not await shows(page, "The teacher has it."):
        return ["a question about selected words does not arrive"]
    # and one gone off to ask: it has a thread of its own, and a branch of the plan
    await page.locator("article[data-kind=say]").first.get_by_role("button", name="Ask about this").click()
    await page.get_by_label("Your question").fill("Why a logarithm at all?")
    await page.get_by_role("button", name="Go off on a tangent").click()
    if not await shows(page, "yajna learn teach LSN-"):
        return ["a tangent does not open beside the lesson"]
    tangent = (await page.locator(".panel .command code").first.inner_text()).split()[-1]
    nb.run("learn", "teach", tangent, agent=True)
    nb.teach(tangent, "say", text="Because a rate is then a slope; see `code/fit.py:7`.")
    if not await shows(page, "a rate is then a slope"):
        return ["what a tangent's teacher says does not arrive"]
    # a third block, as the lesson has a third of its own on the screen
    nb.teach(tangent, "say", text="And a slope can be compared.")
    if not await shows(page, "a slope can be compared"):
        return ["a tangent's second answer does not arrive"]
    await page.get_by_role("button", name="Put it on the plan").click()
    if not await shows(page, "on the plan") or await page.locator(".plan .mermaid g.node").filter(has_text="logarithm").count() + await page.get_by_role("button", name="The plan").count() < 1:
        return ["a tangent is not put on the plan"]
    # a link in it is looked at without leaving the lesson
    await page.locator(".panel").get_by_role("link", name="code/fit.py:7").click()
    if not await shows(page, "def doubling") or not page.url.endswith(nb.lesson_teaching):
        return ["a file is not looked at beside the lesson"]
    await page.get_by_role("button", name="Back").click()
    if not await shows(page, "a rate is then a slope"):
        return ["there is no way back from a link to the tangent"]
    # back to where it went off, though that part is folded
    for head in await page.locator(".part-head[aria-expanded=true]").all():
        await head.click()
    await page.locator(".panel").get_by_role("button", name="A line in log space").click()
    if not await shows(page, "It bends up in the readings"):
        return ["a tangent does not lead back to where it went off"]
    for head in await page.locator(".part-head[aria-expanded=false]").all():
        await head.click()
    await page.locator("#b3").first.wait_for()
    if await page.evaluate("(() => { const ids = [...document.querySelectorAll('[id]')].map((e) => e.id).filter((i) => /^b\\d+$/.test(i)); return ids.length !== new Set(ids).size })()"):
        return ["a block of a tangent has the id of one of the lesson"]
    own = await context.new_page()
    await own.goto(f"{at}learn/{tangent}")
    if not await shows(own, "a rate is then a slope") or await own.locator(".ask").count():
        return ["a tangent's own screen offers what a tangent does not take"]
    await page.keyboard.press("Escape")
    await page.wait_for_function("[...document.querySelectorAll('.plan .mermaid g.node')].some((n) => n.textContent.includes('logarithm'))")
    await page.get_by_label("Your answer").fill("Nothing divides yet.")
    await page.get_by_role("button", name="Answer", exact=True).click()
    if not await shows(page, "What the teacher had answered"):
        return ["what a teacher committed to is not shown after the answer"]
    # what a teacher posts just before the learner sends something is not passed over
    deaf = await context.new_page()
    await deaf.route("**/api/events*", lambda r: r.abort())
    await deaf.goto(f"{at}learn/{nb.lesson_teaching}")
    await deaf.get_by_text("What the teacher had answered").first.wait_for()
    nb.teach(nb.lesson_teaching, "say", node="line", text="Said while nobody heard.")
    await deaf.get_by_role("button", name="Say something to the teacher").click()
    await deaf.get_by_role("textbox", name="Say something to the teacher").fill("a note of mine")
    await deaf.get_by_role("button", name="Send").click()
    if not await shows(deaf, "a note of mine") or not await shows(deaf, "Said while nobody heard."):
        return ["a block posted just before the learner's own is not shown"]
    return []


async def answer_a_decision(context, at: str) -> list[str]:
    """A proposed decision is rejected with the reason, and waits no more."""
    page = await context.new_page()
    await page.goto(f"{at}reviews")
    button = page.get_by_role("button", name=re.compile("^Reject ADR-"))
    await button.first.wait_for()
    before = await button.count()
    await button.first.click()
    await page.get_by_label(re.compile("^Why ADR-")).fill("The plates are read once.")
    await page.get_by_role("button", name="Reject", exact=True).click()
    try:
        await page.wait_for_function(f"document.querySelectorAll('button[aria-label^=\"Reject ADR-\"]').length === {before - 1}", timeout=5000)
    except Exception:
        return ["a decision that was rejected still waits"]
    return []


async def peek(context, nb: Notebook, at: str) -> list[str]:
    """A link in a page's text shows what it leads to while the pointer rests on it, and can be kept open."""
    page = await context.new_page()
    # what still loads would move the link from under the pointer
    await page.goto(f"{at}p/{nb.lesson_done}", wait_until="networkidle")
    link = page.locator(".prose a[href*='p/EXP-']").first
    await link.hover()
    try:
        await page.locator(".peek .prose").first.wait_for(timeout=5000)
        await page.locator(".peek").get_by_role("button", name="Keep open").click()
        await page.locator(".panel .prose").first.wait_for(timeout=5000)
    except Exception as e:
        return [f"a link is not looked at while the pointer rests on it: {str(e).splitlines()[0]}"]
    if not page.url.endswith(nb.lesson_done):
        return ["a look at a link leaves the page"]
    # a log opens at its end in the files view; looked at beside another page it moves nothing
    (nb.root / "notes/long.log").write_text("".join(f"reading {n}\n" for n in range(2000)))
    (nb.root / "notes/long.md").write_text("[the log](long.log)\n\n" + "A line.\n\n" * 80)
    await page.goto(f"{at}files/notes/long.md", wait_until="networkidle")
    await page.locator(".prose a", has_text="the log").hover()
    try:
        await page.locator(".peek .cm-line").first.wait_for(timeout=5000)
        await page.wait_for_timeout(500)
    except Exception:
        return ["a log is not looked at while the pointer rests on its link"]
    if await page.evaluate("scrollY") or not await page.locator(".peek").count():
        return ["a look at a log scrolls the page under it"]
    await page.close()
    return []


async def follow_links(context, at: str) -> list[str]:
    """A file opens from its folder whatever its name is, and from a link beside it."""
    page, wrong = await context.new_page(), []
    for start, link, words in [
        ("files/code/odd", "50% done #1.md", "Half of the plates"),
        ("files/code/odd/README.md", "readings", "B2,0.47"),
    ]:
        await page.goto(at + start)
        await page.get_by_role("link", name=link).first.click()
        try:
            await page.get_by_text(words).first.wait_for(timeout=5000)
        except Exception:
            wrong.append(f"{link!r} in {start} does not open the file")
    return wrong


async def ask_again(context, nb: Notebook, at: str) -> list[str]:
    """An open review is asked for again and again, through a hub too, and sent only when it changed."""
    page = await context.new_page()
    its = lambda r: r.url.endswith(f"/api/reviews/{nb.review}")
    await page.goto(f"{at}m/bench1/n/mylab/reviews/{nb.review}?tab=threads")
    try:
        await page.get_by_text("steepest slope").first.wait_for(timeout=5000)
        async with page.expect_response(its, timeout=8000) as said:
            pass
        if (status := (await said.value).status) != 304:
            return [f"a review nobody changed is sent again: {status}"]
        if not await page.get_by_text("steepest slope").first.is_visible():
            return ["a review that did not change is gone from the screen"]
        nb.run("review", "reply", nb.review, "T1", "And the plate is written beside it.", agent=True)
        await page.get_by_text("And the plate is written").first.wait_for(timeout=9000)
    except Exception as e:
        return [f"a review does not follow its page: {str(e).splitlines()[0]}"]
    finally:
        await page.close()
    return []


async def write_over_a_poll(context, nb: Notebook, at: str) -> list[str]:
    """What was just written stays, though a review asked for before it arrives after it."""
    page = await context.new_page()
    asked, written, words = asyncio.Event(), asyncio.Event(), "Written while the review was asked for."

    async def late(route):
        if asked.is_set():
            return await route.continue_()
        # as it is before the write, whole, and on its way until after it
        before = await route.fetch(headers={k: v for k, v in route.request.headers.items() if k != "if-none-match"})
        asked.set()
        await written.wait()
        try:
            await route.fulfill(response=before)
        except Exception:
            pass  # the app no longer waits for it

    try:
        await page.goto(f"{at}reviews/{nb.review}?tab=threads")
        await page.get_by_role("button", name="Reply to T1").click()
        await page.get_by_placeholder("Your reply").fill(words)
        await page.route(f"**/api/reviews/{nb.review}", late)
        await asyncio.wait_for(asked.wait(), 8)
        await page.get_by_role("button", name="Reply", exact=True).click()
        said = page.locator("body").get_by_text(words, exact=True)
        # the box has the words too, until they are sent
        await page.get_by_placeholder("Your reply").wait_for(state="detached", timeout=5000)
        await said.first.wait_for(timeout=5000)
        written.set()
        for _ in range(15):
            await page.wait_for_timeout(100)
            if not await said.count():
                return ["a reply just sent is gone when an older answer arrives"]
    except Exception as e:
        return [f"no reply while a review is asked for: {str(e).splitlines()[0]}"]
    finally:
        written.set()
        await page.close()
    return []


async def find_the_way(context, at: str) -> list[str]:
    """Through a hub: the picker opens at the worktree shown, another opens, and there is a way back to every notebook and
    every machine."""
    page = await context.new_page()
    await page.goto(f"{at}m/bench1/n/mylab/")
    await page.get_by_role("button", name=re.compile("All projects")).click()
    here = page.locator(".menu-item:focus")
    if await here.count() != 1 or await here.get_attribute("aria-current") != "true":
        return ["the picker does not open at what is shown"]
    await page.keyboard.press("ArrowDown")
    await page.keyboard.press("ArrowUp")
    if await here.evaluate("e => e.ariaCurrent !== 'true' || getComputedStyle(e).outlineStyle") != "solid":
        return ["the picker does not show that the keyboard is on the worktree shown"]
    await page.get_by_role("menuitem", name="lab/plates").click()
    try:
        await page.get_by_text("Yeast heat shock").first.wait_for(timeout=5000)
        await page.get_by_role("link", name="All notebooks").click()
        await page.get_by_role("heading", name="This machine").wait_for(timeout=5000)
        await page.get_by_role("link", name="All machines").click()
        await page.get_by_role("heading", name="All machines").wait_for(timeout=5000)
    except Exception as e:
        return [f"no way from a worktree back to every machine, at {page.url}: {str(e).splitlines()[0]}"]
    return []


async def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--shots", type=Path)
    ap.add_argument("--only", default="")
    args = ap.parse_args()
    began = time.time()
    if args.shots:
        args.shots.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="yajna-screens-") as tmp:
        nb = Notebook(Path(tmp).resolve()).build()
        servers, urls = serve(nb)
        print(f"notebook and servers up in {time.time() - began:.0f} s", flush=True)
        failed = 0
        try:
            async with async_playwright() as p:
                browser = await p.chromium.launch()
                looks = [s for s in screens(nb) if args.only in s[0]]

                async def one(size: str, theme: str) -> list[tuple[str, list[str]]]:
                    (w, h), found = SIZES[size], []
                    context = await browser.new_context(viewport={"width": w, "height": h}, color_scheme=theme, reduced_motion="reduce", has_touch=size == "phone")
                    # each server's token: the node and the hub keep a cookie, `serve` the tab
                    tokens = {}
                    for server, url in urls.items():
                        page = await context.new_page()
                        await page.goto(url)
                        tokens[server] = await page.evaluate("() => Object.entries(sessionStorage)")
                        await page.close()
                    held = {k: v for t in tokens.values() for k, v in t}
                    at = urls["write"].partition("?")[0]
                    script = f"if (location.href.startsWith({at!r})) for (const [k, v] of Object.entries({held!r})) sessionStorage.setItem(k, v)"
                    await context.add_init_script(script)
                    for name, server, path, words in looks:
                        shot = args.shots / f"{name}-{size}-{theme}.png" if args.shots else None
                        found.append((f"{name}, {size}, {theme}", await look(context, name, urls[server].partition("?")[0] + path, words, shot)))
                    await context.close()
                    return found

                for result in await asyncio.gather(*[one(s, t) for s in SIZES for t in ("light", "dark")]):
                    for name, wrong in result:
                        failed += bool(wrong)
                        for w in dict.fromkeys(wrong):
                            print(f"{name}: {w}")
                if not args.only or args.only in "keyboard":
                    context = await browser.new_context(viewport={"width": 1280, "height": 900})
                    page = await context.new_page()
                    await page.goto(urls["write"])
                    held = dict(await page.evaluate("() => Object.entries(sessionStorage)"))
                    await context.add_init_script(f"for (const [k, v] of Object.entries({held!r})) sessionStorage.setItem(k, v)")
                    at = urls["write"].partition("?")[0]
                    await page.goto(urls["hub"])
                    for w in await find_the_way(context, urls["hub"].partition("?")[0]) + await ask_again(context, nb, urls["hub"].partition("?")[0]) + await write_over_a_poll(context, nb, at) + await comment_by_keyboard(context, nb, at) + await follow_links(context, at) + await answer_a_decision(context, at) + await peek(context, nb, at) + await take_a_lesson(context, nb, at):
                        failed += 1
                        print(f"by hand: {w}")
                await browser.close()
        finally:
            for s in servers:
                s.stop()
    n = len(looks) * 4
    print(f"{n} screens opened, {failed} wrong, {time.time() - began:.0f} s")
    return 1 if failed else 0


sys.exit(asyncio.run(main()))
