// One team message as the reader scans it: a tag chip (Done, Blocked, Question, FYI, Disagrees), the body without
// chat filler, code in blocks, and anything past 3 lines folded behind "more".
import { Fragment, useState } from "react";
import { isLong, SHORT_LINES, splitTag, TAG_LABEL, type MessageTag } from "../../data/messageTags";
import type { AgentMessage } from "../../data/types";
import { useOffice } from "../../store/office";
import { ui } from "../../store/ui";
import { SafeMarkdown } from "../decisions/SafeMarkdown";

const TAG_COLOR: Record<MessageTag, string> = {
  done: "var(--color-ok, #10b981)",
  blocked: "var(--color-red, #ef4444)",
  question: "var(--accent)",
  fyi: "var(--color-muted)",
  disagree: "var(--color-amber)",
};

export function TagChip({ tag }: { tag: MessageTag }) {
  return (
    <span className="chip text-[12px] font-medium" style={{ ["--c" as string]: TAG_COLOR[tag] }}>
      {TAG_LABEL[tag]}
    </span>
  );
}

/** The tag and body to show; older messages get the same parsing (filler trimmed only for agents' words). */
export const shown = (m: Pick<AgentMessage, "text" | "kind">, fromAgent: boolean) => splitTag(m.text, m.kind ?? null, fromAgent);

/** Task ids in text ("P3-T01", "REC-T05") that open the task. */
function TaskLinks({ text }: { text: string }) {
  const tasks = useOffice((s) => s.snap?.tasks);
  const parts = text.split(/\b([A-Z][A-Z0-9]{0,5}-T\d{1,3})\b/g);
  return (
    <>
      {parts.map((p, i) =>
        i % 2 === 1 && tasks?.some((t) => t.id === p) ? (
          <button key={i} type="button" className="font-medium text-accent hover:underline" onClick={() => ui.openTask(p)}>
            {p}
          </button>
        ) : (
          <Fragment key={i}>{p}</Fragment>
        ),
      )}
    </>
  );
}

export function MessageText({ body, className = "text-[13px] leading-5" }: { body: string; className?: string }) {
  const [open, setOpen] = useState(false);
  const long = isLong(body);
  const lines = body.split("\n");
  // The fold stops before a code block, so it never shows an opened and empty one.
  const short = lines.slice(0, SHORT_LINES).join("\n").slice(0, 320).split("```")[0].trimEnd();
  return (
    <div className={className}>
      <SafeMarkdown markdown={long && !open ? `${short}${short.length < body.length ? "…" : ""}` : body} text={(plain) => <TaskLinks text={plain} />} />
      {long && (
        <button type="button" className="mt-0.5 text-[12px] font-medium text-accent hover:underline" onClick={() => setOpen(!open)} aria-expanded={open}>
          {open ? "less" : "more"}
        </button>
      )}
    </div>
  );
}
