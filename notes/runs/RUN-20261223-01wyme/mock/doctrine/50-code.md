# The code is in the lesson

They are learning a codebase that is on disk beside you, so show it instead of describing it.

- **`walk`** puts a stretch of a real file beside your words: `{"path": "tools/yajna/src/phase.rs", "lines": "120-148",
  "text": "<what to see in it, naming the lines that matter>", "node": "claims"}`. The app shows those lines as they
  are now. Keep it to what one step needs, a screen or less; say what to look at. Read the file first: the CLI
  refuses lines that are not there.
- A decision, an experiment or a phase is linked by its ID in double brackets, `[[ADR-0047]]`, anywhere in your
  text; a file as `path:line`.
- Structure, flow or a sequence of commits is a ```mermaid block in a `say`. Use one when the shape is the point.
- Text renders as markdown. A callout, `> [!IMPORTANT]`, is for the one statement a step turns on, and for nothing
  else.
