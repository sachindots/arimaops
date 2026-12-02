// The task sheet: everything about one task in one place, opened from its card on the board. The flow as a stepper
// (where the task is, what its stage needs to let it go), the brief, who's on it and what it runs on, its checks, the
// verifier's evidence and its history. The board card stays small; this is where the detail lives.

import { useEffect, useRef, useState } from "react";
import { splitTitle } from "../../data/messageTags";
import { SafeMarkdown } from "../decisions/SafeMarkdown";
import { createPortal } from "react-dom";
import type { Gate } from "../../data/model";
import { SCORERS, type TaskScore } from "../../data/scorers";
import { benchmarkKind } from "../../data/suite";
import { AGENT_CLIS, CLI_LABEL, CLI_MODELS, cliPickerLabel, type AgentCli, type Task, type TaskStatus } from "../../data/types";
import { isViewer, officeActions, useOffice } from "../../store/office";
import { Icon } from "../deck/Icon";
import { ago, Dot, TokensChip, useNow } from "../kit";
import { AnnotateModal } from "../preview/AnnotateModal";
import { Select } from "../primitives/Select";

export const STATUS: Record<TaskStatus, { label: string; color: string }> = {
  todo: { label: "To do", color: "#6b7280" },
  "in-progress": { label: "Doing", color: "#818cf8" },
  "in-review": { label: "Review", color: "#8b5cf6" },
  done: { label: "Done", color: "#10b981" },
  blocked: { label: "Blocked", color: "#ef4444" },
};

/** What a gate asks for, in words. */
export function gateText(g: Gate): string {
  switch (g.kind) {
    case "pr-merged": return "The PR is merged";
    case "tests-ci": return "Tests changed and CI green";
    case "spec-approved": return "You approve the spec";
    case "analyze": return "Every spec item has a task";
    case "reviewer": return g.roleId ? `A ${g.roleId} accepts it` : "Someone else accepts it";
    case "second-opinion": return g.when === "always" ? "A second opinion from another maker's model" : "A second opinion, when high-stakes";
    case "owner-approval": return `You approve (${g.reason})`;
    case "file-delivered": return "A deliverable and a summary";
    case "findings-report": return "The findings report is current";
    case "scope-set": return "The scope is set";
    case "evidence": return "Screenshots of the running app, for UI changes";
  }
}

/** The URL HQ serves an evidence file at (read-only; the device cookie signs it in). */
export const evidenceUrl = (projectId: string, taskId: string, sha: string, file: string) =>
  file.startsWith("data:") ? file : `/api/projects/${encodeURIComponent(projectId)}/evidence/${encodeURIComponent(taskId)}/${sha}/${encodeURIComponent(file)}`;

interface History {
  events: { at: number; status: string; stageId: string; ownerId: string | null }[];
  gates: { at: number; gateId: string; state: string; by: string; note: string | null }[];
}

/** The task's status history and gate events from HQ; null while loading or offline (the demo has none). */
function useHistory(projectId: string, taskId: string, stamp: string): History | null {
  const live = useOffice((s) => s.live);
  const [h, setH] = useState<History | null>(null);
  useEffect(() => {
    if (!live || !projectId) return;
    let stop = false;
    fetch(`/api/projects/${encodeURIComponent(projectId)}/tasks/${encodeURIComponent(taskId)}/history`, { credentials: "same-origin" })
      .then((r) => (r.ok ? (r.json() as Promise<History>) : null))
      .then((x) => !stop && setH(x))
      .catch(() => !stop && setH(null));
    return () => {
      stop = true;
    };
  }, [live, projectId, taskId, stamp]);
  return h;
}

function Section({ title, children, aside }: { title: string; children: React.ReactNode; aside?: React.ReactNode }) {
  return (
    <section className="border-t border-[var(--border-hairline)] px-4 py-3">
      <h3 className="m-0 mb-2 flex items-center gap-2 text-[13px] font-semibold text-muted">
        {title}
        <span className="flex-1" />
        {aside}
      </h3>
      {children}
    </section>
  );
}

/** Where the task is in its flow: done stages, the current one with what it needs, the ones after. */
function Stepper({ task }: { task: Task }) {
  const flow = useOffice((s) => s.snap?.config.template?.flow);
  const [gateNote, setGateNote] = useState("");
  const [feedback, setFeedback] = useState<string | null>(null);
  if (!flow?.stages.length) return null;
  const at = task.status === "done" ? flow.stages.length : Math.max(0, flow.stages.findIndex((s) => s.id === task.stageId));
  const current = flow.stages[at];
  const recorded = task.gateRecords ?? [];

  const handleGate = (gateId: string, state: "passed" | "waived") => {
    officeActions.recordGate(task.id, gateId, state, gateNote.trim() || null);
    setFeedback(`Gate "${gateId}" ${state}${gateNote.trim() ? ` (${gateNote.trim()})` : ""}`);
    setGateNote("");
  };

  return (
    <>
      <ol className="m-0 flex list-none items-center gap-0 p-0" aria-label="Flow">
        {flow.stages.map((s, i) => {
          const state = i < at ? "done" : i === at ? "now" : "next";
          return (
            <li key={s.id} className="flex min-w-0 flex-1 items-center max-sm:flex-col max-sm:gap-1" aria-current={state === "now" ? "step" : undefined}>
              <span
                className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full border-2 text-[12px] font-semibold"
                style={{
                  borderColor: state === "next" ? "var(--border-strong)" : state === "done" ? "#10b981" : "var(--accent)",
                  background: state === "done" ? "#10b981" : "transparent",
                  color: state === "done" ? "#ffffff" : state === "now" ? "var(--accent)" : "var(--muted)",
                }}
              >
                {state === "done" ? "✓" : i + 1}
              </span>
              <span className={`ml-1.5 max-w-full truncate text-[12px] max-sm:ml-0 ${state === "now" ? "font-semibold text-ink" : "text-muted"}`}>{s.name}</span>
              {i < flow.stages.length - 1 && <span className="mx-1.5 h-[2px] min-w-[8px] flex-1 max-sm:hidden" style={{ background: i < at ? "#10b981" : "var(--border-strong)" }} />}
            </li>
          );
        })}
      </ol>
      {current && current.gates.length > 0 && (
        <div className="mt-3 rounded-lg border border-[var(--border-hairline)] bg-cream-2/40 p-3 text-[12px]">
          <div className="mb-1.5 font-semibold text-ink">Stage gates to leave {current.name}</div>
          <ul className="m-0 flex list-none flex-col gap-2 p-0">
            {current.gates.map((g) => {
              const rec = recorded.find((r) => r.gateId === g.id);
              return (
                <li key={g.id} className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[var(--border-hairline)] bg-[var(--surface-card)] px-2.5 py-2">
                  <span className="flex items-center gap-1.5 text-[13px] text-ink">
                    <span className={rec ? "text-green" : "text-muted"}>{rec ? "✓" : "○"}</span>
                    <span>{gateText(g)}</span>
                    {rec && (
                      <span className="chip text-[12px]" style={{ ["--c" as string]: rec.state === "waived" ? "var(--color-amber)" : "var(--color-green)" }}>
                        {rec.state}
                      </span>
                    )}
                  </span>
                  {!isViewer && (
                    <span className="flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => handleGate(g.id, "passed")}
                        className="btn px-2 py-1 text-[12px] text-green"
                      >
                        Pass Gate
                      </button>
                      <button
                        type="button"
                        onClick={() => handleGate(g.id, "waived")}
                        className="btn border-amber/40 px-2 py-1 text-[12px] text-amber"
                      >
                        Waive Gate
                      </button>
                    </span>
                  )}
                </li>
              );
            })}
          </ul>
          {!isViewer && (
            <div className="mt-2 flex items-center gap-2">
              <input
                className="field text-[12px]"
                value={gateNote}
                onChange={(e) => setGateNote(e.target.value)}
                placeholder="Gate pass or waiver rationale (optional)…"
                aria-label="Gate rationale note"
              />
            </div>
          )}
          {feedback && (
            <div className="mt-2 flex items-center gap-1.5 text-[12px] font-medium text-green" role="status">
              <Icon name="check_circle" size={15} />
              <span>{feedback}</span>
            </div>
          )}
        </div>
      )}
    </>
  );
}

function Checks({ scores }: { scores: TaskScore[] }) {
  return (
    <ul className="m-0 flex list-none flex-col gap-1.5 p-0 text-[13px]">
      {scores.map((x) => (
        <li key={x.scorer} className="flex items-baseline gap-2">
          <span className={x.pass ? "text-green" : "text-[#f59e0b]"} aria-label={x.pass ? "passed" : "failed"}>
            {x.pass ? "✓" : "✗"}
          </span>
          <span className="min-w-0">
            <b className="font-semibold">{SCORERS[x.scorer]?.label ?? x.scorer}</b>
            <span className="text-muted"> · {x.reason}</span>
            {x.costUsd ? <span className="ml-1 font-mono text-[12px] text-muted">${x.costUsd.toFixed(3)}</span> : null}
          </span>
        </li>
      ))}
    </ul>
  );
}

function Evidence({ task, projectId }: { task: Task; projectId: string }) {
  const ev = task.evidence!;
  const head = useOffice((s) => s.snap?.pullRequests.find((p) => p.number === task.prNumber)?.headSha);
  const verifier = useOffice((s) => s.snap?.config.team.find((a) => a.id === ev.by)?.name ?? ev.by);
  const now = useNow(30_000);
  const [annotating, setAnnotating] = useState<{ url: string; label: string } | null>(null);
  const stale = !!head && head !== ev.sha;
  return (
    <>
      <p className="m-0 mb-2 text-[12px] text-muted">
        {verifier} at <span className="font-mono">{ev.sha.slice(0, 7)}</span>, {ago(ev.at, now)} ago
        {stale && <span className="ml-1 text-[#f59e0b]">· the PR has new commits: the verifier takes it again</span>}
      </p>
      <div className="grid grid-cols-2 gap-2">
        {ev.shots.map((s) => {
          const url = evidenceUrl(projectId, task.id, ev.sha, s.file);
          const video = /\.(webm|mp4)$/.test(s.file);
          return (
            <div
              key={s.file}
              className="group flex flex-col overflow-hidden rounded-lg border border-[var(--border-hairline)] bg-cream-2"
            >
              <a
                href={url}
                target="_blank"
                rel="noreferrer"
                className="block"
                title={`${s.label}: open full size`}
              >
                {video ? (
                  <video src={url} className="aspect-[4/3] w-full object-cover object-top" muted controls />
                ) : (
                  <img
                    src={url}
                    alt={s.label}
                    loading="lazy"
                    className="aspect-[4/3] w-full object-cover object-top transition-opacity group-hover:opacity-90"
                  />
                )}
              </a>
              <div className="flex items-center justify-between gap-1.5 px-2 py-1.5">
                <span className="min-w-0 flex-1 truncate text-[12px] text-muted" title={s.label}>
                  {s.label}
                </span>
                {!video && !isViewer && (
                  <button
                    type="button"
                    onClick={() => setAnnotating({ url, label: s.label })}
                    className="btn min-h-[26px] shrink-0 px-2 py-0.5 text-[12px]"
                    title="Freeze and draw feedback on this screenshot"
                  >
                    <Icon name="draw" size={14} />
                    Annotate
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>
      {ev.steps.length > 0 && (
        <ol className="m-0 mt-2 list-decimal pl-5 text-[12px] leading-snug text-muted">
          {ev.steps.map((s, i) => (
            <li key={i}>{s}</li>
          ))}
        </ol>
      )}
      {annotating && (
        <AnnotateModal
          imageUrl={annotating.url}
          title={annotating.label}
          sourceKind="pr-evidence"
          taskId={task.id}
          prNumber={task.prNumber ?? undefined}
          onClose={() => setAnnotating(null)}
        />
      )}
    </>
  );
}

function Timeline({ history, name }: { history: History; name: (id: string | null) => string }) {
  const now = useNow(30_000);
  const rows = [
    ...history.events.map((e) => ({ at: e.at, dot: STATUS[e.status as TaskStatus]?.color ?? "#8b9bb4", text: `${STATUS[e.status as TaskStatus]?.label ?? e.status}${e.ownerId ? ` · ${name(e.ownerId)}` : ""}` })),
    ...history.gates.map((g) => ({ at: g.at, dot: g.state === "failed" ? "#ef4444" : g.state === "passed" ? "#10b981" : "#8b9bb4", text: `Gate ${g.gateId} ${g.state} by ${name(g.by)}${g.note ? `: ${g.note}` : ""}` })),
  ].sort((a, b) => b.at - a.at);
  if (!rows.length) return <p className="m-0 text-[12px] text-muted">No history: this task is older than HQ's task history.</p>;
  return (
    <ol className="m-0 flex list-none flex-col gap-1 p-0 text-[12px]">
      {rows.map((r, i) => (
        <li key={i} className="flex items-baseline gap-2">
          <span className="inline-block h-2 w-2 shrink-0 translate-y-[-1px] rounded-full" style={{ background: r.dot }} />
          <span className="min-w-0 flex-1">{r.text}</span>
          <span className="shrink-0 font-mono text-[12px] text-muted" title={new Date(r.at).toLocaleString()}>
            {ago(new Date(r.at).toISOString(), now)}
          </span>
        </li>
      ))}
    </ol>
  );
}

/** Who's on it, and (before it starts) which seat and CLI may take it. */
function People({ task }: { task: Task }) {
  const snap = useOffice((s) => s.snap);
  const owner = snap?.config.team.find((a) => a.id === task.ownerId);
  const workers = snap?.config.team.filter((a) => !a.isLead && (!task.cli || a.cli === task.cli)) ?? [];
  const limitedUntil = (id: string) => {
    const u = snap?.agents.find((s) => s.agentId === id)?.limitedUntil;
    return u && Date.parse(u) > Date.now() ? new Date(u).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : null;
  };
  const editable = task.status === "todo" && !isViewer;
  return (
    <div className="flex flex-col gap-2 text-[13px]">
      <div className="flex items-center gap-2">
        {owner ? (
          <>
            <Dot color={owner.color} size={10} /> <b>{owner.name}</b> <span className="text-muted">{owner.role}</span>
          </>
        ) : (
          <span className="text-muted">Unassigned</span>
        )}
        <span className="flex-1" />
        {task.usage && <TokensChip usage={task.usage} />}
      </div>
      {(task.cli || task.model) && !editable && (
        <div className="font-mono text-[12px] text-muted">
          runs on {task.cli ? CLI_LABEL[task.cli] : "any CLI"}
          {task.model ? ` · ${task.model}` : ""}
        </div>
      )}
      {editable && (
        <div className="grid grid-cols-1 gap-2 min-[520px]:grid-cols-3">
          <Select
            size="sm"
            value=""
            onChange={(v) => v && officeActions.assignTask(task.id, v)}
            ariaLabel={`Assign ${task.id}`}
            options={[
              { value: "", label: "Assign to…" },
              ...workers.map((a) => {
                const limit = limitedUntil(a.id);
                return {
                  value: a.id,
                  disabled: !!limit,
                  label: `${a.name} (${a.role}, ${a.cli})${limit ? ` · limited until ${limit}` : ""}`,
                };
              }),
            ]}
          />
          <Select
            size="sm"
            value={task.cli ?? ""}
            onChange={(v) => officeActions.setTaskRunsOn(task.id, (v || null) as AgentCli | null, task.model ?? null)}
            ariaLabel={`${task.id} runs on`}
            options={[
              { value: "", label: "Runs on: any CLI" },
              ...AGENT_CLIS.map((c) => ({ value: c, label: `Runs on: ${cliPickerLabel(c)}` })),
            ]}
          />
          <Select
            size="sm"
            value={task.model ?? ""}
            disabled={!task.cli}
            onChange={(v) => officeActions.setTaskRunsOn(task.id, task.cli ?? null, v || null)}
            ariaLabel={`${task.id} model`}
            options={[
              { value: "", label: "Model: default" },
              ...(task.cli ? CLI_MODELS[task.cli].map((m) => ({ value: m, label: `Model: ${m}` })) : []),
            ]}
          />
        </div>
      )}
    </div>
  );
}

/** The sheet: a panel from the right (the whole screen on a phone). Esc or the backdrop closes it. */
export function TaskSheet({ taskId, onClose }: { taskId: string; onClose: () => void }) {
  const snap = useOffice((s) => s.snap);
  const task = snap?.tasks.find((t) => t.id === taskId);
  const panel = useRef<HTMLDivElement>(null);
  const projectId = snap?.config.project.id ?? "";
  const history = useHistory(projectId, taskId, `${task?.status}|${task?.stageId}`);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector('[data-select-popover="true"], [data-annotate-modal="true"]')) return;
      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();
      onClose();
    };
    window.addEventListener("keydown", onKey, true);
    panel.current?.focus();
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);
  if (!snap || !task) return null;
  const name = (id: string | null) => (id === "you" ? "you" : (snap.config.team.find((a) => a.id === id)?.name ?? id ?? "HQ"));
  const st = STATUS[task.status] ?? STATUS.todo;
  const needs = task.needs ?? [];
  const blockedBy = needs.filter((n) => snap.tasks.find((t) => t.id === n)?.status !== "done");
  const pr = snap.pullRequests.find((p) => p.number === task.prNumber);
  const failed = task.scores?.filter((s) => !s.pass).length ?? 0;
  const template = snap.config.template;

  // On document.body: inside the Board page it would sit under the deck header (the page is its own stacking context).
  return createPortal(
    <div className="fixed inset-0 z-[60] flex justify-end" role="dialog" aria-modal="true" aria-label={`${task.id} ${task.title}`}>
      <button className="absolute inset-0 cursor-default bg-black/45" aria-label="Close" onClick={onClose} tabIndex={-1} />
      <div ref={panel} tabIndex={-1} className="hud-drawer relative flex h-full w-full max-w-[600px] flex-col border-l border-[var(--border-hairline)] outline-none">
        <header className="flex items-start gap-3 border-b border-[var(--border-hairline)] bg-cream-2/50 px-5 py-3.5">
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2 font-mono text-[12px] text-muted">
              <span>{task.id}</span>
              {task.prNumber && (pr?.url ? <a className="underline" href={pr.url} target="_blank" rel="noreferrer">PR #{task.prNumber}</a> : <span>PR #{task.prNumber}</span>)}
              {task.templateVersion && template && <span title="The template version it ran under">{template.id} v{task.templateVersion}</span>}
            </div>
            <h2 className="m-0 mt-1 line-clamp-3 font-display text-[20px] font-semibold leading-snug [overflow-wrap:anywhere]">{splitTitle(task.title).head}</h2>
            <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
              <span className="chip text-[12px]" style={{ ["--c" as string]: st.color }}>{st.label}</span>
              {failed > 0 && <span className="chip text-[12px]" style={{ ["--c" as string]: "var(--color-amber)" }}>{failed} check{failed === 1 ? "" : "s"} failed</span>}
              {task.evidence && <span className="chip text-[12px]" style={{ ["--c" as string]: "#4fb3c4" }}>evidence</span>}
              {task.benchmark && <span className="chip text-[12px]" style={{ ["--c" as string]: "#9085e9" }}>in suite</span>}
              {task.highStakes && <span className="chip text-[12px]" style={{ ["--c" as string]: "var(--color-red)" }}>high-stakes</span>}
            </div>
          </div>
          <button
            type="button"
            className="grid h-8 w-8 shrink-0 cursor-pointer place-items-center rounded-lg text-muted transition-colors hover:bg-cream-2 hover:text-ink"
            onClick={onClose}
            aria-label="Close the task"
          >
            <Icon name="close" size={18} />
          </button>
        </header>

        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
          <section className="px-4 py-3">
            <Stepper task={task} />
          </section>

          {(task.status === "blocked" && task.note) || blockedBy.length > 0 ? (
            <div className="mx-4 mb-3 border-2 border-red/70 bg-red/10 px-3 py-2 text-[13px] text-red">
              {task.status === "blocked" && task.note ? task.note : `Waits on ${blockedBy.join(", ")}`}
            </div>
          ) : null}

          <Section title="Who">
            <People task={task} />
          </Section>

          {(splitTitle(task.title).rest || task.description || task.doneWhen || task.files?.length || task.deliverablePath) && (
            <Section title="The brief">
              {(splitTitle(task.title).rest || task.description) && <SafeMarkdown markdown={[splitTitle(task.title).rest, task.description].filter(Boolean).join("\n")} />}
              {task.doneWhen && (
                <p className="m-0 mt-2 text-[13px]">
                  <span className="text-muted">Done when </span>
                  {task.doneWhen}
                </p>
              )}
              {(task.files?.length ?? 0) > 0 && (
                <div className="mt-2 flex flex-wrap gap-1">
                  {task.files!.map((f) => (
                    <code key={f} className="rounded-lg border border-[var(--border-hairline)] bg-cream-2 px-1.5 py-0.5 text-[12px] text-ink">{f}</code>
                  ))}
                </div>
              )}
              {task.deliverablePath && <div className="mt-2 font-mono text-[12px] text-green">↳ {task.deliverablePath}</div>}
            </Section>
          )}

          {task.note && task.status !== "blocked" && (
            <Section title="Handoff note">
              <p className="m-0 whitespace-pre-wrap text-[13px] leading-relaxed">{task.note}</p>
            </Section>
          )}

          {task.scores && task.scores.length > 0 && (
            <Section title="Checks" aside={<span className="normal-case tracking-normal">{task.scores.length - failed} of {task.scores.length} passed</span>}>
              <Checks scores={task.scores} />
            </Section>
          )}

          {task.evidence && (
            <Section title="Evidence">
              <Evidence task={task} projectId={projectId} />
            </Section>
          )}

          {(history || (task.gateRecords?.length ?? 0) > 0) && (
            <Section title="History">
              <Timeline
                history={{
                  events: history?.events ?? [],
                  gates: [...(task.gateRecords ?? []), ...(history?.gates ?? [])],
                }}
                name={name}
              />
            </Section>
          )}

          {task.status === "done" && template && benchmarkKind(template) && (
            <Section title="Benchmark">
              {task.benchmark ? (
                <p className="m-0 text-[12px] text-muted">
                  In the suite. Replay it on other models from a terminal (paid, asks first):
                  <code className="mt-1 block break-all rounded-lg border border-[var(--border-hairline)] bg-cream-2 px-2 py-1 text-[12px] text-ink">pnpm bench task:{task.benchmark} --run --models &lt;role&gt;=&lt;cli&gt;/&lt;model&gt;</code>
                </p>
              ) : isViewer ? null : (
                <button className="btn min-h-[40px] px-3 text-[12px]" onClick={() => officeActions.addToSuite(task.id)} title="Save this task (brief, base commit, template, checks) to ~/.arima-bench/suite so it can be replayed on other models. Free.">
                  Add to benchmark suite
                </button>
              )}
            </Section>
          )}
        </div>
      </div>
    </div>,
    document.body,
  );
}
