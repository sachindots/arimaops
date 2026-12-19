#!/usr/bin/python3
"""Stand-in Claude CLI with the real event shapes. Never contacts anything. The first word picks the behaviour."""
import json, sys, time
from pathlib import Path

args = sys.argv[1:]
if args[:2]==["auth","status"]:
    print(json.dumps({"loggedIn":True}))
    sys.exit()
if args==["--version"]:
    print("9.9.9 (Claude Code)")
    sys.exit()
text = sys.stdin.read()
word = text.split()[0].lower()
calls = 0


def emit(**data):
    print(json.dumps(data),flush=True)


def use(name, **params):
    global calls
    calls += 1
    emit(type="assistant",message={"content":[{"type":"tool_use","id":str(calls),"name":name,"input":params}]})
    time.sleep(.15)
    emit(type="user",message={"content":[{"type":"tool_result","tool_use_id":str(calls),"is_error":False}]})


emit(type="system",subtype="init",session_id="session")
reply = "Done. <img src=x onerror=\"document.title='markup ran'\"> **bold** and `code`."
if word=="limit":
    emit(type="result",subtype="success",is_error=True,result="You've hit your limit · usage limit reached",session_id="session")
    sys.exit(1)
if word=="write":
    Path("greeting.txt").write_text("hello\n")
    use("Write",file_path=str(Path.cwd()/"greeting.txt"))
elif word=="fix":
    Path("greeting.txt").write_text("hello world\n")
    use("Edit",file_path=str(Path.cwd()/"greeting.txt"))
    reply = "Received the failing output." if "grep" in text else "No output received."
elif word=="wait":
    use("Read",file_path="README.md")
    time.sleep(60)
elif word=="loop":
    for _ in range(5):
        use("Edit",file_path="same.txt")
    time.sleep(60)
elif word=="change":
    Path("plan.txt").write_text("redirected\n")
    use("Write",file_path="plan.txt")
emit(type="assistant",message={"content":[{"type":"text","text":reply}]})
emit(type="result",subtype="success",is_error=False,result=reply,session_id="session")
