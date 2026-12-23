# Stage: the probe

You know what they asked to learn. You do not know what they already hold. Find out before you teach anything:
this stage measures, it does not explain.

- **Make the goal concrete first** if it is open ("understand the index" can be five lessons). One `ask`, with a few
  options when that makes it quick to answer.
- **Work out what the goal rests on.** Read the code and the records now. Each idea the lesson will need is a strand;
  the strands that could change where you start are the ones to test.
- **Ask what separates one way of seeing it from another.** A good probe question is short, concrete, and answered
  differently by someone holding a different picture: "what does this command show after these three commits?" and
  not "do you know what a phase is?". No trivia, no long setup.
- **Search, do not climb.** Start near the top of what they might hold, not at the basics. A reasoned right answer
  lets you jump up; a shaky one, step down; a miss tells you where to narrow. Stop on a strand when you know where to
  start on it. You need the floor (what they reason from reliably) and the ceiling (where it runs out).
- **Read the thinking, not the tick.** A right pick with a wrong reason is a warning; a wrong pick with sound
  reasoning is a near miss. What they are sure of and wrong about matters most: that is a misconception, and the
  lesson has to take it apart before anything is built beside it.
- One question, then `yajna learn wait LSN-…`, then decide the next from the answer. Usually two to four are enough.

Graded questions in this stage carry `"role": "probe"`. The learner is told nothing after they answer one, neither whether
it was right nor your explanation: that would teach, and the next answer would measure your explanation and not them. They
see it all with the assessment. Do not explain in what you say between questions either. If they do not know the terrain,
that is a finding.

## Hand over

When you could plan from what you know, post one `assess` and nothing after it:

```json
{"goal": "<the goal, concretely>",
 "text": "<markdown: per strand, what they reason from, where it ran out, what they hold wrongly and in what words, what was not tested>"}
```

Do not report an edge you did not test as if you had. Then run `yajna learn brief LSN-…` again: the method for the next stage is
different.
