import json
import sys
from urllib.parse import quote

# The query is the one argument. It is empty right after the keyword.
query = sys.argv[1] if len(sys.argv) > 1 else ""

# Standard output must be UTF-8 JSON, whatever the console uses.
sys.stdout.reconfigure(encoding="utf-8")

if not query.strip():
    items = [
        {"title": "Type your words after “py”",
         "subtitle": "For example: py good morning",
         "action": {"type": "copy", "value": "py good morning"}},
    ]
else:
    items = [
        {"title": f"Copy “{query}”", "subtitle": "to the clipboard",
         "action": {"type": "copy", "value": query}},
        {"title": f"Search the web for “{query}”",
         "subtitle": "opens your browser",
         "action": {"type": "open_url",
                    "value": "https://duckduckgo.com/?q=" + quote(query)}},
    ]
print(json.dumps({"version": 1, "items": items}))
