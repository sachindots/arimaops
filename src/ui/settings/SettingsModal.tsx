import { useEffect, type ReactNode } from "react";
import { ui, useUi, type SettingsTab } from "../../store/ui";
import { Icon } from "../deck/Icon";
import { AccountsSettings } from "./AccountsSettings";
import { MemorySettings } from "./MemorySettings";
import { UsersSettings } from "./UsersSettings";
import { BoardsSettings } from "./BoardsSettings";
import { ProjectSettings } from "./ProjectSettings";
import { SandboxSettingsTab } from "./SandboxSettings";
import { McpSettings } from "./McpSettings";
import { PacksSettings } from "./PacksSettings";
import { LicenseCard } from "./LicenseCard";
import { TeamSettings } from "./TeamSettings";
import { WorkflowSettings } from "./WorkflowSettings";

/** Five sections; the smaller pages of the old layout sit inside them under their own headings. */
const ITEMS: { id: SettingsTab; label: string; hint: string }[] = [
  { id: "project", label: "Project", hint: "Name, repository, spend caps, goals, boards and GitHub updates" },
  { id: "team", label: "Team", hint: "Agents, roles, models, budgets and skills" },
  { id: "keys", label: "Keys", hint: "Model accounts, API keys, app variables, network and sandbox limits" },
  { id: "users", label: "People", hint: "Roles, passkeys, devices, sign-in and license" },
  { id: "advanced", label: "Advanced", hint: "Tool servers, packs, memory and backups" },
];
const GROUPS = [{ label: "Settings", items: ITEMS }];

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-8 last:mb-0">
      <h2 className="m-0 mb-3 border-b border-[var(--border-hairline)] pb-1.5 text-[15px] font-semibold text-ink">{title}</h2>
      {children}
    </section>
  );
}

function Section({ tab, agentId }: { tab: SettingsTab; agentId?: string }) {
  switch (tab) {
    case "project":
      return (
        <>
          <ProjectSettings />
          <Part title="Boards"><BoardsSettings /></Part>
          <Part title="GitHub"><WorkflowSettings /></Part>
        </>
      );
    case "team":
      return <TeamSettings />;
    case "keys":
      return (
        <>
          <Part title="Model accounts"><AccountsSettings /></Part>
          <Part title="App variables, network and sandbox"><SandboxSettingsTab initialAgentId={agentId} /></Part>
        </>
      );
    case "users":
      return (
        <>
          <UsersSettings />
          <Part title="License and plan"><LicenseCard /></Part>
        </>
      );
    case "advanced":
      return (
        <>
          <Part title="Tool servers"><McpSettings /></Part>
          <Part title="Packs"><PacksSettings /></Part>
          <Part title="Memory and backups"><MemorySettings /></Part>
        </>
      );
  }
}

function Nav({ tab, agentId }: { tab: SettingsTab; agentId?: string }) {
  return (
    <nav className="scroll-thin flex shrink-0 gap-1 overflow-x-auto border-b border-[var(--border-hairline)] p-2 md:w-[240px] md:flex-col md:overflow-y-auto md:border-r md:border-b-0 md:px-3 md:py-4" aria-label="Settings sections">
      {GROUPS.map((g, gi) => (
        <div
          key={g.label}
          className={`flex shrink-0 gap-1 md:flex-col md:pb-3 ${
            gi > 0 ? "md:border-t md:border-[var(--border-hairline)] md:pt-3" : ""
          }`}
        >
          {(g.items.length > 1 || g.items[0].label !== g.label) && (
            <div className="hidden px-2.5 pb-1 text-[12px] font-semibold uppercase tracking-wider text-muted md:block">
              {g.label}
            </div>
          )}
          {g.items.map((t) => (
            <button
              key={t.id}
              type="button"
              aria-current={tab === t.id ? "page" : undefined}
              onClick={() => ui.openSettings(t.id, agentId)}
              className={`shrink-0 rounded-lg px-2.5 py-1.5 text-left text-[13px] transition-colors ${tab === t.id ? "bg-[color-mix(in_srgb,var(--accent)_14%,transparent)] font-semibold text-ink" : "font-medium text-muted hover:bg-cream-2 hover:text-ink"}`}
            >
              {t.label}
            </button>
          ))}
        </div>
      ))}
    </nav>
  );
}

function Heading({ tab }: { tab: SettingsTab }) {
  const item = ITEMS.find((i) => i.id === tab);
  return (
    <header className="mb-5">
      <h1 className="m-0 text-[20px] font-semibold tracking-tight text-ink">{item?.label}</h1>
      <p className="m-0 mt-0.5 text-[13px] text-muted">{item?.hint}</p>
    </header>
  );
}

/** Responsive Settings page rendered inside the unified Deck shell across desktop, tablet, and phone. */
export function SettingsPage() {
  const settings = useUi((s) => s.settings);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector('[data-select-popover="true"], [data-restore-modal="true"]')) return;
      const t = e.target;
      if (!(t instanceof Element && t.closest("input, textarea, select, [role=dialog]"))) ui.closeSettings();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  if (!settings) return null;
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center gap-2.5 border-b border-[var(--border-hairline)] px-4 py-3 md:gap-3 md:px-6">
        <button
          type="button"
          className="btn px-2 py-1 text-[12px] min-[1000px]:hidden"
          aria-label="Back from Settings"
          onClick={() => ui.closeSettings()}
        >
          <Icon name="arrow_back" size={16} />
        </button>
        <h2 className="m-0 flex-1 text-[15px] font-semibold text-ink">Settings</h2>
        <span className="hidden items-center gap-1.5 text-[12px] text-muted sm:flex">
          <i className="saved-dot h-1.5 w-1.5 rounded-full bg-green" />
          Saved as you go
        </span>
        <button type="button" className="btn text-[13px]" onClick={() => ui.closeSettings()}>
          Done
        </button>
      </div>
      <div className="flex min-h-0 flex-1 flex-col md:flex-row">
        <Nav tab={settings.tab} agentId={settings.agentId} />
        <div className="scroll-thin min-w-0 flex-1 overflow-auto px-4 py-4 md:px-8 md:py-6">
          <div className="mx-auto max-w-[920px]">
            <Heading tab={settings.tab} />
            <Section tab={settings.tab} agentId={settings.agentId} />
          </div>
        </div>
      </div>
    </div>
  );
}
