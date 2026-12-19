#!/bin/bash
# Only for the disposable Rust/stdio fixtures. The browser suite uses real bwrap.
set -eu
[[ "$*" == *"--die-with-parent --unshare-pid --ro-bind / /"* ]]
[[ "$*" == *"--tmpfs /tmp"* ]]
if [[ "$*" == *"--allow-tool "* ]]; then
    export DESK_TEST_SESSION_STATE="${PWD%/*}/.copilot-sessions"
    [[ "$*" == *"--bind $DESK_TEST_SESSION_STATE /tmp/desk/.copilot/session-state"* ]]
    [[ "$*" == *"--bind $PWD /tmp/project --ro-bind $PWD/.git /tmp/project/.git"* ]]
else
    [[ "$*" == *"--ro-bind $PWD /tmp/project"* ]]
fi
[[ "$*" == *"--chdir /tmp/project -- "* ]]
while [[ "$1" != -- ]]; do shift; done
shift
[[ "$1" == "${0%/*}/copilot" ]]
exec "$@"
