#!/usr/bin/python3
"""Offline Copilot 1.0.128 stand-in. No network, no credentials."""
import json
import os
from datetime import datetime, timezone
from pathlib import Path
import sys
import time
from uuid import uuid4

args = sys.argv[1:]
if args == ["--version"]:
    print("GitHub Copilot CLI 1.0.128.")
    sys.exit()
if "--headless" in args:
    assert "--stdio" in args and "--no-auto-update" in args and "-p" not in args
    source = sys.stdin.buffer
    length = int(source.readline().split(b":")[1])
    assert source.readline() == b"\r\n"
    request = json.loads(source.read(length))
    assert request["params"] == {}
    state = Path(os.environ["HOME"]) / "copilot-signed-out"
    auth = ({"isAuthenticated": False, "statusMessage": "Not authenticated"} if state.exists()
            else {"isAuthenticated": True, "authType": "user", "login": "sample"})
    if request["method"] == "account.logoutCurrent":
        assert Path(__file__).parent.parent == state.parent
        state.touch()
    result = {
        "auth.getStatus": auth,
        "models.list": {"models": [
            {"id": "sample-2", "name": "Sample", "supportedReasoningEfforts": ["low", "high"],
             "defaultReasoningEffort": "low"},
            {"id": "blocked", "name": "Disabled", "policy": {"state": "disabled"}}]},
        "account.getQuota": {"quotaSnapshots": {
            "chat": {"remainingPercentage": 60}, "completions": {"isUnlimitedEntitlement": True}}},
        "account.logoutCurrent": True,
    }[request["method"]]
    answer = json.dumps(dict(jsonrpc="2.0", id=request["id"], result=result))
    print(f"Content-Length: {len(answer)}\r\n\r\n{answer}", end="", flush=True)
    sys.exit()

assert args[args.index("--output-format") + 1] == "json"
assert all(flag in args for flag in ["-s", "--no-ask-user", "--no-custom-instructions",
           "--disable-builtin-mcps", "--disallow-temp-dir", "--sync-session=off", "--deny-tool", "shell"])
assert not any(flag.startswith("--allow-all") for flag in args)
assert not os.environ.get("COPILOT_ALLOW_ALL") and not os.environ.get("COPILOT_ASSISTED_APPROVAL")
assert os.environ["COPILOT_DISABLE_RESUME_AUTO_CD"] == "1"
assert os.environ["COPILOT_HOME"] == "/tmp/desk/.copilot"
text = sys.stdin.read()
assert text and text not in args
word = text.split()[0].lower()
if word == "startup":
    print("No authentication information found. PRIVATE_DIAGNOSTIC")
    sys.exit(1)
task = "--allow-tool" in args
sid = "bf98d735-" + str(uuid4())[9:]  # A recognizable private prefix, unique per task.
calls = 0
parent = None


def stamp():
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")


def emit(event, **data):
    global parent
    current = str(uuid4())
    print(json.dumps(dict(type=event, data=data, id=current, timestamp=stamp(), parentId=parent)), flush=True)
    parent = current


def use(name, path):
    global calls
    calls += 1
    ident = f"call_{calls}"
    params = {"path": path, "file_text": "PRIVATE_TOOL_ARGUMENT"}
    emit("assistant.message", messageId=ident, content="", toolRequests=[
        dict(name=name, toolCallId=ident, arguments=params)])
    emit("tool.execution_start", toolName=name, toolCallId=ident, arguments=params)
    time.sleep(.15)
    edits = [] if name == "view" else [{"path": str(Path("/tmp/project") / path), "kind": name}]
    emit("tool.execution_complete", toolCallId=ident, success=True,
         result={"content": "PRIVATE_TOOL_RESULT"}, fileEdits=edits)


if task:
    journal = Path(os.environ.get("DESK_TEST_SESSION_STATE", "/tmp/desk/.copilot/session-state"))
    if "DESK_TEST_SESSION_STATE" not in os.environ:
        # The browser test uses real Bubblewrap. Check both mount boundaries.
        assert Path.cwd() == Path("/tmp/project")
        assert not os.access(".git", os.W_OK)
        assert not os.access(Path(__file__).parent, os.W_OK)
if "--resume" in args:
    sid = args[args.index("--resume") + 1]
    assert task and sid.startswith("bf98d735-") and (journal / sid).is_dir()
    emit("session.resume", eventCount=8)
else:
    if task:
        (journal / sid).mkdir()
    emit("session.start", sessionId=sid, producer="copilot-agent", version=1,
         copilotVersion="1.0.128", startTime=stamp())
emit("user.message", content=text, messageId=str(uuid4()))
reply = 'Done. <img src=x onerror="document.title=\'markup ran\'"> **bold** and `code`.'
if task:
    assert Path(".git").is_file()
    assert "write(/tmp/project/**)" in args and "write" not in args
    assert "read(.env)" in args and "write(.env)" in args
    assert "builtin:create" in args and "builtin:edit" in args and "builtin:view" in args
    assert "builtin:bash" not in args and "write(.git)" in args
    if word in ("write", "fix", "more") and Path("working").exists():
        assert "--model" in args
    if "--model" in args:
        assert args[args.index("--model") + 1] == "sample-2"
        assert args[args.index("--reasoning-effort") + 1] == "high"
    if word in ("fix", "more") or text.startswith("change after restart") or text == "change":
        assert "--resume" in args
    if word == "pair":
        Path("greeting.txt").write_text("hello world\n")
        Path("other.txt").write_text("second\n")
        use("create", "other.txt")
    elif word == "write":
        assert not Path(".env").exists()
        Path("greeting.txt").write_text("hello\n")
        use("create", "/tmp/project/greeting.txt")
        if Path("working").exists():
            Path(".env").write_text("PRIVATE")
    elif word == "fix":
        assert Path("greeting.txt").read_text() == "hello\n"
        Path("greeting.txt").write_text("hello world\n")
        use("edit", str(Path.cwd() / "greeting.txt"))
        reply = "Received the failing output." if "grep" in text or "check failed" in text else "No output received."
    elif word == "loop":
        for _ in range(5):
            use("edit", "same.txt")
        time.sleep(60)
    elif word == "change":
        Path("plan.txt").write_text("redirected\n")
        use("create", "plan.txt")
    elif word == "wait":
        use("view", "README.md")
        time.sleep(60)
else:
    assert "--available-tools=" in args and "read" in args and "write" in args
    assert not Path(".git").exists() and "--resume" not in args
    directory = Path(__file__).parent
    if text.startswith("Synthetic Copilot"):
        with (directory / "copilot.txt").open("a") as log:
            print(json.dumps(text), file=log)
    if directory.name == "tools":
        with (directory / "calls").open("a") as log:
            print(json.dumps(["copilot", text]), file=log)
    if word == "wait":
        time.sleep(60)
    if word == "flood":
        print("X" * 520000)
        sys.exit(1)
    reply = "copilot independent answer"
    if "Fix this empty CSV" in text:
        reply = 'writer.writerow(["id", "name"])\nwriter.writerows(rows)'
    if "config.json" in text:
        reply = '{"rate":3}'

code = 0
if word in ("limit", "usage-test", "auth"):
    code = 1
    emit("session.error", errorType="authentication" if word == "auth" else "quota",
         statusCode=401 if word == "auth" else 402,
         message=("No authentication information found" if word == "auth"
                  else "No remaining quota for premium requests") + " PRIVATE_DIAGNOSTIC")
else:
    emit("assistant.message_start", messageId="final", phase="final_answer")
    emit("assistant.message_delta", messageId="final", deltaContent=reply)
    emit("assistant.message", messageId="final", model="sample-2", phase="final_answer",
         content=reply, toolRequests=[], reasoningText="PRIVATE_REASONING")
    emit("assistant.turn_end", turnId="0")
    emit("session.usage_checkpoint", totalNanoAiu=0, totalPremiumRequests=1,
         modelCacheState=[], promptCacheBreakState=[])
print(json.dumps(dict(type="result", timestamp=stamp(), sessionId=sid, exitCode=code,
                      usage={"premiumRequests": 1, "totalApiDurationMs": 50,
                             "sessionDurationMs": 150, "codeChanges": {}})))
sys.exit(code)
