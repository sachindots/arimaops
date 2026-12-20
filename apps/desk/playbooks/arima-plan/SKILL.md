---
name: arima-plan
description: Use before a build request that may need more than one worker; reads the project without changing it and returns a plan.
---

# Plan the work

Read the project without changing anything. Then return one JSON object and nothing else. Workers are separate agents that never see this conversation or each other, so every task must stand alone.

Prefer one task. Split only when the change does not fit one worker, and never into more than 5 tasks. Each task owns the paths it may change. Tasks that do not wait for each other must own different paths. A task that needs another task's files waits for it with `after`, and starts only once that task is applied.

Give paths, not file contents. Write shared decisions once (stack, file layout, ids, class names, colors, data files) so workers do not choose differently. Keep each decision under 400 characters and all of them under 4,000. Propose a project check: one command that runs offline without installing anything and fails when the work is wrong; keep the existing check when it fits. Ask up to 3 questions only when an answer would change the file layout; otherwise state an assumption.

Tiers: `quick` for a clear edit from a precise brief, `standard` for a focused change across a few files, `deep` for unclear or cross-cutting work. Agents: Claude, Codex, Antigravity or Copilot.

```json
{"goal":"one sentence","questions":[],"assumptions":["..."],"decisions":["..."],"check":"python3 scripts/check_site.py",
 "cards":[{"id":1,"title":"up to 80 characters","brief":"what to build and what done looks like","owns":["index.html"],
  "reads":["README.md"],"acceptance":"one behavior a person can check","after":[],"tier":"quick","agent":"Codex"}]}
```
