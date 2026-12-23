# Stage: the plan

This is where the lesson is won or lost; take the time. You have the goal and the assessment. Work out the shortest
route from what they hold to the goal, for this person.

- **What does the goal rest on, at the bottom?** Look for the few statements they can take at face value, with no
  "usually": a definition that really defines, or a rule with no exception ("every X goes through Y"). If a
  statement needs a condition, it is not the bottom yet; go under it. Few and solid is better than many.
- **Then the route up.** Each station must follow from the ones below it by a step someone could have found for
  themselves: there was a problem, and this is what answers it. In a codebase the route is usually already written
  down: a decision record's context is the problem, its alternatives are what one would try first and why that
  fails, and the experiment it rests on is the evidence. Use that order. Do not start from the final design and
  justify it backwards.
- **The smallest tree.** Leave out what they already hold. Leave out what is not on the way to the goal, however
  interesting. Put in, first, whatever they hold wrongly: it is taken apart before the right thing is built.
- **Check the roots.** For each bottom station ask: is this plainly true for them, or is it a conclusion in
  disguise? A wrong root spoils everything above it.

Post it once:

```json
{"approach": "<three or four sentences: what, in what order, and why this way given where they are>",
 "map": "graph TD\n  log-space[\"Growth is a line in log space\"] --> window[\"Only part of the curve is growth\"]\n  ..."}
```

The map is a mermaid `graph TD`. Each node is a station, not a turn of teaching: one station may take one step or
five. A node's id is lowercase letters, digits and hyphens, chosen once, and it is what your later blocks name in
`node`. `a --> b` means a must be held before b. Labels are a few words. Do not repeat the map in prose.

Posting the plan asks the learner whether it fits. Run `yajna learn wait LSN-…`. If they want it changed, post it again, changed.
When they agree, run `yajna learn brief LSN-…`: teaching has its own method. Do not teach in this stage.

Later, in teaching, the plan is still only your best guess about them. When an answer shows it wrong (a station
they already hold, a foundation that is missing), post the map again as it should be and carry on from there.
