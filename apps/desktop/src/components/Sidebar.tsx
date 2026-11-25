import React, { useState } from "react";
import { Folder, Plus, Trash2, Search, Terminal } from "lucide-react";
import { Project, VaultStatus } from "../types";

interface SidebarProps {
  projects: Project[];
  selectedProject: Project | null;
  onSelectProject: (p: Project) => void;
  onNewProject: () => void;
  onDeleteProject: (name: string) => void;
  status: VaultStatus | null;
}

export const Sidebar: React.FC<SidebarProps> = ({
  projects,
  selectedProject,
  onSelectProject,
  onNewProject,
  onDeleteProject,
  status,
}) => {
  const [filter, setFilter] = useState("");

  const filteredProjects = projects.filter((p) =>
    p.name.toLowerCase().includes(filter.toLowerCase())
  );

  return (
    <aside className="w-64 border-r border-slate-200 bg-slate-50/70 flex flex-col justify-between select-none">
      <div className="p-3.5 flex flex-col gap-3">
        {/* Search */}
        <div className="relative">
          <Search className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-slate-400" />
          <input
            type="text"
            placeholder="Filter projects..."
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            className="w-full bg-white border border-slate-200 focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl pl-8 pr-3 py-2 text-xs text-slate-800 placeholder-slate-400 transition-all shadow-sm"
          />
        </div>

        {/* Section Header */}
        <div className="flex items-center justify-between px-1">
          <span className="text-[11px] font-bold text-slate-500 uppercase tracking-wider">
            Projects ({projects.length})
          </span>
          <button
            onClick={onNewProject}
            className="flex items-center gap-1 text-xs text-slate-900 hover:text-amber-600 font-semibold transition-colors"
            title="Create Project"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>New</span>
          </button>
        </div>

        {/* Projects List */}
        <div className="flex flex-col gap-1 overflow-y-auto max-h-[calc(100vh-250px)]">
          {filteredProjects.length === 0 ? (
            <div className="py-8 text-center text-xs text-slate-400">
              {projects.length === 0 ? "No projects yet." : "No matches found."}
            </div>
          ) : (
            filteredProjects.map((p) => {
              const isSelected = selectedProject?.id === p.id;
              return (
                <div
                  key={p.id}
                  onClick={() => onSelectProject(p)}
                  className={`group flex items-center justify-between px-3 py-2.5 rounded-xl cursor-pointer text-xs transition-all ${
                    isSelected
                      ? "bg-white border border-slate-200 text-slate-900 font-semibold shadow-sm"
                      : "hover:bg-slate-100 text-slate-600 hover:text-slate-900 border border-transparent"
                  }`}
                >
                  <div className="flex items-center gap-2.5 truncate">
                    <Folder
                      className={`w-4 h-4 shrink-0 ${
                        isSelected ? "text-amber-500" : "text-slate-400 group-hover:text-slate-600"
                      }`}
                    />
                    <span className="truncate">{p.name}</span>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <span className="text-[10px] px-2 py-0.5 rounded-full bg-slate-100 text-slate-500 font-mono font-medium">
                      {p.secret_count}
                    </span>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        if (
                          confirm(
                            `Are you sure you want to delete project '${p.name}' and all its secrets?`
                          )
                        ) {
                          onDeleteProject(p.name);
                        }
                      }}
                      className="opacity-0 group-hover:opacity-100 hover:text-rose-600 text-slate-400 p-1 rounded transition-all"
                      title="Delete Project"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>

      {/* CLI quicktip & Vault Info */}
      <div className="p-3.5 border-t border-slate-200 bg-white flex flex-col gap-2">
        <div className="p-3 rounded-xl bg-slate-50 border border-slate-200 flex flex-col gap-1.5 shadow-sm">
          <div className="flex items-center gap-1.5 text-[11px] font-semibold text-slate-700">
            <Terminal className="w-3.5 h-3.5 text-emerald-600" />
            <span>CLI Injection Ready</span>
          </div>
          <code className="text-[10px] text-slate-600 font-mono bg-white p-1.5 rounded-lg border border-slate-200 overflow-x-auto whitespace-pre">
            {`vault run ${selectedProject?.name || "app"} -- npm dev`}
          </code>
        </div>

        <div className="flex items-center justify-between text-[10px] text-slate-400 px-1 font-mono">
          <span>Gen: {status?.generation ?? 1}</span>
          <span>v{status?.format_version ?? 1}.0</span>
        </div>
      </div>
    </aside>
  );
};
