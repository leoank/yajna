---
id: PHS-20261225-rn5am7
type: phase
schema_version: 1
title: "Learn 3b: what ank found in their first lesson: tangents, the graph, the layout, peeking"
project: PRJ-0001
status: active
since: 1523b1901578d5e456d096380ff7aa50a6a554d7
until: null               # the commit it finished at: yajna phase done
commits: [7c8d17a075cb405a7447031789854c6d4c7c8bcc, 30c71e521821c51b27b85d8c18f1b8a1232086c4, fd44105dbed7d0ff41ee40207edcc43387fde15e, 7101437906eb12d4c755a4dd9f2f1665e2f92737, 05bdc65563259ff706b151524403dc60a2aadf49, 667527d1ca66c06fd0c749b0f30a6f6721fcebfb, cd8ec53bed209681a4c7ca139a22c845eab24707, 21b54ded70575f8e1ad223aab1283fcbb481ba24]
created: 2026-12-25
author: agent:claude
tags: []
---

## Goal
ank took the first lesson in the app and said what was wrong with it and what was missing. This phase answers that, before the plan's
phase 4 is thought of. What ank asked for above all is a tangent: to ask about something beside the lesson without disturbing it, with a
teacher who knows the lesson, and to have it on the lesson's map when it grew.

## Progress
- [x] The diagrams are drawn every time: React set the same HTML again at each render and undid them. `checks.screens` draws one, has the
      lesson drawn again and looks
- [x] The first questions are told together when they are over, with the teacher's notes, and say so before; that nothing is told
      between them is meant, and ank chose to keep it (2026-12-25)
- [x] How sure you are: a slider with words, hollow until it is touched
- [x] One box for what you are thinking, not two
- [x] A tangent is a lesson forked from the lesson (ADR-0065, [[EXP-20261225-rnewsb]]), talked through beside it, and put on the plan when it grew,
      by its teacher or by hand; the lesson's teacher is told with the next answer
- [x] The lesson laid out anew: it opens where you left off, in parts that fold, the question at its end and nothing over the text
- [x] A look at a linked page or file without leaving the page: a card on hover, kept open beside the page; in a lesson, a click
- [x] A tangent in a real lesson, on the real hub ([[RUN-20261225-sfcx6a]])
- [ ] Verified: ank goes off on a tangent, on a desktop and on a phone, and reads a lesson in the new layout

## Notes
- The tangent's teacher is a fork of the session, as ank decided. The driver's `fork` keeps the mode of the session it comes from.
- *Ask about this* offers both: a tangent, or one answer in the lesson, as before. The second is for a word that needs a sentence.
- On a phone a link outside a lesson opens as it did: there is no hover there, and a tap that did not follow a link would surprise.
- Nobody has to end a tangent: it stays listed under the map, and its session rests, unless the learner says that they have what they wanted.
