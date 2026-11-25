import React, { useState } from "react";
import {
  Lock,
  KeyRound,
  Eye,
  EyeOff,
  ChevronDown,
  ChevronUp,
  AlertCircle,
  FileKey,
  HardDrive,
  RotateCcw,
} from "lucide-react";
import { VaultStatus } from "../types";
import { api, isTauriEnvironment } from "../api";

interface UnlockViewProps {
  status: VaultStatus;
  onUnlockSuccess: () => void;
}

export const UnlockView: React.FC<UnlockViewProps> = ({
  status,
  onUnlockSuccess,
}) => {
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [keyFilePath, setKeyFilePath] = useState("");
  const [recoveryCode, setRecoveryCode] = useState("");
  const [showRecoveryDrawer, setShowRecoveryDrawer] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleUnlockPassword = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password) return;
    if (!isTauriEnvironment()) {
      setError(
        "Keepr is currently running in a web browser. Please open the desktop application ('keepr-desktop.exe' or 'npm run tauri dev') to unlock your vault."
      );
      return;
    }

    try {
      setLoading(true);
      setError(null);
      await api.unlockVault(
        password,
        keyFilePath.trim() ? keyFilePath.trim() : undefined,
        undefined
      );
      onUnlockSuccess();
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleUnlockRecovery = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!recoveryCode.trim()) return;

    try {
      setLoading(true);
      setError(null);
      await api.unlockVault(
        undefined,
        undefined,
        recoveryCode.trim()
      );
      onUnlockSuccess();
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleResetVault = async () => {
    if (!isTauriEnvironment()) {
      setError(
        "Keepr is currently running in a web browser. Please open the desktop application ('keepr-desktop.exe' or 'npm run tauri dev') to reset your vault."
      );
      return;
    }

    try {
      setLoading(true);
      setError(null);
      await api.resetVault();
      onUnlockSuccess();
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="min-h-screen bg-[#f8fafc] flex items-center justify-center p-6 select-none">
      <div className="w-full max-w-md rounded-2xl bg-white border border-slate-200/90 shadow-2xl shadow-slate-200/70 overflow-hidden flex flex-col">
        {/* Header */}
        <div className="p-8 border-b border-slate-100 bg-white flex flex-col items-center text-center gap-3">
          <div className="w-14 h-14 rounded-2xl overflow-hidden shadow-lg shadow-amber-500/10 shrink-0 flex items-center justify-center bg-transparent">
            <img src="/logo.png" alt="Keepr Logo" className="w-full h-full object-cover" />
          </div>
          <div>
            <h1 className="text-xl font-bold text-slate-900 tracking-tight flex items-center justify-center gap-2">
              <span>Keepr</span>
              <span className="text-[10px] uppercase font-bold tracking-wider px-2 py-0.5 rounded-full bg-slate-100 text-slate-600 border border-slate-200">
                LOCKED
              </span>
            </h1>
            <p className="text-xs text-slate-500 mt-1">
              Authenticate to unseal local cryptographic container
            </p>
          </div>
        </div>

        {/* Error Alert */}
        {error && (
          <div className="mx-6 mt-4 p-3 rounded-xl bg-rose-50 border border-rose-200 text-rose-700 text-xs flex items-center gap-2">
            <AlertCircle className="w-4 h-4 shrink-0 text-rose-500" />
            <span className="truncate">{error}</span>
          </div>
        )}

        {/* Form Body */}
        <div className="p-6 flex flex-col gap-4 text-xs">
          {!showRecoveryDrawer ? (
            <form onSubmit={handleUnlockPassword} className="flex flex-col gap-4">
              <div className="flex flex-col gap-1.5">
                <label className="text-slate-700 font-semibold text-xs">Master Password</label>
                <div className="relative">
                  <input
                    type={showPassword ? "text" : "password"}
                    required
                    autoFocus
                    placeholder="Enter Master Password..."
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    className="w-full bg-slate-50 border border-slate-200 focus:bg-white focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl pl-3.5 pr-10 py-2.5 text-slate-900 font-mono text-xs transition-all"
                  />
                  <button
                    type="button"
                    onClick={() => setShowPassword(!showPassword)}
                    className="absolute right-3 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-600"
                  >
                    {showPassword ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                  </button>
                </div>
              </div>

              <div className="flex flex-col gap-1.5">
                <label className="text-slate-600 font-medium flex items-center gap-1.5">
                  <FileKey className="w-3.5 h-3.5 text-slate-400" />
                  <span>Key-File (Optional)</span>
                </label>
                <input
                  type="text"
                  placeholder="Path to key-file if required..."
                  value={keyFilePath}
                  onChange={(e) => setKeyFilePath(e.target.value)}
                  className="w-full bg-slate-50 border border-slate-200 focus:bg-white focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl px-3.5 py-2 text-slate-700 font-mono text-xs transition-all"
                />
              </div>

              <button
                type="submit"
                disabled={loading || !password}
                className="mt-1 w-full py-2.5 rounded-xl bg-slate-900 hover:bg-slate-800 disabled:opacity-50 text-white font-medium transition-all shadow-md shadow-slate-900/10 flex items-center justify-center gap-2"
              >
                <Lock className="w-4 h-4" />
                <span>{loading ? "Deriving Argon2id Keys..." : "Unlock Vault"}</span>
              </button>
            </form>
          ) : (
            <div className="flex flex-col gap-4">
              <form onSubmit={handleUnlockRecovery} className="flex flex-col gap-4">
                <div className="flex flex-col gap-1.5">
                  <label className="text-amber-800 font-semibold flex items-center gap-1.5">
                    <KeyRound className="w-3.5 h-3.5 text-amber-600" />
                    <span>Emergency Recovery Key</span>
                  </label>
                  <textarea
                    rows={3}
                    required
                    autoFocus
                    placeholder="Paste 256-bit emergency recovery key (e.g. 7K7W-NMCB-HQJ9-...)"
                    value={recoveryCode}
                    onChange={(e) => setRecoveryCode(e.target.value.toUpperCase())}
                    className="w-full bg-amber-50/50 border border-amber-200 focus:bg-white focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl p-3 text-amber-900 font-mono text-xs resize-none"
                  />
                </div>

                <button
                  type="submit"
                  disabled={loading || !recoveryCode.trim()}
                  className="w-full py-2.5 rounded-xl bg-amber-600 hover:bg-amber-700 disabled:opacity-50 text-white font-medium transition-all shadow-md shadow-amber-600/20 flex items-center justify-center gap-2"
                >
                  <span>{loading ? "Verifying Checksum & Unwrapping DEK..." : "Recover & Unlock Vault"}</span>
                </button>
              </form>

              <div className="pt-3 border-t border-slate-100">
                {!confirmReset ? (
                  <button
                    type="button"
                    onClick={() => setConfirmReset(true)}
                    className="w-full py-2 rounded-xl border border-rose-200 bg-rose-50/60 hover:bg-rose-50 text-rose-700 font-medium text-[11px] flex items-center justify-center gap-1.5 transition-colors"
                  >
                    <RotateCcw className="w-3.5 h-3.5" />
                    <span>Forgot password &amp; recovery key? Reset Vault</span>
                  </button>
                ) : (
                  <div className="p-3 rounded-xl bg-rose-50 border border-rose-200 flex flex-col gap-2.5">
                    <div className="text-[11px] text-rose-900 leading-snug">
                      <span className="font-semibold block">Start fresh with a new vault?</span>
                      Your locked container will be moved to a backup file so you can set a new master password immediately.
                    </div>
                    <div className="flex gap-2">
                      <button
                        type="button"
                        onClick={() => setConfirmReset(false)}
                        disabled={loading}
                        className="flex-1 py-1.5 rounded-lg bg-white border border-slate-200 text-slate-700 hover:bg-slate-50 font-medium text-[11px]"
                      >
                        Cancel
                      </button>
                      <button
                        type="button"
                        onClick={handleResetVault}
                        disabled={loading}
                        className="flex-1 py-1.5 rounded-lg bg-rose-600 hover:bg-rose-700 text-white font-medium text-[11px]"
                      >
                        {loading ? "Resetting..." : "Confirm Reset"}
                      </button>
                    </div>
                  </div>
                )}
              </div>
            </div>
          )}

          {/* Recovery Drawer Toggle */}
          <div className="pt-2 border-t border-slate-100 flex justify-center">
            <button
              type="button"
              onClick={() => {
                setShowRecoveryDrawer(!showRecoveryDrawer);
                setConfirmReset(false);
                setError(null);
              }}
              className="text-[11px] text-slate-500 hover:text-slate-800 font-medium flex items-center gap-1 transition-colors"
            >
              <span>{showRecoveryDrawer ? "Back to password unlock" : "Lost password? Recover or reset vault"}</span>
              {showRecoveryDrawer ? <ChevronUp className="w-3 h-3" /> : <ChevronDown className="w-3 h-3" />}
            </button>
          </div>
        </div>

        {/* Vault Footer Info */}
        <div className="px-6 py-3 bg-slate-50/80 border-t border-slate-100 flex items-center justify-between text-[10px] text-slate-400 font-mono">
          <div className="flex items-center gap-1.5 truncate max-w-[200px]" title={status.vault_path}>
            <HardDrive className="w-3 h-3 text-slate-400 shrink-0" />
            <span className="truncate">{status.vault_path}</span>
          </div>
          <span>Argon2id + XChaCha20</span>
        </div>
      </div>
    </div>
  );
};
