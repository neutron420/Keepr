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
} from "lucide-react";
import { SecretSummary, Project } from "../types";
import { api } from "../api";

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

  return (
    <div className="flex-1 flex flex-col h-full overflow-hidden bg-white">
      {/* Top action bar: Project header & Env Tabs */}
      <div className="p-5 border-b border-slate-200 bg-white flex flex-col gap-4">
        <div className="flex items-center justify-between">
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

          <div className="flex items-center gap-2">
            <button
              onClick={onImportEnv}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-50 hover:bg-slate-100 border border-slate-200 text-slate-700 hover:text-slate-900 text-xs font-medium transition-all shadow-sm"
            >
              <Upload className="w-3.5 h-3.5 text-slate-600" />
              <span>Import .env</span>
            </button>

            <button
              onClick={onExportEnv}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-50 hover:bg-slate-100 border border-slate-200 text-slate-700 hover:text-slate-900 text-xs font-medium transition-all shadow-sm"
            >
              <Download className="w-3.5 h-3.5 text-slate-600" />
              <span>Export .env</span>
            </button>

            <button
              onClick={onAddSecret}
              className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-slate-900 hover:bg-slate-800 text-white text-xs font-medium shadow-md shadow-slate-900/10 transition-all"
            >
              <Plus className="w-4 h-4" />
              <span>Add Variable</span>
            </button>
          </div>
        </div>

        {/* Environment tabs & Search row */}
        <div className="flex items-center justify-between gap-4">
          {/* Environments */}
          <div className="flex items-center gap-1 p-1 bg-slate-100 rounded-xl border border-slate-200">
            {project.environments.map((env) => {
              const active = activeEnv === env;
              return (
                <button
                  key={env}
                  onClick={() => onSelectEnv(env)}
                  className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold transition-all capitalize ${
                    active
                      ? "bg-white text-slate-900 shadow-sm"
                      : "text-slate-500 hover:text-slate-900"
                  }`}
                >
                  {env}
                </button>
              );
            })}
          </div>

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
          <div className="h-64 border border-dashed border-slate-200 rounded-2xl flex flex-col items-center justify-center gap-3 p-6 text-center bg-slate-50/50">
            <div className="w-12 h-12 rounded-2xl bg-white border border-slate-200 shadow-sm flex items-center justify-center text-slate-400">
              <KeyRound className="w-6 h-6 text-amber-500" />
            </div>
            <div>
              <p className="text-sm font-semibold text-slate-800">
                No environment variables in '{activeEnv}'
              </p>
              <p className="text-xs text-slate-500 mt-1">
                Add keys manually or import existing .env configuration files.
              </p>
            </div>
            <div className="flex items-center gap-2 mt-2">
              <button
                onClick={onAddSecret}
                className="px-3.5 py-1.5 rounded-xl bg-slate-900 hover:bg-slate-800 text-white text-xs font-medium transition-all shadow-sm"
              >
                Add Secret
              </button>
              <button
                onClick={onImportEnv}
                className="px-3.5 py-1.5 rounded-xl bg-white hover:bg-slate-50 border border-slate-200 text-slate-700 text-xs font-medium transition-all shadow-sm"
              >
                Import .env
              </button>
            </div>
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
                        <div className="flex items-center gap-2 max-w-md">
                          <span
                            className={`truncate ${
                              isRevealed
                                ? "text-amber-900 bg-amber-50 px-2 py-0.5 rounded-md font-semibold select-all"
                                : "text-slate-400 tracking-wider"
                            }`}
                          >
                            {isRevealed ? revealedKeys[s.key] : s.masked_value}
                          </span>

                          {s.is_secret && (
                            <button
                              onClick={() => handleToggleReveal(s)}
                              className="text-slate-400 hover:text-slate-700 transition-colors p-1"
                              title={isRevealed ? "Hide value" : "Reveal plaintext"}
                            >
                              {isRevealed ? (
                                <EyeOff className="w-3.5 h-3.5" />
                              ) : (
                                <Eye className="w-3.5 h-3.5" />
                              )}
                            </button>
                          )}
                        </div>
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
                        <div className="flex items-center justify-end gap-1">
                          <button
                            onClick={() => handleCopySecret(s)}
                            className="p-1.5 rounded-lg hover:bg-slate-100 text-slate-500 hover:text-slate-900 transition-colors"
                            title="Copy secret (clears from clipboard in 30s)"
                          >
                            {isCopied ? (
                              <Check className="w-3.5 h-3.5 text-emerald-600" />
                            ) : (
                              <Copy className="w-3.5 h-3.5" />
                            )}
                          </button>

                          <button
                            onClick={() => onEditSecret(s)}
                            className="p-1.5 rounded-lg hover:bg-slate-100 text-slate-500 hover:text-slate-900 transition-colors"
                            title="Edit"
                          >
                            <Edit2 className="w-3.5 h-3.5" />
                          </button>

                          <button
                            onClick={() => {
                              if (
                                confirm(
                                  `Are you sure you want to delete secret '${s.key}'?`
                                )
                              ) {
                                onDeleteSecret(s.key);
                              }
                            }}
                            className="p-1.5 rounded-lg hover:bg-rose-50 text-slate-400 hover:text-rose-600 transition-colors"
                            title="Delete"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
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
