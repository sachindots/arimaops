#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Runs inside the agent's container before its CLI: makes sure the project's shared repository and this agent's
# checkout exist, then starts the CLI there. It runs here, never in HQ, because agents can write the repository
# (hooks, filters), and whatever it holds must only ever run with an agent's rights.
set -eu
if command -v git >/dev/null 2>&1; then
  repo="$ARIMA_CODE/repo"
  mkdir -p "$ARIMA_CODE/trees"
  # One agent at a time: several may start together.
  exec 9>"$ARIMA_CODE/.lock"
  flock 9
  if [ ! -d "$repo/.git" ]; then
    rm -rf "$repo.new"
    if [ -n "${ARIMA_REPO_URL:-}" ]; then
      if ! git clone -q -- "$ARIMA_REPO_URL" "$repo.new"; then
        echo "ArimaOps couldn't clone $ARIMA_REPO_URL. Check Settings, GitHub repo, and the project's GitHub token and network mode."
        sleep 60
        exit 1
      fi
    else
      git init -q -b main "$repo.new"
    fi
    git -C "$repo.new" rev-parse -q --verify HEAD >/dev/null ||
      git -C "$repo.new" -c user.name=ArimaOps -c user.email=hq@arima.local commit -q --allow-empty -m "Start the project"
    # Replaces only an empty folder: files someone put there are never overwritten.
    if [ -d "$repo" ]; then rmdir "$repo"; fi
    mv "$repo.new" "$repo"
  fi
  if [ "$ARIMA_CHECKOUT" != "$repo" ] && [ ! -e "$ARIMA_CHECKOUT/.git" ]; then
    git -C "$repo" worktree prune
    if git -C "$repo" show-ref -q --verify "refs/heads/$ARIMA_BRANCH"; then
      git -C "$repo" worktree add -q "$ARIMA_CHECKOUT" "$ARIMA_BRANCH"
    else
      git -C "$repo" worktree add -q -b "$ARIMA_BRANCH" "$ARIMA_CHECKOUT"
    fi
  fi
  exec 9>&-
  cd "$ARIMA_CHECKOUT"
fi
exec "$@"
