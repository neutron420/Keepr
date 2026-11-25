import React, { useState } from "react";
import { X, FolderPlus } from "lucide-react";

interface ProjectModalProps {
  isOpen: boolean;
  onClose: () => void;
  onCreate: (name: string, description?: string) => void;
}

export const ProjectModal: React.FC<ProjectModalProps> = ({
  isOpen,
  onClose,
  onCreate,
}) => {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");

  if (!isOpen) return null;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return alert("Project name is required");
    onCreate(name.trim(), description.trim() || undefined);
    setName("");
    setDescription("");
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 backdrop-blur-sm p-4">
      <div className="w-full max-w-md rounded-2xl bg-white border border-slate-200 shadow-2xl overflow-hidden flex flex-col">
        {/* Header */}
        <div className="px-5 py-4 border-b border-slate-100 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <div className="w-7 h-7 rounded-lg bg-amber-50 border border-amber-200 flex items-center justify-center">
              <FolderPlus className="w-4 h-4 text-amber-600" />
            </div>
            <h2 className="text-sm font-semibold text-slate-800">New Project</h2>
          </div>
          <button
            onClick={onClose}
            className="text-slate-400 hover:text-slate-600 transition-colors p-1"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Form Body */}
        <form onSubmit={handleSubmit} className="p-5 flex flex-col gap-4 text-xs">
          <div className="flex flex-col gap-1.5">
            <label className="text-slate-700 font-medium">Project Name</label>
            <input
              type="text"
              required
              autoFocus
              placeholder="e.g. backend-api, my-nextjs-app"
              value={name}
              onChange={(e) => setName(e.target.value.toLowerCase().replace(/[^a-z0-9-_]/g, ""))}
              className="bg-slate-50 border border-slate-200 focus:border-amber-500 focus:bg-white focus:outline-none rounded-lg px-3 py-2 text-slate-900 font-mono transition-colors"
            />
            <span className="text-[10px] text-slate-400">
              Alphanumeric characters, dashes, and underscores only.
            </span>
          </div>

          <div className="flex flex-col gap-1.5">
            <label className="text-slate-700 font-medium">Description (Optional)</label>
            <input
              type="text"
              placeholder="Brief description of this service or app"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              className="bg-slate-50 border border-slate-200 focus:border-amber-500 focus:bg-white focus:outline-none rounded-lg px-3 py-2 text-slate-900 transition-colors"
            />
          </div>

          <div className="flex items-center justify-end gap-2 pt-3 border-t border-slate-100">
            <button
              type="button"
              onClick={onClose}
              className="px-3.5 py-2 rounded-lg bg-slate-100 hover:bg-slate-200 border border-slate-200 text-slate-700 font-medium transition-all"
            >
              Cancel
            </button>
            <button
              type="submit"
              className="px-4 py-2 rounded-lg bg-slate-900 hover:bg-slate-800 text-white font-medium shadow-sm transition-all"
            >
              Create Project
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
