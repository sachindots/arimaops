// Small shared HUD pieces.

import { motion, useReducedMotion } from "framer-motion";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import type { AgentState, ReviewState, SessionState, Tokens } from "../data/types";
import { reviewStyle, sessionLabel, stateStyle } from "../theme/tokens";
import { Lion } from "./brand/Lion";

/** The agent's role, in its colour. */
export function RoleBadge({ role, color, compact = false }: { role: string; color: string; compact?: boolean }) {
  return (
    <span
      className={`inline-flex items-center truncate rounded-lg border font-medium ${
        compact ? "max-w-full px-1 py-0 text-[12px] leading-[14px]" : "max-w-[18ch] px-1.5 py-0.5 text-[12px] leading-tight"
      }`}
      style={{ color, borderColor: `${color}66`, backgroundColor: `${color}18` }}
      title={role}
    >
      {role}
    </span>
  );
}

/** The agent's state; when its session isn't running, that instead (a stopped agent isn't "Idle"). */
export function StateChip({ state, session, blink = true }: { state: AgentState; session?: SessionState; blink?: boolean }) {
  if (session && session !== "running")
    return (
      <span className="chip chip-dot" style={{ ["--c" as string]: session === "failed" ? "#ef4444" : "#6b7280" }}>
        {sessionLabel[session]}
      </span>
    );
  const st = stateStyle[state];
  return (
    <span className={`chip chip-dot ${blink && state === "needs-input" ? "blink" : ""}`} style={{ ["--c" as string]: st.color }}>
      {st.label}
    </span>
  );
}

export function ReviewChip({ review, merged }: { review: ReviewState; merged?: boolean }) {
  const st = merged ? { label: "Merged", color: "#2ea043" } : reviewStyle[review];
  return (
    <span className="chip chip-dot" style={{ ["--c" as string]: st.color }}>
      {st.label}
    </span>
  );
}

/** The ArimaOps lion in the project accent. */
export function Logo({ size = 32 }: { size?: number }) {
  return <Lion size={size} className="text-accent" />;
}

/** An agent's avatar: crisp rounded-lg square badge with its initial. */
export function Portrait({ color, lead, size = 32, name }: { color: string; lead: boolean; size?: number; name?: string }) {
  return (
    <span
      className={`inline-flex shrink-0 items-center justify-center rounded-lg font-semibold text-white shadow-2xs ${
        lead ? "ring-2 ring-[var(--accent)]/60" : ""
      }`}
      style={{
        width: size,
        height: size,
        fontSize: [12, 13, 15, 20, 28].reduce((a, b) => (Math.abs(b - size * 0.42) < Math.abs(a - size * 0.42) ? b : a)),
        background: color || "var(--accent)",
      }}
      title={lead ? "Lead" : undefined}
      aria-hidden
    >
      {name ? name.trim().charAt(0).toUpperCase() : ""}
    </span>
  );
}

export function Dot({ color, size = 10 }: { color: string; size?: number }) {
  return <i className="inline-block shrink-0 rounded-full" style={{ width: size, height: size, background: color }} />;
}

export function SectionTitle({ children }: { children: ReactNode }) {
  return <h3 className="mb-2 text-[15px] font-semibold text-ink">{children}</h3>;
}

/**
 * A setting: label and help on the left, the control on the right when the field itself is wide enough (a container
 * query, so a field in a half-width column or a narrow dialog stays stacked).
 */
export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="@container">
      <label className="grid gap-1.5 @[560px]:grid-cols-[minmax(180px,2fr)_minmax(0,3fr)] @[560px]:items-start @[560px]:gap-x-8">
        <span className="flex flex-col gap-0.5 @[560px]:pt-1.5">
          <span className="text-[13px] font-medium text-ink">{label}</span>
          {hint && <span className="text-[12px] leading-5 text-muted">{hint}</span>}
        </span>
        <span className="min-w-0">{children}</span>
      </label>
    </div>
  );
}

export function Tabs<T extends string>({ tabs, value, onChange }: { tabs: { id: T; label: ReactNode }[]; value: T; onChange: (id: T) => void }) {
  const pill = useId();
  const reduce = useReducedMotion();
  return (
    <div role="tablist" className="no-scrollbar inline-flex max-w-full gap-1 overflow-x-auto rounded-lg border border-[var(--border-hairline)] bg-cream-2 p-1">
      {tabs.map((t) => (
        <button
          key={t.id}
          role="tab"
          aria-selected={value === t.id}
          className={`relative shrink-0 cursor-pointer whitespace-nowrap rounded-lg px-3 py-1 text-[12px] font-semibold transition-colors ${
            value === t.id ? "text-ink" : "text-muted hover:text-ink"
          }`}
          onClick={() => onChange(t.id)}
        >
          {value === t.id && (
            <motion.span layoutId={pill} aria-hidden className="absolute inset-0 rounded-lg bg-cream shadow-2xs" transition={reduce ? { duration: 0 } : { type: "spring", stiffness: 520, damping: 38 }} />
          )}
          <span className="relative">{t.label}</span>
        </button>
      ))}
    </div>
  );
}

/** Re-renders every `ms` so relative times stay fresh. */
export function useNow(ms = 1000): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), ms);
    return () => window.clearInterval(id);
  }, [ms]);
  return now;
}

export function ago(iso: string, now: number): string {
  const s = Math.max(0, Math.round((now - Date.parse(iso)) / 1000));
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  return h < 24 ? `${h}h` : `${Math.floor(h / 24)}d`;
}

const short = (n: number) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `${Math.round(n / 1e3)}k` : String(n));

/** Tokens read from the CLI's own logs: total, with the split in the tooltip. */
export function TokensChip({ usage }: { usage: Tokens }) {
  const total = usage.input + usage.cached + usage.output;
  return (
    <span className="chip text-[12px]" title={`${short(usage.input)} fresh input · ${short(usage.cached)} from cache · ${short(usage.output)} output`}>
      {short(total)} tok
    </span>
  );
}

/** Tokens as 1.2k / 34k / 3.4M. */
export function fmtTokens(n: number): string {
  return n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `${(n / 1e3).toFixed(n >= 1e4 ? 0 : 1)}k` : String(Math.round(n));
}

/** Estimated cost: $0.42, $12.30, $1.2k. */
export function fmtUsd(n: number): string {
  return n >= 1000 ? `$${(n / 1000).toFixed(1)}k` : `$${n.toFixed(n >= 100 ? 0 : 2)}`;
}

/** Counts up (or down) to `value` over ~0.6 s, for live numbers. Jumps straight there when motion is reduced. */
export function useCountUp(value: number): number {
  const [shown, setShown] = useState(value);
  const now = useRef(value); // what's on screen, to animate from
  useEffect(() => {
    const set = (v: number) => setShown((now.current = v));
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return set(value);
    const from = now.current;
    const start = performance.now();
    let raf = 0;
    const step = (t: number) => {
      const k = Math.min(1, (t - start) / 600);
      set(from + (value - from) * (1 - (1 - k) ** 3));
      if (k < 1) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [value]);
  return shown;
}

/** A number that counts to its new value (see useCountUp). */
export function Num({ value, format = (n: number) => String(Math.round(n)) }: { value: number; format?: (n: number) => string }) {
  return <>{format(useCountUp(value))}</>;
}

/** True for about a second after `value` changes (not on the first render): for a one-off ring when something just happened. */
export function useFlash(value: unknown): boolean {
  const [on, setOn] = useState(false);
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    setOn(true);
    const t = window.setTimeout(() => setOn(false), 1000);
    return () => window.clearTimeout(t);
  }, [value]);
  return on;
}

/** A small line-and-area chart of `data` (oldest first). */
export function Sparkline({ data, color = "var(--accent)", width = 96, height = 24, label }: { data: number[]; color?: string; width?: number; height?: number; label?: string }) {
  const id = useId();
  const max = Math.max(1, ...data);
  const step = data.length > 1 ? width / (data.length - 1) : width;
  const pts = data.map((v, i) => [i * step, height - 2 - (v / max) * (height - 4)] as const);
  const line = pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  return (
    <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`} role="img" aria-label={label ?? "Activity"} preserveAspectRatio="none" className="max-w-full shrink-0 overflow-visible">
      <defs>
        <linearGradient id={id} x1="0" x2="0" y1="0" y2="1">
          <stop offset="0" style={{ stopColor: color }} stopOpacity="0.35" />
          <stop offset="1" style={{ stopColor: color }} stopOpacity="0" />
        </linearGradient>
      </defs>
      {pts.length > 1 && <path d={`${line} L${width},${height} L0,${height} Z`} fill={`url(#${id})`} className="spark-fade" />}
      {pts.length > 1 && <path d={line} fill="none" style={{ stroke: color }} strokeWidth="1.5" strokeLinejoin="round" strokeLinecap="round" pathLength={1} className="spark-draw" />}
    </svg>
  );
}

/** A thin glowing bar: `value` of `max`. */
export function Meter({ value, max, color = "var(--accent)", label }: { value: number; max: number; color?: string; label: string }) {
  const pct = max > 0 ? Math.min(100, (value / max) * 100) : 0;
  return (
    <div className="hud-meter" role="meter" aria-label={label} aria-valuenow={Math.round(value)} aria-valuemin={0} aria-valuemax={Math.round(max)} style={{ ["--c" as string]: color }}>
      <i style={{ width: `${pct}%` }} />
    </div>
  );
}

