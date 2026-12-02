"""Leantime JSON-RPC helper for the AnyBot2 supervisor.

The API key is read from ~/.config/anybot-dev/leantime.key (chmod 600) and is
never stored in this repo. Run with python3 -I.

  leantime.py ticket <id> <status> [append.html]      set status, optionally append to description
  leantime.py sub <parent> <subId> <status> <log.html|->  write a subtask log (after <hr>) and status
  leantime.py get <id>                                 print a ticket as JSON
  leantime.py wiki-get <articleId> <out.json>          save a wiki page for editing
  leantime.py wiki-put <in.json> <body.html>           write a wiki page body back

Usage from the AnyBot2 root: python3 -I scripts/leantime.py ...
Status: 3 新增, 4 進行中, 2 等待批准, 1 受阻, 0 完成. Project 2, milestone M1 = 68.
"""
import json, pathlib, subprocess, sys

URL = "http://10.0.0.25:8090/api/jsonrpc"
KEY = (pathlib.Path.home() / ".config/anybot-dev/leantime.key").read_text().strip()


def rpc(method, params):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "leantime.rpc." + method, "params": params})
    out = subprocess.run(
        ["curl", "-s", "-m", "30", "-X", "POST", URL, "-H", "Content-Type: application/json",
         "-H", "Authorization: Bearer " + KEY, "-d", "@-"],
        input=body.encode(), capture_output=True).stdout
    r = json.loads(out)
    return r.get("result", r.get("error"))


LIMIT = 65535  # Leantime keeps a description in a MySQL TEXT column; longer is cut off silently


def fits(text):
    n = len(text.encode())
    if n > LIMIT:
        sys.exit(f"too long: {n} bytes > {LIMIT}; Leantime would cut the end off. Shorten it first.")
    return text


def main(a):
    cmd = a[0]
    if cmd == "get":
        print(json.dumps(rpc("Tickets.getTicket", {"id": int(a[1])}), ensure_ascii=False, indent=1))
    elif cmd == "ticket":
        tid, vals = int(a[1]), {"status": int(a[2])}
        if len(a) > 3:
            t = rpc("Tickets.getTicket", {"id": tid})
            vals["description"] = fits((t["description"] or "") + open(a[3]).read())
        print(rpc("Tickets.patchTicket", {"id": tid, "values": vals}))
    elif cmd == "sub":
        parent, sid, st, lf = int(a[1]), int(a[2]), int(a[3]), a[4]
        t = rpc("Tickets.getTicket", {"id": sid})
        desc = t["description"] or ""
        if lf != "-":
            desc = desc.split("<hr>")[0] + "<hr>" + open(lf).read()
        print(rpc("Tickets.upsertSubtask", {"values": {"subtaskId": sid, "headline": t["headline"],
              "description": fits(desc), "status": st}, "parentTicket": parent}))
    elif cmd == "wiki-get":
        r = rpc("Wiki.getArticle", {"id": int(a[1]), "projectId": 2})
        json.dump(r, open(a[2], "w"), ensure_ascii=False)
    elif cmd == "wiki-put":
        r = json.load(open(a[1]))
        art = {k: r[k] for k in ("id", "title", "canvasId", "parent", "tags", "data", "status", "author")}
        art["description"], art["projectId"] = fits(open(a[2]).read()), 2
        print(rpc("Wiki.updateArticle", {"article": art}))
    else:
        print(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:] or ["help"])
