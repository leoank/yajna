"""What a session did, from its Claude Code transcript: each tool call with the argument that says
what it was, and each thing the assistant said in the conversation. One JSON object a line."""
import json, sys

KEYS = ("command", "skill", "file_path", "pattern", "path", "description", "prompt")
for line in open(sys.argv[1]):
    try:
        m = json.loads(line).get("message") or {}
    except ValueError:
        continue
    if m.get("role") != "assistant" or not isinstance(m.get("content"), list):
        continue
    for c in m["content"]:
        if c.get("type") == "tool_use":
            i = c.get("input") or {}
            arg = next((str(i[k]) for k in KEYS if k in i), "")
            print(json.dumps({"tool": c.get("name"), "arg": arg[:400]}))
        elif c.get("type") == "text" and c.get("text", "").strip():
            print(json.dumps({"said": c["text"][:1200]}))
