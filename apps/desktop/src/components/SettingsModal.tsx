import React, { useState } from "react";
import {
  X,
  Shield,
  Key,
  RefreshCw,
  HardDrive,
  CheckCircle2,
  AlertTriangle,
  Info,
} from "lucide-react";
import { VaultStatus } from "../types";
import { api } from "../api";

interface SettingsModalProps {
  isOpen: boolean;
  onClose: () => void;
  status: VaultStatus | null;
  onRefreshStatus: () => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  isOpen,
  onClose,
  status,
  onRefreshStatus,
}) => {
  const [tab, setTab] = useState<"security" | "backup" | "info">("security");

  // Change password state
  const [oldPassword, setOldPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [pwdLoading, setPwdLoading] = useState(false);
  const [pwdSuccess, setPwdSuccess] = useState(false);

  // Recovery code state
  const [newRecoveryCode, setNewRecoveryCode] = useState<string | null>(null);
  const [recLoading, setRecLoading] = useState(false);

  // Backup state
  const [backupPath, setBackupPath] = useState<string | null>(null);
  const [backupLoading, setBackupLoading] = useState(false);

  if (!isOpen) return null;

  const handleChangePassword = async (e: React.FormEvent) => {
    e.preventDefault();
    if (newPassword !== confirmPassword) {
      return alert("New passwords do not match");
    }
    if (newPassword.length < 12) {
      return alert("New password must be at least 12 characters");
    }

    try {
      setPwdLoading(true);
      await api.changePassword(oldPassword, newPassword);
      setPwdSuccess(true);
      setOldPassword("");
      setNewPassword("");
      setConfirmPassword("");
      setTimeout(() => setPwdSuccess(false), 4000);
      onRefreshStatus();
    } catch (err) {
      alert("Password change failed: " + err);
    } finally {
      setPwdLoading(false);
    }
  };

  const handleRotateRecovery = async () => {
    if (
      !confirm(
        "Are you sure you want to rotate your emergency recovery code? The old recovery code will be permanently invalidated."
      )
    ) {
      return;
    }

    try {
      setRecLoading(true);
      const code = await api.rotateRecoveryCode();
      setNewRecoveryCode(code);
      onRefreshStatus();
    } catch (err) {
      alert("Failed to rotate recovery code: " + err);
    } finally {
      setRecLoading(false);
    }
  };

  const handleCreateBackup = async () => {
    try {
      setBackupLoading(true);
      const path = await api.createBackup();
      setBackupPath(path);
    } catch (err) {
      alert("Backup failed: " + err);
    } finally {
      setBackupLoading(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 backdrop-blur-sm p-4">
      <div className="w-full max-w-2xl rounded-2xl bg-white border border-slate-200/90 shadow-2xl overflow-hidden flex flex-col max-h-[90vh]">
        {/* Header */}
        <div className="px-6 py-4 border-b border-slate-100 flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <Shield className="w-4 h-4 text-slate-700" />
            <h2 className="text-sm font-bold text-slate-900">Vault Settings & Security</h2>
          </div>
          <button
            onClick={onClose}
            className="text-slate-400 hover:text-slate-600 transition-colors p-1"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Tab Selector */}
        <div className="px-6 pt-3 border-b border-slate-100 flex gap-4 text-xs font-medium bg-slate-50/50">
          <button
            onClick={() => setTab("security")}
            className={`pb-2.5 transition-all border-b-2 ${
              tab === "security"
                ? "border-slate-900 text-slate-900 font-bold"
                : "border-transparent text-slate-500 hover:text-slate-800"
            }`}
          >
            Credentials & Keys
          </button>
          <button
            onClick={() => setTab("backup")}
            className={`pb-2.5 transition-all border-b-2 ${
              tab === "backup"
                ? "border-slate-900 text-slate-900 font-bold"
                : "border-transparent text-slate-500 hover:text-slate-800"
            }`}
          >
            Encrypted Backups
          </button>
          <button
            onClick={() => setTab("info")}
            className={`pb-2.5 transition-all border-b-2 ${
              tab === "info"
                ? "border-slate-900 text-slate-900 font-bold"
                : "border-transparent text-slate-500 hover:text-slate-800"
            }`}
          >
            Architecture & Privacy
          </button>
        </div>

        {/* Tab Body */}
        <div className="p-6 overflow-y-auto text-xs space-y-5">
          {tab === "security" && (
            <>
              {/* Change Password */}
              <div className="p-4 rounded-2xl bg-slate-50 border border-slate-200 flex flex-col gap-3">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <Key className="w-4 h-4 text-slate-700" />
                    <h3 className="font-bold text-slate-900">Change Master Password</h3>
                  </div>
                  <span className="text-[10px] text-slate-400 font-mono">
                    Zero Payload Re-encryption (Fast & Safe)
                  </span>
                </div>

                <form onSubmit={handleChangePassword} className="flex flex-col gap-3 mt-1">
                  <input
                    type="password"
                    required
                    placeholder="Current Master Password"
                    value={oldPassword}
                    onChange={(e) => setOldPassword(e.target.value)}
                    className="bg-white border border-slate-200 focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl px-3.5 py-2.5 text-slate-900 transition-all"
                  />
                  <div className="grid grid-cols-2 gap-3">
                    <input
                      type="password"
                      required
                      placeholder="New Master Password (min 12 chars)"
                      value={newPassword}
                      onChange={(e) => setNewPassword(e.target.value)}
                      className="bg-white border border-slate-200 focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl px-3.5 py-2.5 text-slate-900 transition-all"
                    />
                    <input
                      type="password"
                      required
                      placeholder="Confirm New Master Password"
                      value={confirmPassword}
                      onChange={(e) => setConfirmPassword(e.target.value)}
                      className="bg-white border border-slate-200 focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl px-3.5 py-2.5 text-slate-900 transition-all"
                    />
                  </div>

                  <div className="flex items-center justify-between pt-1">
                    {pwdSuccess && (
                      <span className="text-emerald-700 flex items-center gap-1 text-[11px] font-medium">
                        <CheckCircle2 className="w-3.5 h-3.5 text-emerald-600" />
                        <span>Master password updated successfully!</span>
                      </span>
                    )}
                    <button
                      type="submit"
                      disabled={pwdLoading}
                      className="ml-auto px-4 py-2 rounded-xl bg-slate-900 hover:bg-slate-800 text-white font-medium transition-all shadow-sm"
                    >
                      {pwdLoading ? "Updating..." : "Update Password"}
                    </button>
                  </div>
                </form>
              </div>

              {/* Emergency Recovery Code Rotation */}
              <div className="p-4 rounded-2xl bg-slate-50 border border-slate-200 flex flex-col gap-3">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <RefreshCw className="w-4 h-4 text-emerald-600" />
                    <h3 className="font-bold text-slate-900">
                      Emergency Recovery Code
                    </h3>
                  </div>
                  <button
                    onClick={handleRotateRecovery}
                    disabled={recLoading}
                    className="px-3 py-1.5 rounded-lg bg-white hover:bg-slate-100 border border-slate-200 text-slate-700 font-medium transition-all text-xs shadow-sm"
                  >
                    {recLoading ? "Rotating..." : "Rotate Recovery Code"}
                  </button>
                </div>

                <p className="text-slate-600 text-[11px] leading-relaxed">
                  The 256-bit emergency recovery key provides cryptographic backup access in case
                  the master password is forgotten. Rotating it rewraps the vault DEK with a fresh
                  key and revokes all previous codes.
                </p>

                {newRecoveryCode && (
                  <div className="p-4 rounded-xl bg-amber-50 border border-amber-200 text-amber-900 flex flex-col gap-2">
                    <div className="flex items-center gap-2 text-xs font-bold text-amber-900">
                      <AlertTriangle className="w-4 h-4 text-amber-600" />
                      <span>NEW EMERGENCY RECOVERY CODE GENERATED (SAVE SAFELY OFFLINE):</span>
                    </div>
                    <code className="p-3 rounded-lg bg-white border border-amber-200 font-mono text-sm tracking-widest text-slate-900 select-all text-center font-bold">
                      {newRecoveryCode}
                    </code>
                  </div>
                )}
              </div>
            </>
          )}

          {tab === "backup" && (
            <div className="p-5 rounded-2xl bg-slate-50 border border-slate-200 flex flex-col gap-4">
              <div className="flex items-center gap-2">
                <HardDrive className="w-4 h-4 text-slate-700" />
                <h3 className="font-bold text-slate-900">Encrypted Vault Snapshots</h3>
              </div>

              <p className="text-slate-600 text-xs leading-relaxed">
                Creates an encrypted `.bak` snapshot of the active vault container file.
                The snapshot contains the exact ciphertext, Argon2id salts, and headers,
                making it safely portable to external offline storage without exposing plaintext.
              </p>

              <button
                onClick={handleCreateBackup}
                disabled={backupLoading}
                className="w-full py-2.5 rounded-xl bg-slate-900 hover:bg-slate-800 text-white font-medium transition-all shadow-md shadow-slate-900/10"
              >
                {backupLoading ? "Creating Backup..." : "Create Encrypted Snapshot Now"}
              </button>

              {backupPath && (
                <div className="p-3.5 rounded-xl bg-emerald-50 border border-emerald-200 text-emerald-800 flex flex-col gap-1 text-[11px]">
                  <span className="font-semibold flex items-center gap-1.5">
                    <CheckCircle2 className="w-3.5 h-3.5 text-emerald-600" />
                    Snapshot saved successfully:
                  </span>
                  <code className="text-[10px] font-mono text-slate-700 select-all break-all">
                    {backupPath}
                  </code>
                </div>
              )}
            </div>
          )}

          {tab === "info" && (
            <div className="p-5 rounded-2xl bg-slate-50 border border-slate-200 flex flex-col gap-3">
              <div className="flex items-center gap-2">
                <Info className="w-4 h-4 text-slate-700" />
                <h3 className="font-bold text-slate-900">Cryptographic Specifications</h3>
              </div>

              <div className="space-y-2 text-[11px] text-slate-600">
                <div className="flex justify-between py-1.5 border-b border-slate-200">
                  <span className="font-medium text-slate-700">Symmetric Encryption</span>
                  <span className="font-mono text-slate-900">XChaCha20-Poly1305 (24-byte nonce)</span>
                </div>
                <div className="flex justify-between py-1.5 border-b border-slate-200">
                  <span className="font-medium text-slate-700">Key Derivation</span>
                  <span className="font-mono text-slate-900">Argon2id (64MB RAM, t=3, p=4)</span>
                </div>
                <div className="flex justify-between py-1.5 border-b border-slate-200">
                  <span className="font-medium text-slate-700">Key Hierarchy</span>
                  <span className="font-mono text-slate-900">HKDF-SHA256 with Domain AAD</span>
                </div>
                <div className="flex justify-between py-1.5 border-b border-slate-200">
                  <span className="font-medium text-slate-700">Storage Engine</span>
                  <span className="font-mono text-slate-900">Single Local File (`.devvault`)</span>
                </div>
                <div className="flex justify-between py-1.5 border-b border-slate-200">
                  <span className="font-medium text-slate-700">Cloud / Network</span>
                  <span className="font-mono text-emerald-700 font-bold">Zero Cloud / Offline-Only</span>
                </div>
                <div className="flex justify-between py-1.5">
                  <span className="font-medium text-slate-700">Vault File Path</span>
                  <span className="font-mono text-slate-800 truncate max-w-xs select-all">
                    {status?.vault_path}
                  </span>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-6 py-4 border-t border-slate-100 flex justify-end">
          <button
            onClick={onClose}
            className="px-4 py-2 rounded-xl bg-slate-100 hover:bg-slate-200 text-slate-700 font-medium transition-all text-xs"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
};
