import { BRAND } from "../../data/brand";
import { useEffect, useState } from "react";
import { BUILTIN_TEMPLATES } from "../../data/templates";
import { officeActions, useOffice } from "../../store/office";
import { ui } from "../../store/ui";
import { Icon } from "../deck/Icon";
import { Field, RoleBadge } from "../kit";
import { TemplateImport } from "./TemplateImport";

/** First run on a repo or folder: name the project and pick the team template it runs. */
export function WelcomeModal() {
  const snap = useOffice((s) => s.snap);
  const lastCommandError = useOffice((s) => s.lastCommandError);
  const [projectName, setProjectName] = useState(snap?.config.project.name ?? "");
  const [templateId, setTemplateId] = useState(BUILTIN_TEMPLATES[0].id);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector('[data-select-popover="true"]')) return;
      e.preventDefault();
      ui.dismissWelcome(useOffice.getState().snap?.config.project.id ?? "");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    if (sending && lastCommandError) {
      setError(lastCommandError);
      setSending(false);
    }
  }, [sending, lastCommandError]);

  useEffect(() => {
    if (!sending) return;
    const timer = window.setTimeout(() => {
      setSending(false);
      setError((prev) => prev ?? "Timed out waiting for HQ response. Check your connection and try again.");
    }, 10_000);
    return () => window.clearTimeout(timer);
  }, [sending]);

  if (!snap) return null;
  const library = snap.templateLibrary ?? BUILTIN_TEMPLATES.map((t) => ({ template: t, builtin: true, problems: [] as string[] }));
  const entry = library.find((e) => e.template.id === templateId) ?? library[0];
  const template = entry.template;

  const submit = () => {
    setError(null);
    officeActions.clearCommandError();
    setSending(true);
    officeActions.completeWelcome({
      projectName: projectName.trim(),
      officeName: snap.config.project.officeName || BRAND.officeSign, // the office scene is gone; kept for old configs
      templateId: template.id,
      reviewTool: snap.config.workflow.review.tool,
      reviewEnabled: snap.config.workflow.review.enabled,
    });
  };

  return (
    <div className="backdrop-in fixed inset-0 z-50 grid grid-cols-[minmax(0,1fr)] place-items-center bg-black/45 p-4 backdrop-blur-xs" role="dialog" aria-modal="true" aria-label={`Welcome to ${BRAND.name}`}>
      <div className="dialog-in hud-drawer flex max-h-[calc(100dvh-2rem)] w-[min(860px,100%)] flex-col overflow-hidden rounded-xl border">
        <div className="flex items-start justify-between gap-3 border-b border-[var(--border-hairline)] bg-cream-2/50 px-5 py-3.5">
          <div>
            <p className="m-0 mb-1 text-[12px] font-semibold text-accent">Step 1 of 4 · Team</p>
            <h2 className="m-0 font-display text-[20px] font-semibold tracking-tight text-ink">
              Welcome to <span className="text-accent">{BRAND.name}</span>
            </h2>
            <p className="m-0 mt-0.5 text-[13px] text-muted">
              Pick a team for <b className="text-ink">{snap.config.project.repo || snap.config.project.name}</b>. You can change its roles, models and agents later in Settings → Team.
            </p>
          </div>
          <button
            type="button"
            onClick={() => ui.dismissWelcome(useOffice.getState().snap?.config.project.id ?? "")}
            aria-label="Close"
            title="Skip for now"
            className="cursor-pointer rounded-lg p-1 text-muted transition-colors hover:bg-cream-2 hover:text-ink"
          >
            <Icon name="close" size={18} />
          </button>
        </div>

        <div className="scroll-thin flex min-h-0 flex-col gap-4 overflow-y-auto px-5 py-4">
          <Field label="Project name">
            <input className="field w-full" value={projectName} maxLength={80} onChange={(e) => setProjectName(e.target.value)} />
          </Field>

          <section>
            <h3 className="mb-1.5 font-display text-[13px] font-semibold text-ink">Team template</h3>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2" role="radiogroup" aria-label="Team template">
              {library.map(({ template: t, builtin, problems }) => (
                <button
                  key={t.id}
                  type="button"
                  role="radio"
                  aria-checked={t.id === template.id}
                  className={`flex cursor-pointer flex-col items-start gap-1.5 rounded-lg border p-3 text-left transition-colors ${t.id === template.id ? "border-accent bg-cream-2" : "border-[var(--border-hairline)] bg-[var(--surface-card)] hover:border-[var(--border-strong)]"}`}
                  onClick={() => setTemplateId(t.id)}
                >
                  <span className="flex flex-wrap items-center gap-1.5">
                    <b className="text-[13px]">{t.name}</b>
                    {!builtin && <span className="chip text-[12px]" style={{ ["--c" as string]: "#8b5cf6" }}>yours · v{t.version}</span>}
                    {problems.length > 0 && <span className="chip text-[12px]" style={{ ["--c" as string]: "var(--color-amber)" }}>waits for you</span>}
                  </span>
                  <span className="text-[12px] leading-snug text-muted">{t.description}</span>
                  <span className="flex flex-wrap gap-1">
                    {t.roles.map((r) => (
                      <RoleBadge key={r.id} role={`${r.seats > 1 ? `${r.seats}× ` : ""}${r.title}`} color={r.color} compact />
                    ))}
                  </span>
                </button>
              ))}
            </div>
            {entry.problems.length > 0 && (
              <p className="mt-2 border-l border-[#f59e0b] pl-2 text-[13px]">
                {template.name} can't be used yet: {entry.problems.join("; ")}.
              </p>
            )}
            <ul className="mt-2 flex flex-col gap-0.5 text-[13px] text-muted">
              {template.roles.map((r) => (
                <li key={r.id}>
                  <b className="text-ink">{r.title}</b> × {r.seats}: {r.cli}
                  {r.model ? ` · ${r.model}` : ""}
                  {r.fallback ? ` (falls back to ${r.fallback.cli}, asking you first)` : ""}
                </li>
              ))}
            </ul>
            <div className="mt-2">
              <TemplateImport onImported={(id) => id !== templateId && setTemplateId(id)} />
            </div>
          </section>

        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/[0.08] px-4 py-2.5">
          {error ? (
            <span role="alert" className="text-[12px] font-medium text-red">
              {error}
            </span>
          ) : (
            <span className="text-[12px] text-muted">Agents don't start until you press Start.</span>
          )}
          <div className="flex items-center gap-2">
            <button type="button" className="btn" onClick={() => ui.dismissWelcome(useOffice.getState().snap?.config.project.id ?? "")}>
              Skip for now
            </button>
            <button type="button" className="btn btn-primary" disabled={sending || entry.problems.length > 0} onClick={submit}>
              {sending ? "Creating…" : "Create team"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
