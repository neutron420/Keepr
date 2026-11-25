import React, { useState } from "react";
import {
  Eye,
  EyeOff,
  Copy,
  Check,
  Plus,
  Upload,
  Download,
  Trash2,
  Edit2,
  Search,
  KeyRound,
  Tag,
  Laptop,
  FlaskConical,
  ShieldCheck,
  Layers,
} from "lucide-react";
import { SecretSummary, Project } from "../types";
import { api } from "../api";
import { KeeprPatternCard } from "./KeeprPatternCard";
import { KeeprButtonGroup, type KeeprButtonGroupItem } from "./KeeprButtonGroup";
import { Button } from "@/components/ui/button";

interface SecretTableProps {
  project: Project;
  secrets: SecretSummary[];
  activeEnv: string;
  onSelectEnv: (env: string) => void;
  onAddSecret: () => void;
  onEditSecret: (s: SecretSummary) => void;
  onDeleteSecret: (key: string) => void;
  onImportEnv: () => void;
  onExportEnv: () => void;
  onSecretActivity?: () => void;
}

export const SecretTable: React.FC<SecretTableProps> = ({
  project,
  secrets,
  activeEnv,
  onSelectEnv,
  onAddSecret,
  onEditSecret,
  onDeleteSecret,
  onImportEnv,
  onExportEnv,
  onSecretActivity,
}) => {
  const [revealedKeys, setRevealedKeys] = useState<{ [key: string]: string }>({});
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [selectedCategory, setSelectedCategory] = useState<string>("ALL");

  const categories = Array.from(
    new Set(secrets.map((s) => s.category).filter(Boolean) as string[])
  );

  const filteredSecrets = secrets.filter((s) => {
    const matchesSearch = s.key.toLowerCase().includes(search.toLowerCase());
    const matchesCategory =
      selectedCategory === "ALL" || s.category === selectedCategory;
    return matchesSearch && matchesCategory;
  });

  const handleToggleReveal = async (s: SecretSummary) => {
    if (revealedKeys[s.key]) {
      const next = { ...revealedKeys };
      delete next[s.key];
      setRevealedKeys(next);
    } else {
      try {
        const plain = await api.revealSecret(project.name, activeEnv, s.key);
        setRevealedKeys((prev) => ({ ...prev, [s.key]: plain }));
        onSecretActivity?.();
      } catch (err) {
        alert("Failed to reveal secret: " + err);
      }
    }
  };

  const handleCopySecret = async (s: SecretSummary) => {
    try {
      let val = revealedKeys[s.key];
      if (!val) {
        val = await api.revealSecret(project.name, activeEnv, s.key);
        onSecretActivity?.();
      }
      await navigator.clipboard.writeText(val);
      setCopiedKey(s.key);
      setTimeout(() => setCopiedKey(null), 3000);
    } catch (err) {
      alert("Failed to copy secret: " + err);
    }
  };

  const getEnvMeta = (env: string): KeeprButtonGroupItem => {
    const label = env.charAt(0).toUpperCase() + env.slice(1);
    if (env === "development") {
      return {
        id: env,
        label,
        tooltip: "Local development secrets & configuration values",
        icon: <Laptop aria-hidden="true" />,
        pressed: activeEnv === env,
        onClick: () => onSelectEnv(env),
      };
    }
    if (env === "staging") {
      return {
        id: env,
        label,
        tooltip: "Pre-release staging environment variables",
        icon: <FlaskConical aria-hidden="true" />,
        pressed: activeEnv === env,
        onClick: () => onSelectEnv(env),
      };
    }
    if (env === "production") {
      return {
        id: env,
        label,
        tooltip: "Production credentials and live deployment keys",
        icon: <ShieldCheck aria-hidden="true" />,
        pressed: activeEnv === env,
        onClick: () => onSelectEnv(env),
      };
    }
    return {
      id: env,
      label,
      tooltip: `Custom '${env}' environment variables`,
      icon: <Layers aria-hidden="true" />,
      pressed: activeEnv === env,
      onClick: () => onSelectEnv(env),
    };
  };

  return (
    <div className="flex-1 flex flex-col h-full overflow-hidden bg-white">
      {/* Top action bar: Project header & Env Tabs */}
      <div className="p-5 border-b border-slate-200 bg-white flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-xl font-bold text-slate-900 tracking-tight flex items-center gap-2">
              <span>{project.name}</span>
              {project.description && (
                <span className="text-xs font-normal text-slate-500">
                  — {project.description}
                </span>
              )}
            </h1>
          </div>

          <KeeprButtonGroup
            ariaLabel="Environment actions"
            size="sm"
            items={[
              {
                id: "import-env",
                label: "Import .env",
                tooltip: `Parse and encrypt .env entries into '${activeEnv}'`,
                icon: <Upload aria-hidden="true" />,
                onClick: onImportEnv,
              },
              {
                id: "export-env",
                label: "Export .env",
                tooltip: `Export '${activeEnv}' variables in .env format`,
                icon: <Download aria-hidden="true" />,
                onClick: onExportEnv,
              },
              {
                id: "add-variable",
                label: "Add Variable",
                tooltip: `Create a new variable in '${activeEnv}'`,
                icon: <Plus aria-hidden="true" />,
                onClick: onAddSecret,
              },
            ]}
          />
        </div>

        {/* Environment tabs & Search row */}
        <div className="flex flex-wrap items-center justify-between gap-4">
          <KeeprButtonGroup
            ariaLabel="Project environments"
            size="sm"
            items={project.environments.map(getEnvMeta)}
          />

          {/* Search & Category Filter */}
          <div className="flex items-center gap-2">
            {categories.length > 0 && (
              <select
                value={selectedCategory}
                onChange={(e) => setSelectedCategory(e.target.value)}
                className="bg-slate-50 border border-slate-200 text-xs text-slate-700 rounded-xl px-3 py-2 focus:outline-none focus:border-amber-500 focus:bg-white transition-all"
              >
                <option value="ALL">All Categories</option>
                {categories.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </select>
            )}

            <div className="relative w-64">
              <Search className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-slate-400" />
              <input
                type="text"
                placeholder="Search secrets in this env..."
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                className="w-full bg-slate-50 border border-slate-200 focus:border-amber-500 focus:bg-white focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl pl-9 pr-3 py-2 text-xs text-slate-800 placeholder-slate-400 transition-all"
              />
            </div>
          </div>
        </div>
      </div>

      {/* Secret list table */}
      <div className="flex-1 overflow-y-auto p-5">
        {filteredSecrets.length === 0 ? (
          <div className="flex items-center justify-center py-8">
            <KeeprPatternCard
              className="max-w-sm shadow-sm"
              badgeIcon={<KeyRound aria-hidden="true" />}
              badgeLabel="Environment"
              title={`No variables in '${activeEnv}'`}
              description="Add encrypted keys manually or import an existing .env configuration file."
              ctaLabel="Add Secret"
              onCtaClick={onAddSecret}
              secondaryCta={
                <Button type="button" variant="outline" onClick={onImportEnv}>
                  Import .env
                </Button>
              }
            />
          </div>
        ) : (
          <div className="border border-slate-200 rounded-2xl overflow-hidden bg-white shadow-sm">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="border-b border-slate-200 bg-slate-50/80 text-[11px] font-bold text-slate-500 uppercase tracking-wider">
                  <th className="py-3 px-5">Key</th>
                  <th className="py-3 px-5">Value</th>
                  <th className="py-3 px-5 w-36">Category</th>
                  <th className="py-3 px-5 w-28 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 text-xs">
                {filteredSecrets.map((s) => {
                  const isRevealed = Boolean(revealedKeys[s.key]);
                  const isCopied = copiedKey === s.key;
                  return (
                    <tr
                      key={s.id}
                      className="hover:bg-slate-50/70 transition-colors group"
                    >
                      {/* Key */}
                      <td className="py-3.5 px-5 font-mono font-semibold text-slate-900">
                        <div className="flex items-center gap-2">
                          <span>{s.key}</span>
                          {!s.is_secret && (
                            <span className="text-[10px] px-2 py-0.5 rounded-full bg-slate-100 text-slate-600 font-sans font-medium">
                              plain
                            </span>
                          )}
                        </div>
                      </td>

                      {/* Value (masked or revealed) */}
                      <td className="py-3.5 px-5 font-mono">
                        <span
                          className={`block max-w-md truncate ${
                            isRevealed
                              ? "text-amber-900 bg-amber-50 px-2 py-0.5 rounded-md font-semibold select-all"
                              : "text-slate-400 tracking-wider"
                          }`}
                        >
                          {isRevealed ? revealedKeys[s.key] : s.masked_value}
                        </span>
                      </td>

                      {/* Category */}
                      <td className="py-3.5 px-5">
                        {s.category ? (
                          <span className="inline-flex items-center gap-1 text-[11px] font-medium px-2.5 py-0.5 rounded-full bg-slate-100 text-slate-700 border border-slate-200">
                            <Tag className="w-2.5 h-2.5 text-slate-500" />
                            {s.category}
                          </span>
                        ) : (
                          <span className="text-slate-300 text-sm">—</span>
                        )}
                      </td>

                      {/* Actions */}
                      <td className="py-3.5 px-5 text-right">
                        <div className="flex items-center justify-end">
                          <KeeprButtonGroup
                            ariaLabel={`Actions for ${s.key}`}
                            size="icon-sm"
                            items={[
                              ...(s.is_secret
                                ? [
                                    {
                                      id: "reveal",
                                      ariaLabel: isRevealed
                                        ? `Hide ${s.key}`
                                        : `Reveal ${s.key}`,
                                      tooltip: isRevealed
                                        ? "Mask plaintext value"
                                        : "Reveal decrypted plaintext",
                                      icon: isRevealed ? (
                                        <EyeOff aria-hidden="true" />
                                      ) : (
                                        <Eye aria-hidden="true" />
                                      ),
                                      pressed: isRevealed,
                                      onClick: () => handleToggleReveal(s),
                                    },
                                  ]
                                : []),
                              {
                                id: "copy",
                                ariaLabel: `Copy ${s.key}`,
                                tooltip: "Copy decrypted value to clipboard",
                                icon: isCopied ? (
                                  <Check className="text-emerald-600" aria-hidden="true" />
                                ) : (
                                  <Copy aria-hidden="true" />
                                ),
                                onClick: () => handleCopySecret(s),
                              },
                              {
                                id: "edit",
                                ariaLabel: `Edit ${s.key}`,
                                tooltip: "Edit value, category, or masking",
                                icon: <Edit2 aria-hidden="true" />,
                                onClick: () => onEditSecret(s),
                              },
                              {
                                id: "delete",
                                ariaLabel: `Delete ${s.key}`,
                                tooltip: "Remove variable from environment",
                                icon: <Trash2 aria-hidden="true" />,
                                className: "hover:text-rose-600",
                                onClick: () => {
                                  if (
                                    confirm(
                                      `Are you sure you want to delete secret '${s.key}'?`
                                    )
                                  ) {
                                    onDeleteSecret(s.key);
                                  }
                                },
                              },
                            ]}
                          />
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};
