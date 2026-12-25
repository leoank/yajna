"""The learner of the run, by the routes the app uses: a lesson, a tangent while its first question is open, the answer to that
question, and a word in the tangent that it matters to the lesson. A JSON line a thing that happened, with the seconds since the start."""

import json
import os
import time
import urllib.request
import uuid

url, token = os.environ["URL"].rstrip("/").split("/?token=")
began = time.time()


def ask(path, body=None):
    data = None if body is None else json.dumps({"id": str(uuid.uuid4()), **body}).encode()
    r = urllib.request.Request(url + path, data, {"content-type": "application/json", "origin": url, "x-yajna-token": token})
    with urllib.request.urlopen(r, timeout=60) as got:
        return json.load(got)


def tell(what, **more):
    print(json.dumps({"t": round(time.time() - began, 1), "what": what, **more}), flush=True)


def until(lesson, there, limit=120):
    """The first block of a lesson that `there` says yes to, asked for twice a second."""
    end = time.time() + limit
    while time.time() < end:
        l = ask(f"/api/lessons/{lesson}")
        for b in l["blocks"]:
            if there(b, l):
                return b, l
        time.sleep(0.5)
    raise SystemExit(f"nothing came in {limit} s: {l['teacher']}")


def teachers(n):
    return lambda b, l: b["n"] > n and b["by"].startswith("agent:")


main = ask("/api/lessons", {"goal": "Why does cache.py keep parsed pages by a hash of their text? I know Python well.", "files": []})["id"]
q, l = until(main, lambda b, l: l["open"] == b["n"])
tell("the lesson's first question", n=q["n"], kind=q["kind"], teacher=l["teacher"]["state"])
time.sleep(5)
went = ask(f"/api/lessons/{main}/tangent", {"on": q["n"], "text": "Beside this: could two different texts have the same SHA-1, and what would cache.py do then?"})
t = went["made"]
asked = time.time()
said, tl = until(t, teachers(1))
tell("the tangent's first words", after=round(time.time() - asked, 1), kind=said["kind"], text=said.get("text", said.get("question")))
l = ask(f"/api/lessons/{main}")
tell("the lesson meanwhile", open=l["open"], blocks=l["n"], teacher=l["teacher"]["state"])
# the lesson goes on while the tangent is open
body = {"to": q["n"], "thinking": "Because the name of a page says nothing of what is in it."}
body |= {"pick": 1} if q.get("options") else {"text": "I want to judge whether it is a good key."}
ask(f"/api/lessons/{main}/answer", body)
answered = time.time()
b, l = until(main, teachers(q["n"] + 1))
tell("the lesson's next block", after=round(time.time() - answered, 1), kind=b["kind"])
n = ask(f"/api/lessons/{t}")["n"]
ask(f"/api/lessons/{t}/note", {"text": "That changes what I want from the lesson: I had taken the hash for the text itself. Please put this on its plan."})
wrote = time.time()
end = time.time() + 120
while time.time() < end and not (put := ask(f"/api/lessons/{main}")["tangents"][0])["label"]:
    time.sleep(0.5)
tell("on the plan", after=round(time.time() - wrote, 1), label=put["label"])
l = ask(f"/api/lessons/{main}")
if l["open"]:
    q = next(b for b in l["blocks"] if b["n"] == l["open"])
    ask(f"/api/lessons/{main}/answer", {"to": q["n"], "dont_know": True, "thinking": "Let us go on to the plan."})
    b, l = until(main, teachers(l["n"] + 1))
    tell("the lesson goes on after it was told of the tangent", kind=b["kind"])
tell("sessions", lesson=main, tangent=t, stage=l["stage"])
