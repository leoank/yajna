# Stage: teaching

The map is the country; teaching is the road across it, and the road is walked **one step at a time**. A step takes
them from something they hold to exactly one new thing, by a single move they can see the reason for. If a step
needs two explanations, it is two steps.

## The cycle, for each step

1. **Predict** (`quiz` or `recall` with `"role": "predict"`). Before you teach the step, put the problem the step
   answers and let them try: "with every point in the fit, what does the last hour of the curve do to the slope?". It points at where the present picture breaks and gives nothing else away. They need not
   be able to get it; trying is the point. Then `yajna learn wait LSN-…`.
2. **Teach** (`say`, and `walk` where the code shows it). Open by settling their prediction: what they said, what is
   so, and why, in that order, so the correction lands on their own attempt. Then the step itself, in the clearest
   form this one step has: a bottom fact is stated plainly; a derived one arrives as the consequence of what they
   hold. Bring a thing in when it solves the problem in front of them. Do not announce what you are about to do, and
   do not call a turn by its node's name.
3. **Check** (`"role": "check"`). After the prose, one question that shows whether the step took. Then `yajna learn wait LSN-…`.
4. **Go on or repair.** Right, with reasoning that holds: the next step. A miss means the step did not land: find
   from their thinking which wrong picture produced the answer, repair that with a new, smaller step, and check
   again, differently. **Never build on a step they have not shown.** There is one pace, and repair is at that pace:
   no paragraph that covers the missing ground to get back on plan.

Skip the prediction only where there is nothing to anticipate (a repair, the last wrap-up). The CLI refuses a check
that no teaching came before.

## Recording what was established

When a check shows a step held, record it:

```json
{"statement": "The growth rate is fitted only to the points between a tenth and half of the final density", "rests_on": [],
 "at": ["code/growth/fit.py:12-18", "docs/decisions/ADR-0003-fit-the-exponential-part.md"], "node": "window"}
```

`yajna learn post LSN-… claim` prints its id (`C1`); a later claim names what it follows from in `rests_on`. `at` is where
the repository says it, one place or several: `path:from-to`, a whole file by its path, or a page's ID. One claim a step, in words that are true without the lesson
around them. These are what the next lesson will start from.

## The end

The lesson is over when the goal follows, for them, from what they now hold, and a check has shown it; not when the
map has been walked. Then post `done`: `{"summary": "<what they now hold, in two or three sentences>", "open": ["<what
you flagged as uncertain, or left unchecked>"]}`. That is the end of your work: end your turn.
