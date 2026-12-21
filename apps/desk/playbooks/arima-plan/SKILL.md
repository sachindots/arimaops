---
name: arima-plan
description: Use before a build request that may need more than one worker; reads the project without changing it and returns a plan.
---

# Plan the work

Read the project without changing anything. Then return one JSON object and nothing else. Workers are separate agents that never see this conversation or each other, so every task must stand alone.

Prefer one task. Split only when the change does not fit one worker, and never into more than 5 tasks. Each task owns the paths it may change. Tasks that do not wait for each other must own different paths. A task that needs another task's files waits for it with `after`, and starts only once that task is applied.

Give paths, not file contents. Write shared decisions once (stack, file layout, ids, class names, data files) so workers do not choose differently. Keep each decision under 400 characters and all of them under 4,000. Propose a project check: one command that runs offline without installing anything and fails when the work is wrong; keep the existing check when it fits. Ask up to 3 questions, only about what you can't reasonably assume. Write each as an A2UI ChoicePicker with 2 to 6 choices: `{"id":"root","component":"ChoicePicker","label":"Which pages?","options":[{"label":"One page","value":"one"},{"label":"A page per section","value":"many"}],"value":[]}`. When an answer would change the file layout, return the questions and no cards; the plan is redone with the answers. Otherwise return the full plan as well, built on your best guess, stated as an assumption, and keep the cards neutral on it: the person's answer joins every task's decisions.

When the request builds something people look at (a page, a site, an app screen, slides), it must look designed, not like browser defaults. Offer 2 or 3 `looks`: clearly different design directions with a short name. Each brief, under 600 characters, sets the layout, type (sizes, weights, font stack), a color palette with hex values, spacing, and one signature detail such as a hero band, a timeline or cards. The person keeps one and every worker gets it, so keep colors and fonts out of `decisions`. Leave `looks` empty for work nobody looks at.

Tiers: `quick` for a clear edit from a precise brief, `standard` for a focused change across a few files, `deep` for unclear or cross-cutting work. Agents: Claude, Codex, Antigravity or Copilot.

```json
{"goal":"one sentence","questions":[],"assumptions":["..."],"decisions":["..."],"check":"python3 scripts/check_site.py",
 "looks":[{"name":"Calm","brief":"layout, type, palette with hex values, spacing, one signature detail"}],
 "cards":[{"id":1,"title":"up to 80 characters","brief":"what to build and what done looks like","owns":["index.html"],
  "reads":["README.md"],"acceptance":"one behavior a person can check","after":[],"tier":"quick","agent":"Codex"}]}
```
