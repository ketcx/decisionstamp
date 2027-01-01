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
