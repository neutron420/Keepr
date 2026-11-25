import React, { useState, useEffect } from "react";
import { X, Upload, Copy, Check, FileText } from "lucide-react";
import { api } from "../api";

interface EnvImportExportModalProps {
  isOpen: boolean;
  initialMode: "import" | "export";
  onClose: () => void;
  projectName: string;
  envName: string;
  onImportComplete: () => void;
}

export const EnvImportExportModal: React.FC<EnvImportExportModalProps> = ({
  isOpen,
  initialMode,
  onClose,
  projectName,
  envName,
  onImportComplete,
}) => {
  const [mode, setMode] = useState<"import" | "export">(initialMode);
  const [importContent, setImportContent] = useState("");
  const [overwrite, setOverwrite] = useState(true);
  const [exportContent, setExportContent] = useState("");
  const [copied, setCopied] = useState(false);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    setMode(initialMode);
  }, [initialMode, isOpen]);

  useEffect(() => {
    if (isOpen && mode === "export") {
      setLoading(true);
      api
        .exportEnv(projectName, envName)
        .then((res) => setExportContent(res))
        .catch((err) => alert("Export failed: " + err))
        .finally(() => setLoading(false));
    }
  }, [isOpen, mode, projectName, envName]);

  if (!isOpen) return null;

  const handleImportSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!importContent.trim()) return alert("Please enter .env content");

    try {
      setLoading(true);
      const count = await api.importEnv(
        projectName,
        envName,
        importContent,
        overwrite
      );
      alert(`Successfully imported ${count} environment variables into '${envName}'!`);
      onImportComplete();
      onClose();
    } catch (err) {
      alert("Import failed: " + err);
    } finally {
      setLoading(false);
    }
  };

  const handleCopyExport = async () => {
    await navigator.clipboard.writeText(exportContent);
    setCopied(true);
    setTimeout(() => setCopied(false), 2500);
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 backdrop-blur-sm p-4">
      <div className="w-full max-w-xl rounded-2xl bg-white border border-slate-200/90 shadow-2xl overflow-hidden flex flex-col">
        {/* Header with Mode Tabs */}
        <div className="px-6 py-4 border-b border-slate-100 flex items-center justify-between">
          <div className="flex items-center gap-3">
            <FileText className="w-4 h-4 text-slate-700" />
            <div className="flex items-center gap-1 bg-slate-100 p-1 rounded-xl border border-slate-200">
              <button
                type="button"
                onClick={() => setMode("import")}
                className={`px-3 py-1 rounded-lg text-xs font-semibold transition-all ${
                  mode === "import"
                    ? "bg-white text-slate-900 shadow-sm"
                    : "text-slate-500 hover:text-slate-900"
                }`}
              >
                Import .env
              </button>
              <button
                type="button"
                onClick={() => setMode("export")}
                className={`px-3 py-1 rounded-lg text-xs font-semibold transition-all ${
                  mode === "export"
                    ? "bg-white text-slate-900 shadow-sm"
                    : "text-slate-500 hover:text-slate-900"
                }`}
              >
                Export .env
              </button>
            </div>
          </div>
          <button
            onClick={onClose}
            className="text-slate-400 hover:text-slate-600 transition-colors p-1"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Tab Content */}
        {mode === "import" ? (
          <form onSubmit={handleImportSubmit} className="p-6 flex flex-col gap-4 text-xs">
            <div className="flex flex-col gap-1.5">
              <label className="text-slate-700 font-semibold">
                Paste .env File Contents for [{projectName} / {envName}]
              </label>
              <textarea
                rows={10}
                required
                placeholder={`# Example .env\nDATABASE_URL="postgres://user:pass@localhost:5432/mydb"\nAPI_SECRET_KEY=sk_live_93812039123\nPORT=3000`}
                value={importContent}
                onChange={(e) => setImportContent(e.target.value)}
                className="bg-slate-50 border border-slate-200 focus:bg-white focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl p-3.5 text-slate-900 font-mono resize-none leading-relaxed transition-all"
              />
            </div>

            <div className="flex items-center justify-between">
              <label className="flex items-center gap-2 cursor-pointer text-slate-700">
                <input
                  type="checkbox"
                  checked={overwrite}
                  onChange={(e) => setOverwrite(e.target.checked)}
                  className="rounded border-slate-300 text-amber-600 focus:ring-0 bg-white"
                />
                <span className="font-medium">Overwrite variables if they already exist</span>
              </label>
            </div>

            <div className="flex items-center justify-end gap-2 pt-4 border-t border-slate-100">
              <button
                type="button"
                onClick={onClose}
                className="px-4 py-2 rounded-xl bg-slate-100 hover:bg-slate-200 text-slate-700 font-medium transition-all"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={loading}
                className="px-4 py-2 rounded-xl bg-slate-900 hover:bg-slate-800 text-white font-medium shadow-md shadow-slate-900/10 transition-all flex items-center gap-1.5"
              >
                <Upload className="w-3.5 h-3.5" />
                <span>{loading ? "Importing..." : "Parse & Import"}</span>
              </button>
            </div>
          </form>
        ) : (
          <div className="p-6 flex flex-col gap-4 text-xs">
            <div className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between">
                <label className="text-slate-700 font-semibold">
                  Exported .env for [{projectName} / {envName}]
                </label>
                <span className="text-[11px] text-slate-400">
                  Ready to copy or inject into build environments
                </span>
              </div>
              <textarea
                readOnly
                rows={10}
                value={loading ? "Generating export..." : exportContent}
                className="bg-slate-50 border border-slate-200 rounded-xl p-3.5 text-slate-900 font-mono resize-none select-all leading-relaxed"
              />
            </div>

            <div className="flex items-center justify-end gap-2 pt-4 border-t border-slate-100">
              <button
                type="button"
                onClick={onClose}
                className="px-4 py-2 rounded-xl bg-slate-100 hover:bg-slate-200 text-slate-700 font-medium transition-all"
              >
                Close
              </button>
              <button
                type="button"
                onClick={handleCopyExport}
                className="px-4 py-2 rounded-xl bg-slate-900 hover:bg-slate-800 text-white font-medium shadow-md shadow-slate-900/10 transition-all flex items-center gap-1.5"
              >
                {copied ? (
                  <>
                    <Check className="w-3.5 h-3.5 text-emerald-400" />
                    <span>Copied!</span>
                  </>
                ) : (
                  <>
                    <Copy className="w-3.5 h-3.5" />
                    <span>Copy to Clipboard</span>
                  </>
                )}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
