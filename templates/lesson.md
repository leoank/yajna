---
id: $id
type: lesson
schema_version: 1
title: $title
asks: $asks                # what the learner asked; with found:, its line in lists
found: null               # what is held now, in one line, written when it is done
kind: $kind               # teach | practice | tangent
status: waiting           # waiting | open | done | abandoned
project: $project
parent: $parent           # for a tangent: the lesson it went off from
from: $from               # and the block of it, B12
about: $about             # the pages it is about
sources: $sources         # the files it is about, from the repo root
claims: $claims           # the claims of earlier lessons it is about
range: $range             # for a lesson on a change: {base: <sha>, head: <sha>}
learner: $learner
teacher: null             # agent:<name>, once a session has attached
harness: null
session_id: null          # the harness's session, so the lesson can be sent back to it
host: null
started: null
finished: null
created: $created
author: $author
---

## Goal
$goal

## Assessment

## Plan

## Claims

## Open
