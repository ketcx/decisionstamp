#!/usr/bin/env python3
"""A tiny agent that speaks the Agent Client Protocol. It asks for one permission and obeys."""

import json
import sys


def send(**message):
    print(json.dumps({"jsonrpc": "2.0", **message}), flush=True)


def read():
    return json.loads(sys.stdin.readline())


print("a line that is not JSON", flush=True)
for line in sys.stdin:
    request = json.loads(line)
    method, number = request["method"], request["id"]
    if method == "initialize":
        # The client must refuse what it does not support, not hang.
        send(id="x", method="fs/read_text_file", params={})
        assert read()["error"]["code"] == -32601
        send(id=number, result={"protocolVersion": 1})
    elif method == "session/new":
        send(id=number, result={"sessionId": "s1"})
    elif method == "session/prompt":
        # A request from a session the client did not start. The person must not see it as their own.
        send(id="p0", method="session/request_permission", params={
            "sessionId": "someone-else",
            "toolCall": {"toolCallId": "t0", "title": "Other session", "rawInput": {"CommandLine": "ls"}},
            "options": [
                {"kind": "allow_once", "optionId": "once", "name": "Once"},
                {"kind": "reject_once", "optionId": "no", "name": "No"},
            ],
        })
        assert read()["result"]["outcome"]["optionId"] == "no"
        send(id="p1", method="session/request_permission", params={
            "sessionId": "s1",
            "toolCall": {"toolCallId": "t1", "title": "Run command", "rawInput": {"CommandLine": "rm notes.txt"}},
            "options": [
                {"kind": "allow_always", "optionId": "always", "name": "Always"},
                {"kind": "allow_once", "optionId": "once", "name": "Once"},
                {"kind": "reject_once", "optionId": "no", "name": "No"},
            ],
        })
        choice = read()["result"]["outcome"]["optionId"]
        send(method="session/update", params={"update": {
            "sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": f"You chose {choice}"},
        }})
        send(id=number, result={"stopReason": "end_turn"})
