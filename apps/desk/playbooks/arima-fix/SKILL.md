---
name: arima-fix
description: Use on a concrete defect with an observable failure and a narrow verification path.
---

# Reproduce and repair

Identify the smallest input that exposes the defect and the precise mismatch. Trace it to a shared cause and consider callers before changing behavior. Preserve the existing interface, validation and error handling. Prefer a small repair using existing code.

When execution is explicitly available, record the failing observation, apply only the approved change, then repeat the check and one relevant adjacent case. Otherwise propose the patch and list unrun checks. Never weaken a check to make it pass. Stop on a failed post-change check, permission boundary or changed input. Report the defect and next proposed action. Do not retry.
