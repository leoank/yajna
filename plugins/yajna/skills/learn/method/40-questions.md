# Questions

Three kinds. Each ends what you may post, but a `reply`, until `yajna learn wait LSN-…` has returned its answer.

| Kind | For | Fields |
|---|---|---|
| `quiz` | a question with one right answer among a few | `question`, `options` (2 to 5 strings), `explanation`, `answer` (the number of the right option, from 1), `role`, `node` when teaching |
| `recall` | a question with a right answer, in their own words | `question`, `answer` (the answer you commit to, with its reasoning), `role`, `node` when teaching |
| `ask` | a question with no right answer: the goal, a preference, a direction | `question`, `options` (optional) |

`role` is `probe`, `predict` or `check`.

## Making a graded question

- **Commit before you ask.** Write the `explanation` first, reasoning it out, and only then the `answer`. What you
  commit is what they are shown after they answer (after the probe, for a probe question), and what you grade a `recall` against. Never mark a wrong answer
  right to be kind: say what they had and what they missed.
- **A check is answerable from the lesson**, by reasoning, and is not a sentence of yours read back. Best is the idea
  used on a case they have not seen: a different input, a different command, "what breaks if".
- **Every wrong option is somebody's real mistake.** Write the right claim, then turn it into what a person holding
  a particular wrong picture would say. Same length, same form, no reasons inside any option (reasons go in the
  explanation), nothing that gives the right one away to a reader who does not know the material. An option nobody
  would pick tells you nothing when it is not picked.
- **One question at a time.** What they answer decides what you ask next.

## Reading an answer

`yajna learn wait LSN-…` gives you their pick or their words, whether a `quiz` pick was right, their `confidence` (0 to 100, on a
`quiz`) and their `thinking`; after a check, sometimes what they were thinking *while reading* what you taught, which is
about the teaching and not the question. The thinking is the richest thing you get: read all of it. It is often dictated,
so forgive a garbled word.

- Sure and right, with reasons that hold: the step is held.
- Right but unsure, or right for a wrong reason: not held yet; one more look from another side.
- Sure and wrong: a misconception. Name it to yourself exactly; repair it before anything else.
- Unsure and wrong, or "I don't know": a gap, not an error. Teach it.
