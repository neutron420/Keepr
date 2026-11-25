import React, { useState, useEffect } from "react";
import { X, KeyRound, Sparkles } from "lucide-react";
import { SecretSummary } from "../types";
import { api } from "../api";

interface SecretModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSave: (
    key: string,
    value: string,
    isSecret: boolean,
    category?: string
  ) => void;
  editingSecret?: SecretSummary | null;
  projectName: string;
  envName: string;
}

export const SecretModal: React.FC<SecretModalProps> = ({
  isOpen,
  onClose,
  onSave,
  editingSecret,
  projectName,
  envName,
}) => {
  const [key, setKey] = useState("");
  const [value, setValue] = useState("");
  const [isSecret, setIsSecret] = useState(true);
  const [category, setCategory] = useState("API Key");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (editingSecret) {
      setKey(editingSecret.key);
      setIsSecret(editingSecret.is_secret);
      setCategory(editingSecret.category || "API Key");
      setLoading(true);
      api
        .revealSecret(projectName, envName, editingSecret.key)
        .then((val) => setValue(val))
        .catch(() => setValue(""))
        .finally(() => setLoading(false));
    } else {
      setKey("");
      setValue("");
      setIsSecret(true);
      setCategory("API Key");
    }
  }, [editingSecret, isOpen, projectName, envName]);

  if (!isOpen) return null;

  const handleGenerateSecret = () => {
    const chars =
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_!@#$%^&*()";
    let gen = "";
    const array = new Uint8Array(32);
    crypto.getRandomValues(array);
    for (let i = 0; i < array.length; i++) {
      gen += chars[array[i] % chars.length];
    }
    setValue(gen);
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!key.trim()) return alert("Key is required");
    onSave(key.trim(), value, isSecret, category || undefined);
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 backdrop-blur-sm p-4">
      <div className="w-full max-w-lg rounded-2xl bg-white border border-slate-200/90 shadow-2xl overflow-hidden flex flex-col">
        {/* Modal Header */}
        <div className="px-6 py-4 border-b border-slate-100 flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <div className="w-7 h-7 rounded-lg bg-amber-50 border border-amber-200 flex items-center justify-center text-amber-700">
              <KeyRound className="w-4 h-4" />
            </div>
            <h2 className="text-sm font-bold text-slate-900">
              {editingSecret ? `Edit Secret: ${editingSecret.key}` : "New Secret Variable"}
            </h2>
          </div>
          <button
            onClick={onClose}
            className="text-slate-400 hover:text-slate-600 transition-colors p-1"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Form Body */}
        <form onSubmit={handleSubmit} className="p-6 flex flex-col gap-4 text-xs">
          {/* Key input */}
          <div className="flex flex-col gap-1.5">
            <label className="text-slate-700 font-semibold">Variable Key</label>
            <input
              type="text"
              required
              disabled={Boolean(editingSecret)}
              placeholder="e.g. DATABASE_URL, STRIPE_SECRET_KEY"
              value={key}
              onChange={(e) => setKey(e.target.value.toUpperCase().replace(/\s+/g, "_"))}
              className="bg-slate-50 border border-slate-200 focus:bg-white focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl px-3.5 py-2.5 text-slate-900 font-mono disabled:opacity-50 transition-all"
            />
          </div>

          {/* Value input */}
          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between">
              <label className="text-slate-700 font-semibold">Value</label>
              <button
                type="button"
                onClick={handleGenerateSecret}
                className="flex items-center gap-1 text-[11px] text-amber-700 hover:text-amber-800 font-semibold"
              >
                <Sparkles className="w-3.5 h-3.5 text-amber-500" />
                <span>Generate 32-char Random Secret</span>
              </button>
            </div>
            <textarea
              rows={4}
              required
              placeholder={loading ? "Loading plaintext..." : "Enter secret value..."}
              value={value}
              onChange={(e) => setValue(e.target.value)}
              className="bg-slate-50 border border-slate-200 focus:bg-white focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl px-3.5 py-2.5 text-slate-900 font-mono resize-none transition-all"
            />
          </div>

          {/* Category & Type row */}
          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <label className="text-slate-700 font-semibold">Category</label>
              <select
                value={category}
                onChange={(e) => setCategory(e.target.value)}
                className="bg-slate-50 border border-slate-200 focus:bg-white focus:border-amber-500 focus:outline-none rounded-xl px-3.5 py-2 text-slate-700"
              >
                <option value="API Key">API Key</option>
                <option value="Database">Database</option>
                <option value="Authentication">Authentication</option>
                <option value="Cloud">Cloud / AWS / GCP</option>
                <option value="Payment">Payment / Stripe</option>
                <option value="Config">Configuration</option>
                <option value="Other">Other</option>
              </select>
            </div>

            <div className="flex flex-col gap-1.5 justify-end pb-1">
              <label className="flex items-center gap-2 cursor-pointer text-slate-700">
                <input
                  type="checkbox"
                  checked={isSecret}
                  onChange={(e) => setIsSecret(e.target.checked)}
                  className="rounded border-slate-300 text-amber-600 focus:ring-0 bg-white"
                />
                <span className="font-semibold">Masked Secret</span>
              </label>
              <span className="text-[10px] text-slate-400">
                Masked by default in UI to prevent shoulder surfing.
              </span>
            </div>
          </div>

          {/* Action buttons */}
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
              className="px-4 py-2 rounded-xl bg-slate-900 hover:bg-slate-800 text-white font-medium shadow-md shadow-slate-900/10 transition-all"
            >
              Save Secret
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
