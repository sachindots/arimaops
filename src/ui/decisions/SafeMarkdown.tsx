import { Fragment, type ReactNode } from "react";

/**
 * Safe React-element Markdown renderer for specs, plans, rationales, and summaries.
 * Supports headings (#, ##, ###), bullet and numbered lists, fenced code blocks (```),
 * inline `code`, and **bold** spans without interpreting raw HTML.
 * `text` renders the plain runs between those spans (task links, for one).
 */
export function SafeMarkdown({ markdown, text }: { markdown: string; text?: (plain: string) => ReactNode }) {
  const chunks = markdown.split(/(```[\s\S]*?```)/g);
  return (
    <div className="flex min-w-0 flex-col gap-2 text-[13px] leading-6 text-ink [overflow-wrap:anywhere]">
      {chunks.map((chunk, ci) => {
        if (chunk.startsWith("```") && chunk.endsWith("```")) {
          const inner = chunk.replace(/^```[\w-]*\n?/, "").replace(/\n?```$/, "");
          return (
            <pre
              key={ci}
              className="my-1 overflow-x-auto rounded-lg border border-[var(--border-hairline)] bg-cream-2 px-3 py-2 text-[12px] leading-5 text-ink"
            >
              {inner}
            </pre>
          );
        }
        const lines = chunk.split("\n");
        return (
          <Fragment key={ci}>
            {lines.map((line, li) => {
              const trimmed = line.trim();
              if (!trimmed) return null;
              if (trimmed.startsWith("### ")) {
                return (
                  <h4 key={li} className="m-0 mt-1 text-[13px] font-semibold text-ink">
                    <InlineMarkdown text={trimmed.slice(4)} render={text} />
                  </h4>
                );
              }
              if (trimmed.startsWith("## ")) {
                return (
                  <h3 key={li} className="m-0 mt-1.5 text-[15px] font-semibold text-ink">
                    <InlineMarkdown text={trimmed.slice(3)} render={text} />
                  </h3>
                );
              }
              if (trimmed.startsWith("# ")) {
                return (
                  <h2 key={li} className="m-0 mt-1.5 text-[15px] font-semibold text-ink">
                    <InlineMarkdown text={trimmed.slice(2)} render={text} />
                  </h2>
                );
              }
              const item = /^([-*•]|\d{1,2}[.)]|\([a-z0-9]\))\s+(.*)$/.exec(trimmed);
              if (item) {
                return (
                  <div key={li} className="flex items-baseline gap-2 pl-1">
                    <span className="min-w-4 shrink-0 text-right font-medium text-accent">{/^[-*•]$/.test(item[1]) ? "•" : item[1]}</span>
                    <span className="min-w-0 flex-1">
                      <InlineMarkdown text={item[2]} render={text} />
                    </span>
                  </div>
                );
              }
              return (
                <p key={li} className="m-0">
                  <InlineMarkdown text={line} render={text} />
                </p>
              );
            })}
          </Fragment>
        );
      })}
    </div>
  );
}

function InlineMarkdown({ text, render }: { text: string; render?: (plain: string) => ReactNode }) {
  const parts = text.split(/(`[^`]+`|\*\*[^*]+\*\*)/g);
  return (
    <>
      {parts.map((part, i) => {
        if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
          return (
            <code
              key={i}
              className="rounded-md bg-cream-2 box-decoration-clone px-1 py-px font-term text-[12px] text-ink"
            >
              {part.slice(1, -1)}
            </code>
          );
        }
        if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
          return (
            <strong key={i} className="font-semibold text-ink">
              {part.slice(2, -2)}
            </strong>
          );
        }
        return <Fragment key={i}>{render ? render(part) : part}</Fragment>;
      })}
    </>
  );
}
