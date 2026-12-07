import { useState } from "react";
import type { WorkflowMode } from "../../data/types";
import { securityReviewWorkflow, WEBHOOK_PATH } from "../../data/githubApp";
import { useOffice } from "../../store/office";
import { SectionTitle } from "../kit";


/** Anthropic's security review on every PR (docs/templates.md section 3): a pinned workflow file the owner adds; HQ never commits it. */
function SecurityReviewSection() {
  const [copied, setCopied] = useState(false);
  const yaml = securityReviewWorkflow();
  return (
    <section className="panel p-3">
      <SectionTitle>Security review on every PR</SectionTitle>
      <p className="mb-2 text-[13px] text-muted">
        Anthropic&apos;s security review comments on each pull request. Add this file to the repo as <code>.github/workflows/security-review.yml</code> and a repository secret <code>CLAUDE_API_KEY</code>. The action is pinned to a commit, like the skill packs. Each run uses that API key.
      </p>
      <pre className="max-h-[220px] overflow-auto rounded-lg border border-white/10 bg-cream p-2 font-mono text-[12px]">{yaml}</pre>
      <button
        className="btn mt-2 min-h-[44px]"
        onClick={() => {
          void navigator.clipboard?.writeText(yaml).then(() => setCopied(true), () => setCopied(false));
        }}
      >
        {copied ? "Copied" : "Copy the workflow"}
      </button>
    </section>
  );
}

/**
 * The GitHub App (docs/agent-engine.md section 6): webhooks bring PR news in seconds, polling stays the fallback.
 * Created with GitHub's manifest flow; the webhook address is HQ's Tailscale Funnel URL.
 */
function GitHubAppSection() {
  const gh = useOffice((s) => s.snap?.githubApp);
  return (
    <section className="panel p-3">
      <SectionTitle>GitHub webhooks</SectionTitle>
      {gh?.app ? (
        <>
          <p className="text-[13px]">
            <b>{gh.app.slug}</b>
            {gh.app.owner ? ` (${gh.app.owner})` : ""}: webhooks bring PR updates to HQ in seconds; HQ still polls every few minutes as a fallback.
          </p>
          <p className="mt-1 text-[13px] text-muted">{gh.lastDeliveryAt ? `Last webhook: ${new Date(gh.lastDeliveryAt).toLocaleString()}` : "No webhook received yet."}</p>
          <div className="mt-2 flex flex-wrap gap-2">
            <a className="btn min-h-[44px] px-3 text-[13px]" href={gh.app.installUrl} target="_blank" rel="noreferrer">
              Install on a repo
            </a>
            <a className="btn min-h-[44px] px-3 text-[13px]" href={gh.app.htmlUrl} target="_blank" rel="noreferrer">
              App on GitHub
            </a>
          </div>
        </>
      ) : (
        <p className="m-0 text-[13px] text-muted">
          HQ polls GitHub automatically. To get instant PR updates instead, configure a repository webhook pointing to{" "}
          <span className="font-term">{WEBHOOK_PATH}</span> signed with <span className="font-term">ARIMA_GITHUB_WEBHOOK_SECRET</span>.
        </p>
      )}
    </section>
  );
}

export function WorkflowSettings() {
  const wf = useOffice((s) => s.snap?.config.workflow);
  if (!wf) return null;
  const mode: WorkflowMode = wf.mode ?? "github-pr";
  const isDeliverables = mode === "deliverables";

  return (
    <div className="flex flex-col gap-6">
      <section className="panel p-3">
        <SectionTitle>How tasks finish</SectionTitle>
        <p className="text-[13px] font-semibold">{isDeliverables ? "Deliverables (any task, no PRs)" : "GitHub pull requests"}</p>
        <p className="mt-1 text-[13px] text-muted">Set by the project's team template: its flow decides how a task is finished.</p>
        <p className="mt-2 text-[13px] text-muted">
          {isDeliverables
            ? "Universal Deliverables mode works in any folder without requiring GitHub PRs. Operators write reports, security audits, research dossiers, content, or local code directly to task files and report completion to the Lead."
            : "GitHub Pull Requests mode enforces 1 task = 1 branch = 1 PR (`gh pr create`), automated PR review polling, and branch merges."}
        </p>
      </section>

      {!isDeliverables && (
        <>
          <GitHubAppSection />
          <SecurityReviewSection />
        </>
      )}
    </div>
  );
}
