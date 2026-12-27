"""The notebook the screens are opened on: a lab with one of everything a screen shows, its text
as long as real text gets. Made with `yajna` itself, so it is always today's format."""

import json
import os
import re
import subprocess
from pathlib import Path


class Notebook:
    def __init__(self, tmp: Path):
        self.tmp = tmp
        self.root = tmp / "mylab"
        self.env = {
            **{k: v for k, v in os.environ.items() if not k.startswith(("YAJNA_", "GIT_", "CLAUDE"))},
            "HOME": str(tmp), "XDG_CONFIG_HOME": str(tmp / "config"), "XDG_STATE_HOME": str(tmp / "state"),
            "XDG_CACHE_HOME": str(tmp / "cache"), "YAJNA_CACHE": str(tmp / "cache/yajna"),
            # listed for the node, though it is in a temporary directory
            "YAJNA_REMEMBER_TEMP": "1",
            "GIT_AUTHOR_NAME": "ada", "GIT_AUTHOR_EMAIL": "ada@example.org",
            "GIT_COMMITTER_NAME": "ada", "GIT_COMMITTER_EMAIL": "ada@example.org",
            "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1",
        }

    def run(self, *args: str, stdin: str = "", agent: bool = False) -> str:
        env = {**self.env, "YAJNA_AUTHOR": "agent:claude"} if agent else self.env
        out = subprocess.run(["yajna", *args], cwd=self.root, env=env, input=stdin, capture_output=True, text=True)
        if out.returncode:
            raise SystemExit(f"yajna {' '.join(args)}: {out.stderr}{out.stdout}")
        return out.stdout

    def git(self, *args: str) -> str:
        return subprocess.run(["git", *args], cwd=self.root, env=self.env, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, subject: str) -> str:
        self.git("add", "-A")
        self.git("commit", "-q", "-m", subject)
        return self.git("rev-parse", "HEAD")

    def page(self, *args: str, agent: bool = False, **fields: str) -> tuple[str, Path]:
        """The page a command makes, with these fields and sections of it set: its ID and path."""
        path = self.root / self.run(*args, agent=agent).splitlines()[-1]
        text = path.read_text()
        for key, value in fields.items():
            if key[0].isupper():
                text = re.sub(rf"(## {re.escape(key)}[^\n]*\n).*?(?=\n## |\Z)", lambda m: f"{m[1]}{value}\n", text, flags=re.S)
            elif re.search(rf"^{key}:", text, re.M):
                text = re.sub(rf"^{key}:.*$", f"{key}: {value}", text, count=1, flags=re.M)
            else:
                text = text.replace("\n---\n", f"\n{key}: {value}\n---\n", 1)
        path.write_text(text)
        return re.search(r"^id: (\S+)", text, re.M)[1], path

    def lesson(self, goal: str, *about: str) -> str:
        out = self.run("learn", "start", goal, *(["--about", *about] if about else []))
        return re.search(r"LSN-\d{8}-\w+", out)[0]

    def teach(self, lesson: str, kind: str, **body) -> int:
        """A teacher's block, and its number."""
        out = self.run("learn", "post", lesson, kind, stdin=json.dumps(body), agent=True)
        return int(re.search(r"B(\d+)", out.splitlines()[-1])[1])

    def say(self, lesson: str, kind: str = "answer", **body) -> None:
        self.run("learn", "answer", lesson, kind, stdin=json.dumps(body))

    def lessons(self) -> None:
        """A lesson at each of its stages, with every kind of block among them."""
        fit = "code/fit.py"
        probe = dict(question="Which points of a growth curve does a **doubling time** come from?", role="probe",
                     options=["All of them, from the first reading to the last", "The steepest stretch, wherever it is", "The first hour, before anything else happens"],
                     answer=2, explanation="Growth is exponential only where the curve is steepest in log space.")
        route = dict(approach="From what a straight line in log space means, to why only a part of the curve is one.",
                     map='graph TD\n  line["A line in log space"] --> window["The steepest window"]\n  line --> lag["A lag is not growth"]\n  window --> code["How fit.py picks it"]')
        self.lesson_waiting = self.lesson("How are the wells of a plate found in its image?")
        # a question of the probe, open
        self.lesson_probing = self.lesson("Why does the fit leave out the first readings?", fit)
        self.run("learn", "teach", self.lesson_probing, agent=True)
        self.teach(self.lesson_probing, "quiz", **{**probe, "options": [*probe["options"], "One long option, as long as they get, which goes on to say why somebody would think so, `code` and all"]})
        # a plan to agree to
        self.lesson_planning = self.lesson("What does the heat pulse do to the cells?", self.experiment)
        self.run("learn", "teach", self.lesson_planning, agent=True)
        self.teach(self.lesson_planning, "ask", question="What do you want to do with it?", options=["Plan the next experiment", "Read the results"])
        self.say(self.lesson_planning, pick=1)
        self.teach(self.lesson_planning, "assess", goal="Say what the pulse changes, and what it does not", text="You read a curve well; the lag is new to you.")
        self.teach(self.lesson_planning, "plan", **route)
        # a whole lesson: this one open at a check, the next one done
        for over in (False, True):
            l = self.lesson("Why does the fit take the window with the steepest slope, and what would break if it took the whole curve? I want to change it.", fit, self.experiment)
            self.run("learn", "teach", l, agent=True)
            self.teach(l, "quiz", **probe)
            self.say(l, pick=1, confidence=80, thinking="A fit uses its data, so all of it. Perhaps the start is odd.")
            self.teach(l, "assess", goal="Say which readings the fit uses, and *why*", text="**What a doubling time is**: held.\n\n**Where it comes from**: you take every reading to count, and were sure (80).")
            self.teach(l, "plan", **route)
            self.say(l, agree=False, text="I know what log space is; start later.")
            self.teach(l, "plan", **route)
            self.say(l, agree=True)
            self.teach(l, "quiz", node="line", role="predict", question="A culture doubles every hour. What does its curve look like in log space?", options=["A straight line", "A curve that bends up"], answer=1, explanation="Each hour adds the same amount to the logarithm.")
            self.say(l, pick=2, thinking="Growth bends up.")
            shown = self.teach(l, "say", node="line", text=f"It bends up in the readings, and is **straight** in their logarithm: each hour adds the same.\n\n> [!IMPORTANT]\n> A straight stretch in log space is growth at one rate.\n\nThat is what [[{self.experiment}]] measures, and `code/fit.py:7` computes; ADR-0001 is about another thing.\n\n```mermaid\ngraph LR\n  od[OD] --> log --> slope\n```")
            self.say(l, "side", on=shown, quote="each hour adds the same", text="Even when the medium runs out?")
            side = json.loads(self.run("learn", "show", l, "--json"))["n"]
            self.teach(l, "reply", to=side, text="No: then the line bends down, and that stretch is not growth at one rate.")
            self.teach(l, "walk", node="line", path=fit, lines="5-10", text="Line 5 takes the rows as they are read. `step_0` is the first reading, and nothing here has left it out yet.")
            self.teach(l, "recall", node="line", role="check", question="Why can the lag at the start not be part of the line?", answer="Because the cells do not divide yet: the logarithm does not rise by the same amount each hour.")
            if not over:
                self.run("learn", "tangent", l, "What does a reader measure when nothing grows?", "--on", str(shown))
                self.lesson_teaching = l
                continue
            self.say(l, text="They do not grow yet, so it is flat there.", thinking="A flat line has another slope.", reading="I had to look twice at step_0.")
            self.teach(l, "claim", node="line", statement="A stretch of growth at one rate is a straight line in log space", at=[f"{fit}:5-10", self.experiment])
            self.say(l, "note", text="slower")
            self.teach(l, "ask", node="window", question="Shall we look at the lid next?")
            self.say(l, dont_know=True)
            self.teach(l, "done", summary="The fit takes the steepest straight stretch in log space, because only there do the cells grow at one rate.", open=["Whether a sealed lid moves the window: `RUN-…` with the lid was not read"])
            self.lesson_done = l
        self.lesson_abandoned = self.lesson("What is a plate reader?")
        self.run("learn", "teach", self.lesson_abandoned, agent=True)
        self.run("learn", "abandon", self.lesson_abandoned, "I know this already")

    def build(self) -> "Notebook":
        self.root.mkdir(parents=True)
        self.git("init", "-q", "-b", "main")
        self.run("init", "lab", "--author", "ada")
        self.project, _ = self.page("new", "project", "Yeast heat shock", Introduction="How yeast slows down in the heat, and what the pulse has to be.")
        self.run("new", "project", "Image pipeline for the plate reader", "--code")
        self.protocol, _ = self.page("new", "protocol", "Growth curve on the plate reader", "--kind", "bench")
        self.run("new", "material", "YPD")
        plan = dict(Question="Does a 30-minute pulse at 42C slow growth in YPD?", Plan="1. Grow with and without the pulse.\n2. Fit a doubling time to each.")
        plan |= {"Hypothesis and predictions": "It does: the doubling time rises above 2 h.", "Success criteria": "A doubling time for both, from three plates each."}
        self.experiment, exp = self.page(
            "new", "experiment", "Does a 42C pulse of thirty minutes slow the growth of a wild-type strain in rich medium, or only delay it?",
            "--project", self.project, status="concluded", outcome="positive", tags="[growth]", asks="does a `42C` pulse slow growth",
            found="the doubling time rises from 1.6 to `2.4 h`", Conclusion="It slows growth; the lag is the same.", **plan)
        self.draft, _ = self.page(
            "new", "experiment", "Is the slowdown gone after an hour at 30C?", "--project", self.project, agent=True, status="concluded",
            outcome="negative", tags="[recovery]", influenced_by=f"[{self.experiment}]", review="pending", found="still slow after an hour", Conclusion="It is not gone.", **plan)
        self.page("new", "experiment", "Does Hsp104 matter?", "--project", self.project, tags="[growth]", **plan)
        self.phase, phase = self.page("new", "phase", "Phase 1: a curve for each temperature", "--project", self.project,
                                      Progress="- [x] the plate reader reads\n- [ ] three plates at 42C\n- [ ] a fit for each")
        first = self.commit("notebook: first project")
        code = self.root / "code/fit.py"
        code.parent.mkdir(exist_ok=True)
        lines = ["import csv", "import sys", "", "", "def doubling(rows):", '    """The doubling time, in hours."""']
        lines += [f"    step_{i} = rows[{i}]" for i in range(12)] + ["    return 2.0", "", "", "print(doubling(list(csv.reader(sys.stdin))))", ""]
        code.write_text("\n".join(lines))
        self.commit("feat(fit): a first fit of the curves")
        # a branch whose name has a slash, as most have
        self.git("worktree", "add", "-q", "-b", "lab/plates", str(self.tmp / "plates"))
        (self.root / "grow.sh").write_text("#!/bin/sh\necho '===RESULT=== {\"doubling_h\": 2.4, \"temp_c\": 42}'\n")
        (self.root / "grow.sh").chmod(0o755)
        code.write_text(code.read_text().replace("    return 2.0", "    # the longest window whose slope still rises, so that a lag at the start does not count\n    return max(steps) / 2").replace("step_3 =", "third ="))
        self.head = self.commit("fix(fit): the window with the steepest slope, not the first")
        for n, (h, note) in enumerate([(2.4, "three plates"), (1.6, "no pulse"), (2.5, "with the lid sealed, against evaporation")]):
            self.run("result", "--experiment", self.experiment, "--script", "grow.sh", "--note", note, stdin=f'===RESULT=== {{"doubling_h": {h}, "temp_c": {[42, 30, 42][n]}}}\n')
        self.bench, bench = self.page("new", "run", "--experiment", self.experiment, "--kind", "bench", status="done", asks="plate 3 again, by hand", found="the same within 5%", Notes="Read at 600 nm.\n\n| well | OD |\n|---|---|\n| A1 | 0.31 |\n| A2 | 0.33 |")
        self.run("phase", "start", self.phase)
        self.run("phase", "claim", self.phase, "HEAD")
        out = self.run("review", "open", f"{first}..HEAD", "--title", "The fit of the growth curves, and how it picks its window", "--about", self.experiment, agent=True)
        self.review = re.search(r"REV-\d{8}-\w+", out)[0]
        self.run("review", "comment", self.review, "--at", "code/fit.py:9-10", "Why these two and not the whole curve? The window depends on the plate.")
        self.run("review", "reply", self.review, "T1", "Fixed with the steepest slope.", agent=True)
        self.run("review", "comment", self.review, "The summary says nothing about the lag.")
        # a decision an agent proposed, in the code project
        records = self.root / "code/image-pipeline-for-the-plate-reader/docs/decisions"
        (records / "ADR-0001-segment-wells.md").write_text("# ADR-0001: Segment the wells by their rims, not by a grid\n\nStatus: proposed\n")
        with (records / "README.md").open("a") as f:
            f.write("| [0001](ADR-0001-segment-wells.md) | Segment the wells by their rims, not by a grid | proposed |\n")
        long = "notes/projects/PRJ-0001-yeast-heat-shock/runs/RUN-20261022-cwx0rf/plate-reader-export-with-a-long-name.csv"
        for line in [f"Streaked plates for [[{self.experiment}]]. #bench", f"The export is `{long}`", "The reader drifts by 2% an hour; blanks between plates from now on"]:
            self.run("log", line)
        self.run("todo", "order more YPD due:2026-10-23 p:1")
        self.run("todo", f"ask about the strain in [[{self.protocol}]]")
        self.run("todo", "clean the plate reader")
        self.run("tasks")
        self.run("todo", "done", "clean")
        self.commit("docs(notes): runs, a review and a decision")
        self.lessons()
        self.commit("docs(notes): lessons")
        # what is not committed: changed, staged and new files
        code.write_text(code.read_text().replace("third =", "step_3 ="))
        (self.root / "grow.sh").write_text((self.root / "grow.sh").read_text() + "# read twice\n")
        self.git("add", "grow.sh")
        (self.root / "code/plates.csv").write_text("well,od\nA1,0.31\n")
        # names that an address has to encode, and a link that reads as one of the app's own
        odd = self.root / "code/odd"
        (odd / "files").mkdir(parents=True)
        (odd / "files/data.csv").write_text("well,od\nB2,0.47\n")
        (odd / "50% done #1.md").write_text("Half of the plates are read.\n")
        (odd / "README.md").write_text("The [readings](files/data.csv) of the odd plates.\n")
        return self
