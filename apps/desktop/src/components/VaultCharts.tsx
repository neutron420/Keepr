"use client";

import { EChartsAreaChart, type ChartConfig as AreaChartConfig } from "@/components/evilcharts/charts/echarts-area-chart";
import { EChartsRadialChart, type ChartConfig as RadialChartConfig } from "@/components/evilcharts/charts/echarts-radial-chart";
import { cn } from "@/lib/utils";
import { useEffect, useState } from "react";
import type { DashboardMetrics } from "../types";

const LATENCY_SERIES = [
  {
    key: "p99",
    label: "Peak",
    tooltip: "Peak (P99) — Slowest 1% of vault operations",
    color: "#D41F12",
  },
  {
    key: "p95",
    label: "Heavy",
    tooltip: "Heavy Load (P95) — 95th percentile response time",
    color: "#F37A00",
  },
  {
    key: "p75",
    label: "Busy",
    tooltip: "Busy Load (P75) — 75th percentile response time",
    color: "#62C9D4",
  },
  {
    key: "p50",
    label: "Typical",
    tooltip: "Typical / Median (P50) — Everyday vault speed",
    color: "#007292",
  },
] as const;

const latencyChartConfig = {
  p99: { label: "Peak (P99)", colors: { light: ["#f87171"], dark: ["#D41F12"] } },
  p95: { label: "Heavy (P95)", colors: { light: ["#fbbf24"], dark: ["#F37A00"] } },
  p75: { label: "Busy (P75)", colors: { light: ["#60a5fa"], dark: ["#62C9D4"] } },
  p50: { label: "Typical (P50)", colors: { light: ["#93c5fd"], dark: ["#007292"] } },
} satisfies AreaChartConfig;

export function EChartsLatencyAreaChart({ metrics }: { metrics: DashboardMetrics | null }) {
  const [selected, setSelected] = useState<string | null>(null);

  const rawSeries = metrics?.latency_series ?? [];
  const latestPoint =
    rawSeries.length > 0
      ? rawSeries[rawSeries.length - 1]
      : { timestamp: Math.floor(Date.now() / 1000), p99: 0, p95: 0, p75: 0, p50: 0 };

  const chartData = rawSeries.map((pt) => ({
    time: new Date(pt.timestamp * 1000).toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      hour12: false,
    }),
    p99: pt.p99,
    p95: pt.p95,
    p75: pt.p75,
    p50: pt.p50,
  }));

  return (
    <div className="flex h-full w-full flex-col p-4">
      <div className="mb-2 flex items-center justify-between gap-2">
        <span className="text-muted-foreground text-xs font-medium">Vault Speed</span>
        <span className="text-muted-foreground/80 text-[11px]">Response Time</span>
      </div>
      <div className="grid grid-cols-2 gap-y-2 sm:grid-cols-4 sm:gap-y-3">
        {LATENCY_SERIES.map(({ key, label, tooltip, color }) => {
          const latest = latestPoint[key];
          return (
            <button
              key={key}
              type="button"
              title={tooltip}
              onClick={() => setSelected((prev) => (prev === key ? null : key))}
              className={cn(
                "border-border flex cursor-pointer flex-row items-center gap-1.5 px-2.5 text-left transition-opacity sm:flex-col sm:items-start sm:gap-1 sm:px-2.5 sm:first:pl-0.5 sm:[&:not(:first-child)]:border-l [&:nth-child(even)]:border-l",
                selected !== null && selected !== key && "opacity-40",
              )}
            >
              <div className="text-primary flex items-center gap-1.5 text-[11px] font-medium whitespace-nowrap sm:text-xs">
                <span className="size-2 shrink-0 rounded-[2px]" style={{ backgroundColor: color }} />
                {label}
              </div>
              <span className="text-muted-foreground text-xs sm:hidden">–</span>
              <div className="leading-none">
                <span className="text-primary text-sm font-medium tracking-tight sm:text-xl">
                  {latest}
                </span>
                <span className="text-muted-foreground ml-0.5 text-xs font-light sm:ml-1 sm:text-sm">
                  ms
                </span>
              </div>
            </button>
          );
        })}
      </div>
      <EChartsAreaChart
        data={chartData}
        config={latencyChartConfig}
        xDataKey="time"
        className="mt-2.5 min-h-0 w-full flex-1"
        curveType="linear"
        enableHoverHighlight
        selectedDataKey={selected}
        onSelectionChange={setSelected}
      >
        <EChartsAreaChart.Grid />
        <EChartsAreaChart.XAxis
          dataKey="time"
          label="Activity Time"
          tickFormatter={(value) => value}
        />
        <EChartsAreaChart.YAxis />
        <EChartsAreaChart.Tooltip />
        <EChartsAreaChart.Area dataKey="p50" variant="gradient" strokeVariant="solid" isClickable />
        <EChartsAreaChart.Area dataKey="p75" variant="gradient" strokeVariant="solid" isClickable />
        <EChartsAreaChart.Area dataKey="p95" variant="gradient" strokeVariant="solid" isClickable />
        <EChartsAreaChart.Area dataKey="p99" variant="gradient" strokeVariant="solid" isClickable />
      </EChartsAreaChart>
    </div>
  );
}

const TIER_SWATCHES: Record<string, string> = {
  production: "bg-[#dc2626] dark:bg-[#ef4444]",
  staging: "bg-[#d97706] dark:bg-[#f59e0b]",
  development: "bg-[#2563eb] dark:bg-[#3b82f6]",
  custom: "bg-[#0f172a] dark:bg-white",
};

const radialChartConfig = {
  production: { label: "Production", colors: { light: ["#dc2626"], dark: ["#ef4444"] } },
  staging: { label: "Staging", colors: { light: ["#d97706"], dark: ["#f59e0b"] } },
  development: { label: "Development", colors: { light: ["#2563eb"], dark: ["#3b82f6"] } },
  custom: { label: "Custom Envs", colors: { light: ["#0f172a"], dark: ["#ffffff"] } },
} satisfies RadialChartConfig;

const formatCount = (value: number) => value.toLocaleString("en-US");

function useCompactRings() {
  const [compact, setCompact] = useState(false);

  useEffect(() => {
    const query = window.matchMedia("(max-width: 639px)");
    const sync = () => setCompact(query.matches);
    sync();
    query.addEventListener("change", sync);
    return () => query.removeEventListener("change", sync);
  }, []);

  return compact;
}

export function EChartsCacheTiersRadialChart({ metrics }: { metrics: DashboardMetrics | null }) {
  const compact = useCompactRings();

  const total = metrics?.total_variables ?? 0;
  const tiers = (metrics?.environment_tiers ?? [
    { name: "production", label: "Production", count: 0 },
    { name: "staging", label: "Staging", count: 0 },
    { name: "development", label: "Development", count: 0 },
    { name: "custom", label: "Custom Envs", count: 0 },
  ]).map((t) => ({
    ...t,
    swatch: TIER_SWATCHES[t.name] ?? "bg-[#0f172a] dark:bg-white",
  }));

  const stats = [
    { name: "secrets", label: "Sealed Secrets", value: metrics?.total_secrets ?? 0 },
    { name: "projects", label: "Projects", value: metrics?.project_count ?? 0 },
    { name: "configs", label: "Plaintext Keys", value: metrics?.total_configs ?? 0 },
    { name: "generation", label: "Vault Rev", value: metrics?.vault_generation ?? 0 },
  ];

  const chartData = [...tiers]
    .reverse()
    .map(({ name, count }) => ({ name, share: total > 0 ? (count / total) * 100 : 0 }));

  return (
    <div className="flex h-full w-full flex-col gap-2 p-3 sm:gap-3 sm:p-4">
      <div className="flex min-h-0 flex-1 gap-3 sm:gap-4">
        <div className="relative min-h-0 flex-1 sm:-mb-10">
          <EChartsRadialChart
            data={chartData}
            config={radialChartConfig}
            nameKey="name"
            variant="semi"
            max={100}
            innerRadius="38%"
            outerRadius="96%"
            className="h-full w-full"
          >
            <EChartsRadialChart.RadialBar
              dataKey="share"
              barSize={compact ? 7 : 13}
              cornerRadius={compact ? 4 : 7}
            />
          </EChartsRadialChart>
        </div>

        <div className="grid shrink-0 grid-cols-2 content-center gap-x-4 gap-y-5 sm:w-[40%] sm:max-w-64">
          {stats.map(({ name, label, value }) => (
            <div key={name} className="flex flex-col gap-1">
              <span className="text-muted-foreground truncate text-xs sm:text-sm">{label}</span>
              <span className="text-primary text-lg leading-none font-medium tabular-nums sm:text-xl">
                {formatCount(value)}
              </span>
            </div>
          ))}
        </div>
      </div>

      <div className="grid shrink-0 grid-cols-2 gap-x-4 gap-y-2 border-t pt-2 sm:grid-cols-4 sm:gap-y-3 sm:pt-3">
        {tiers.map(({ name, label, count: hits, swatch }) => (
          <div key={name} className="flex flex-col gap-1">
            <div className="flex items-center gap-1.5">
              <span className={cn("size-2.5 shrink-0 rounded-[3px]", swatch)} />
              <span className="text-primary truncate text-xs">{label}</span>
            </div>
            <span className="text-muted-foreground text-xs tabular-nums">
              {formatCount(hits)}/{formatCount(total)} (
              {total > 0 ? Math.round((hits / total) * 100) : 0}%)
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

const benchmarkChartConfig = {
  actual: { label: "Encrypted Secrets", colors: { light: ["#0a0a0a"], dark: ["#ffffff"] } },
  target: { label: "Total Variables", colors: { light: ["#a1a1aa"], dark: ["#666"] } },
} satisfies AreaChartConfig;

export function EChartsBenchmarkAreaChart({ metrics }: { metrics: DashboardMetrics | null }) {
  const rawGrowth = metrics?.growth_series ?? [];
  const multiDay =
    rawGrowth.length > 1 &&
    new Date(rawGrowth[0].timestamp * 1000).toDateString() !==
      new Date(rawGrowth[rawGrowth.length - 1].timestamp * 1000).toDateString();

  const chartData = rawGrowth.map((pt) => {
    const d = new Date(pt.timestamp * 1000);
    return {
      date: multiDay
        ? d.toLocaleDateString([], { month: "short", day: "numeric" })
        : d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false }),
      actual: pt.actual,
      target: pt.target,
    };
  });

  const latest =
    chartData.length > 0 ? chartData[chartData.length - 1] : { date: "Now", actual: 0, target: 0 };
  const coverage = latest.target > 0 ? (latest.actual / latest.target) * 100 : 0;

  return (
    <div className="flex h-full w-full flex-col p-4">
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-1">
          <span className="text-muted-foreground text-xs">Sealed secrets</span>
          <div className="flex items-baseline gap-2">
            <span className="text-primary text-2xl font-semibold tracking-tight sm:text-3xl">
              {latest.actual}
            </span>
            <span className="text-sm font-medium text-emerald-500">
              {coverage.toFixed(1)}% encrypted
            </span>
          </div>
        </div>

        <div className="flex flex-col items-end gap-1.5 pt-1">
          <div className="text-muted-foreground flex items-center gap-2 text-xs">
            <svg className="text-primary" width="18" height="2" viewBox="0 0 18 2" aria-hidden>
              <line x1="0" y1="1" x2="18" y2="1" stroke="currentColor" strokeWidth="2" />
            </svg>
            Secrets
          </div>
          <div className="text-muted-foreground flex items-center gap-2 text-xs">
            <svg width="18" height="2" viewBox="0 0 18 2" aria-hidden>
              <line
                x1="0"
                y1="1"
                x2="18"
                y2="1"
                stroke="currentColor"
                strokeWidth="2"
                strokeDasharray="4 3"
              />
            </svg>
            Total Keys
          </div>
        </div>
      </div>

      <EChartsAreaChart
        data={chartData}
        config={benchmarkChartConfig}
        xDataKey="date"
        className="mt-4 min-h-0 w-full flex-1"
        curveType="smooth"
      >
        <EChartsAreaChart.Grid />
        <EChartsAreaChart.XAxis dataKey="date" tickFormatter={(value) => value} />
        <EChartsAreaChart.YAxis />
        <EChartsAreaChart.Tooltip />
        <EChartsAreaChart.Area dataKey="target" variant="none" strokeVariant="dashed" />
        <EChartsAreaChart.Area dataKey="actual" variant="lines" strokeVariant="solid" />
      </EChartsAreaChart>
    </div>
  );
}
