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
if "--permission-mode" in args and args[args.index("--permission-mode")+1]=="plan":
    # Planning must stay read-only: refuse unless the tool list has no write tools.
    assert args[args.index("--tools")+1]=="Read,Glob,Grep", args
    request = text.split("Request:\n")[-1]
    card = lambda i, title, brief, owns, after: {"id":i,"title":title,"brief":brief,"owns":owns,"reads":["README.md"],
        "acceptance":"The check passes.","after":after,"tier":"quick","agent":"Claude"}
    plan = {"goal":"A one-page resume website","questions":[],"assumptions":["The owner fills in real content later."],
        "decisions":["Plain HTML and CSS, no build step","Sections #about #experience #contact in index.html"],
        "check":"grep -q about index.html",
        "questions":[{"component":"ChoicePicker","label":"Which tone?","options":[{"label":"Formal","value":"formal"},{"label":"Friendly","value":"friendly"}]}],
        "looks":[{"name":"Calm","brief":"Single column, serif headings, sand #f4efe6 background."},
            {"name":"Bold","brief":"Dark #111 hero band with a 56px name, lime #c6f432 accents."}],
        "cards":[card(1,"Page and check script","Build index.html with the three sections.",["index.html"],[]),
        card(2,"Styling","Style the page in styles.css.",["styles.css"],[1]),
        card(3,"Contact links","Write the contact links in contact.html.",["contact.html"],[1])]}
    reply = "I could not settle on a plan." if "garbled" in request else "Here is the plan.\n```json\n"+json.dumps(plan)+"\n```"
    use("Read",file_path="README.md")
    emit(type="assistant",message={"content":[{"type":"text","text":reply}]})
    emit(type="result",subtype="success",is_error=False,result=reply,session_id="session")
    sys.exit()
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
elif word=="build":
    Path("index.html").write_text("<section id=about>about</section><section id=experience></section><section id=contact></section>\n")
    use("Write",file_path=str(Path.cwd()/"index.html"))
elif word=="style":
    Path("styles.css").write_text("body{margin:0}\n")
    use("Write",file_path=str(Path.cwd()/"styles.css"))
elif word=="ask":
    use("Read",file_path="README.md")
    pick = {"id":"root","component":"ChoicePicker","label":"Which layout?","options":[{"label":"One page","value":"one"},{"label":"Two pages","value":"two"}],"value":[]}
    reply = "Read the README.\n\n```a2ui\n"+json.dumps(pick)+"\n```"
elif word=="change":
    Path("plan.txt").write_text("redirected\n")
    use("Write",file_path="plan.txt")
emit(type="assistant",message={"content":[{"type":"text","text":reply}]})
emit(type="result",subtype="success",is_error=False,result=reply,session_id="session")
