#!/bin/bash
set -eu
case "$1" in
--version) echo 90.2.0; exit;;
auth) echo '{"loggedIn":true}'; exit;;
login) exit;;
features) printf 'hooks stable true\nshell_tool stable true\nbrowser_use removed false\n'; exit;;
app-server)
 read -r init
 echo '{"id":1,"result":{}}'
 read -r ready
 read -r q
 if [[ $q == *model/list* ]]; then echo '{"id":2,"result":{"data":[{"id":"model","displayName":"Model"}]}}'
 else echo '{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":40}}}}'; fi
 exit;;
models) printf 'test\tTest\n'; exit;;
usage) echo '{"groups":[{"weekly":{"remainingFraction":0.5}}]}';exit;;
api) echo '{"quota_snapshots":{"chat":{"unlimited":true}}}';exit;;
esac
input=$(cat)
name=$(basename "$0")
if [[ $* == *"--include-partial-messages"* || $* != *"--json"* && $* != *"--verbose"* && $* != *"accept-edits"* ]]; then
 test ! -e .git
 case "$input" in
 flood*) head -c 520000 /dev/zero; exit;;
 limit*) echo "usage limit reached PRIVATE_DIAGNOSTIC";exit 1;;
 wait*) sleep 60;exit;;
 esac
 if [[ $name == agy ]]; then echo '{"event":"result","result":{"status":"SUCCESS","response":"agy answer"}}'
 elif [[ $name == claude ]]; then printf '%s' "$input" | python3 -c 'import json,sys;print(json.dumps(dict(type="result",subtype="success",result="claude answer "+sys.stdin.read())))'
 else printf '%s answer %s\n' "$name" "$input"; fi
 exit
fi
test -f .git
test -f working
case "$name" in
claude)
 [[ $* == *"Read,Edit,Write,Glob,Grep"* ]]
 echo '{"type":"system","subtype":"init","session_id":"private-session"}'
 echo '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t","name":"Write","input":{"file_path":"greeting.txt"}}]}}'
 if [[ "$input" == wait* ]]; then sleep 60; fi
 if [[ "$input" == Fix* ]]; then [[ "$input" == *"check failed"* ]]; fi
 if [[ "$input" == more* ]]; then [[ $* == *"--resume private-session"* ]]; fi
 echo hello >greeting.txt
 echo private > .env
 echo '{"type":"result","subtype":"success","result":"hello private-session","total_cost_usd":0.5,"usage":{"input_tokens":10,"cache_read_input_tokens":20,"output_tokens":3,"note":"PRIVATE"}}';;
codex)
 [[ $* == *"--disable hooks"* && $* != *"--disable shell_tool"* && $* != *"--disable browser_use"* ]]
 echo '{"type":"thread.started","thread_id":"private-thread"}'
 echo hello >greeting.txt
 echo '{"type":"item.completed","item":{"type":"agent_message","text":"done"}}'
 printf '{"type":"turn.completed","usage":{"input_tokens":100,"cached_input_tokens":60,"output_tokens":7}}';;
agy)
 [[ "$input" == *'"event":"user"'* && $* == *"--sandbox"* ]]
 echo '{"event":"init","conversation_id":"private-id"}'
 echo hello >greeting.txt
 echo '{"event":"result","result":{"status":"SUCCESS","response":"done"}}';;
esac
