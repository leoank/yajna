# The code is in the lesson

They are learning a codebase that is on disk beside you, so show it instead of describing it.

- **`walk`** puts a stretch of a real file beside your words: `{"path": "code/growth/fit.py", "lines": "12-18",
  "text": "<what to see in it, naming the lines that matter>", "node": "window"}`. The app shows the lines as they are
  now, numbered. Keep it to what one step needs, a screen or less, 80 lines at most; say what to look at. Read the file first: the CLI
  refuses lines that are not there.
- A page of the notebook (an experiment, a phase, a session) is linked by its ID in double brackets, `[[EXP-…]]`, anywhere
  in your text. A decision record is a file and not a page: name it by its path or its number alone, without brackets. A
  file is `path` or `path:line` in a code span.
- Structure, flow or a sequence of commits is a ```mermaid block in a `say`. Use one when the shape is the point.
- Text renders as markdown. A callout, `> [!IMPORTANT]`, is for the one statement a step turns on, and for nothing
  else.
