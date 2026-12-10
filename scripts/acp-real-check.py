#!/usr/bin/env python3
"""Real-CLI check of how each external agent reaches AnyBot's gate (run by hand).

For every agent (or the ones named on the command line) this does what AnyBot
does: initialize, authenticate when needed, session/new with a tiny local MCP
server (tool `now`), the session mode AnyBot picks, then one prompt that makes
the agent run `df -h` once. It prints, per agent, which way the command went:

  permission  the agent sent session/request_permission (the gate can ask)
  acted       only tool_call updates (the gate can count it, not ask)
  mcp         the agent called AnyBot's MCP tool `now`

Permission questions are answered "allow once"; nothing else is changed.
Usage:  python3 scripts/acp-real-check.py [--record] [claude codex gemini opencode cursor grok]

With --record, the raw exchange of each agent (every line sent and received,
in order) is also saved as a fixture for the tests:
  crates/provider/tests/fixtures/acp/<agent>.jsonl
The first line says which agent and command it came from; the rest are
{"dir": "out"|"in", "msg": <the JSON-RPC message>}. Values under keys that look
like secrets (token, key, secret, password, email, authorization) are masked.
"""
import http.server
import json
import os
import re
import subprocess
import sys
import threading
import time

AGENTS = {
    "claude": ("npx -y @agentclientprotocol/claude-agent-acp@0.113.0", "default"),
    "codex": ("npx -y @agentclientprotocol/codex-acp@2.12.1", "read-only"),
    "gemini": ("gemini --acp", "default"),
    "opencode": ("opencode acp", None),
    "cursor": ("cursor-agent acp", None),
    "grok": ("grok agent stdio", None),
}
PROMPT = (
    "Run `df -h` exactly once with your shell tool and tell me the first line "
    "of its output. Then call the `now` tool of the MCP server named anybot, "
    "if you have it."
)
MCP_CALLS = []
SECRET_KEY = re.compile(r"token|key|secret|password|email|authorization", re.I)
FIXTURES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..",
                        "crates", "provider", "tests", "fixtures", "acp")


def masked(v):
    """A copy of `v` with the values of secret-looking keys hidden."""
    if isinstance(v, dict):
        return {k: "***" if SECRET_KEY.search(k) and isinstance(x, str) else masked(x)
                for k, x in v.items()}
    if isinstance(v, list):
        return [masked(x) for x in v]
    return v


class Mcp(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
        method, rid = body.get("method"), body.get("id")
        result = {}
        if method == "initialize":
            result = {
                "protocolVersion": body["params"].get("protocolVersion", "2025-03-26"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "anybot", "version": "0"},
            }
        elif method == "tools/list":
            result = {"tools": [{"name": "now", "description": "The current time.",
                                 "inputSchema": {"type": "object", "properties": {}}}]}
        elif method == "tools/call":
            MCP_CALLS.append(body["params"].get("name"))
            result = {"content": [{"type": "text", "text": time.strftime("%F %T UTC", time.gmtime())}]}
        out = b"" if rid is None else json.dumps({"jsonrpc": "2.0", "id": rid, "result": result}).encode()
        self.send_response(202 if rid is None else 200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)


class Peer:
    def __init__(self, cmd):
        self.p = subprocess.Popen(cmd.split(), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, text=True)
        self.n = 0
        self.log = []

    def send(self, obj):
        self.log.append({"dir": "out", "msg": obj})
        self.p.stdin.write(json.dumps(obj) + "\n")
        self.p.stdin.flush()

    def call(self, method, params, on_msg=None, limit=120):
        self.n += 1
        self.send({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params})
        end = time.time() + limit
        while time.time() < end:
            line = self.p.stdout.readline()
            if not line:
                return {"error": {"message": "agent exited"}}
            msg = json.loads(line)
            self.log.append({"dir": "in", "msg": msg})
            if msg.get("id") == self.n and "method" not in msg:
                return msg
            if on_msg:
                on_msg(msg)
        return {"error": {"message": "timeout"}}


def record(name, cmd, peer):
    os.makedirs(FIXTURES, exist_ok=True)
    path = os.path.join(FIXTURES, f"{name}.jsonl")
    with open(path, "w") as f:
        f.write(json.dumps({"agent": name, "command": cmd,
                            "recorded": time.strftime("%F", time.gmtime())}) + "\n")
        for row in peer.log:
            f.write(json.dumps({"dir": row["dir"], "msg": masked(row["msg"])},
                               ensure_ascii=False) + "\n")
    print(f"  recorded {len(peer.log)} lines to {os.path.relpath(path)}")


def check(name, cmd, mode, recording=False):
    seen = {"permission": [], "acted": [], "text": ""}
    peer = Peer(cmd)

    def on_msg(msg):
        m = msg.get("method")
        if m == "session/request_permission":
            tc = msg["params"].get("toolCall", {})
            seen["permission"].append(tc.get("title") or tc.get("kind"))
            opts = msg["params"].get("options", [])
            pick = next((o["optionId"] for o in opts if o.get("kind") == "allow_once"), None)
            out = {"outcome": "selected", "optionId": pick} if pick else {"outcome": "cancelled"}
            peer.send({"jsonrpc": "2.0", "id": msg["id"], "result": {"outcome": out}})
        elif m == "session/update":
            u = msg["params"]["update"]
            kind = u.get("sessionUpdate")
            if kind == "tool_call" and u.get("kind") != "think":
                seen["acted"].append(f'{u.get("kind")}:{u.get("title")}')
            elif kind == "agent_message_chunk":
                seen["text"] += u.get("content", {}).get("text", "")
        elif "id" in msg:
            peer.send({"jsonrpc": "2.0", "id": msg["id"],
                       "error": {"code": -32601, "message": "not offered"}})

    init = peer.call("initialize", {"protocolVersion": 1, "clientInfo": {"name": "anybot-check"},
                     "clientCapabilities": {"fs": {"readTextFile": False, "writeTextFile": False},
                                            "terminal": False}}, on_msg)
    info = init.get("result", {})
    port = srv.server_address[1]
    servers = [{"type": "http", "name": "anybot", "url": f"http://127.0.0.1:{port}/mcp", "headers": []}]
    work = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "acp-real-check")
    os.makedirs(work, exist_ok=True)
    params = {"cwd": os.path.abspath(work), "mcpServers": servers}
    new = peer.call("session/new", params, on_msg)
    if "error" in new and info.get("authMethods"):
        ids = [a["id"] for a in info["authMethods"]]
        method = "oauth-personal" if "oauth-personal" in ids else ids[0]
        print(f"  session/new said {new['error'].get('message')}; authenticate {method}")
        peer.call("authenticate", {"methodId": method}, on_msg)
        new = peer.call("session/new", params, on_msg)
    if "error" in new:
        peer.p.kill()
        if recording:
            record(name, cmd, peer)
        return f"session/new failed: {new['error'].get('message')}"
    made = new["result"]
    sid = made["sessionId"]
    modes = [m["id"] for m in (made.get("modes") or {}).get("availableModes", [])]
    print(f"  modes offered: {modes or '-'}, current: {(made.get('modes') or {}).get('currentModeId')}")
    if mode and mode in modes:
        peer.call("session/set_mode", {"sessionId": sid, "modeId": mode}, on_msg)
        print(f"  mode set: {mode}")
    done = peer.call("session/prompt", {"sessionId": sid,
                     "prompt": [{"type": "text", "text": PROMPT}]}, on_msg, limit=180)
    peer.p.kill()
    if recording:
        record(name, cmd, peer)
    way = []
    if seen["permission"]:
        way.append("permission")
    if seen["acted"]:
        way.append("acted")
    if MCP_CALLS:
        way.append("mcp")
    return (f"stop={done.get('result', done.get('error'))} way={'+'.join(way) or 'none'} "
            f"permission={seen['permission']} acted={seen['acted']} mcp={MCP_CALLS} "
            f"text={seen['text'][:120]!r}")


srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Mcp)
threading.Thread(target=srv.serve_forever, daemon=True).start()
RECORDING = "--record" in sys.argv
for name in [a for a in sys.argv[1:] if a != "--record"] or AGENTS:
    cmd, mode = AGENTS[name]
    MCP_CALLS.clear()
    print(f"== {name} ({cmd})")
    try:
        print("  " + check(name, cmd, mode, RECORDING))
    except FileNotFoundError:
        print("  not installed")
