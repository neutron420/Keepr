import React, { useId, useState } from "react";
import {
  AlertTriangleIcon,
  ArrowRightIcon,
  CheckCircle2Icon,
  HardDriveIcon,
  InfoIcon,
  KeyIcon,
  RefreshCwIcon,
  ShieldIcon,
} from "lucide-react";
import { toast } from "sonner";
import { KeeprCardModal } from "./KeeprPatternCard";
import { KeeprButtonGroup } from "./KeeprButtonGroup";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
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

  const [oldPassword, setOldPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [pwdLoading, setPwdLoading] = useState(false);
  const [pwdError, setPwdError] = useState<string | null>(null);
  const [pwdSuccess, setPwdSuccess] = useState(false);

  const [confirmRotate, setConfirmRotate] = useState(false);
  const [newRecoveryCode, setNewRecoveryCode] = useState<string | null>(null);
  const [recLoading, setRecLoading] = useState(false);

  const [backupPath, setBackupPath] = useState<string | null>(null);
  const [backupLoading, setBackupLoading] = useState(false);

  const oldPwdId = useId();
  const newPwdId = useId();
  const confirmPwdId = useId();

  const handleChangePassword = async (e: React.FormEvent) => {
    e.preventDefault();
    setPwdError(null);
    if (newPassword !== confirmPassword) {
      setPwdError("New passwords do not match.");
      return;
    }
    if (newPassword.length < 12) {
      setPwdError("New password must be at least 12 characters.");
      return;
    }

    try {
      setPwdLoading(true);
      await api.changePassword(oldPassword, newPassword);
      setPwdSuccess(true);
      toast.success("Master password rotated cleanly");
      setOldPassword("");
      setNewPassword("");
      setConfirmPassword("");
      setTimeout(() => setPwdSuccess(false), 4000);
      onRefreshStatus();
    } catch (err) {
      setPwdError("Password change failed: " + err);
    } finally {
      setPwdLoading(false);
    }
  };

  const handleRotateRecovery = async () => {
    if (!confirmRotate) {
      setConfirmRotate(true);
      return;
    }

    try {
      setRecLoading(true);
      const code = await api.rotateRecoveryCode();
      setNewRecoveryCode(code);
      setConfirmRotate(false);
      toast.success("Emergency recovery key rotated");
      onRefreshStatus();
    } catch (err) {
      toast.error("Failed to rotate recovery code: " + err);
    } finally {
      setRecLoading(false);
    }
  };

  const handleCreateBackup = async () => {
    try {
      setBackupLoading(true);
      const path = await api.createBackup();
      setBackupPath(path);
      toast.success("Encrypted snapshot created");
    } catch (err) {
      toast.error("Backup failed: " + err);
    } finally {
      setBackupLoading(false);
    }
  };

  return (
    <KeeprCardModal
      isOpen={isOpen}
      onClose={onClose}
      badgeIcon={<ShieldIcon aria-hidden="true" />}
      badgeLabel="Vault Security"
      title="Settings & Key Rotation"
      description="Manage master password wrapping, 256-bit recovery keys, and offline snapshots."
      maxWidthClass="max-w-2xl"
    >
      <div className="flex flex-col gap-4">
        <div className="flex justify-center">
          <KeeprButtonGroup
            ariaLabel="Settings sections"
            size="sm"
            items={[
              {
                id: "security",
                label: "Credentials & Keys",
                tooltip: "Rotate master password or 256-bit emergency recovery code",
                icon: <KeyIcon aria-hidden="true" />,
                pressed: tab === "security",
                onClick: () => setTab("security"),
              },
              {
                id: "backup",
                label: "Encrypted Backups",
                tooltip: "Create portable authenticated offline .bak snapshots",
                icon: <HardDriveIcon aria-hidden="true" />,
                pressed: tab === "backup",
                onClick: () => setTab("backup"),
              },
              {
                id: "info",
                label: "Architecture",
                tooltip: "Inspect cipher suite, KDF parameters & local container path",
                icon: <InfoIcon aria-hidden="true" />,
                pressed: tab === "info",
                onClick: () => setTab("info"),
              },
            ]}
          />
        </div>

        <div className="max-h-[55vh] space-y-4 overflow-y-auto pr-1 text-xs">
          {tab === "security" && (
            <>
              <div className="flex flex-col gap-3 rounded-xl border bg-slate-50 p-4">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <KeyIcon className="size-4 text-slate-700" aria-hidden="true" />
                    <h2 className="font-semibold text-slate-900">Change Master Password</h2>
                  </div>
                  <span className="text-muted-foreground font-mono text-[10px]">
                    Zero Payload Re-encryption
                  </span>
                </div>

                <form onSubmit={handleChangePassword} className="flex flex-col gap-3">
                  <div className="flex flex-col gap-1">
                    <Label htmlFor={oldPwdId}>Current Master Password</Label>
                    <Input
                      id={oldPwdId}
                      name="currentPassword"
                      type="password"
                      required
                      autoComplete="current-password"
                      placeholder="Current master password"
                      value={oldPassword}
                      onChange={(e) => setOldPassword(e.target.value)}
                      className="h-9 bg-white"
                    />
                  </div>
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <div className="flex flex-col gap-1">
                      <Label htmlFor={newPwdId}>New Password (min 12 chars)</Label>
                      <Input
                        id={newPwdId}
                        name="newPassword"
                        type="password"
                        required
                        minLength={12}
                        autoComplete="new-password"
                        placeholder="New password"
                        value={newPassword}
                        onChange={(e) => setNewPassword(e.target.value)}
                        className="h-9 bg-white"
                      />
                    </div>
                    <div className="flex flex-col gap-1">
                      <Label htmlFor={confirmPwdId}>Confirm New Password</Label>
                      <Input
                        id={confirmPwdId}
                        name="confirmNewPassword"
                        type="password"
                        required
                        minLength={12}
                        autoComplete="new-password"
                        placeholder="Confirm new password"
                        value={confirmPassword}
                        onChange={(e) => setConfirmPassword(e.target.value)}
                        className="h-9 bg-white"
                      />
                    </div>
                  </div>

                  {pwdError && (
                    <p role="status" aria-live="polite" className="text-destructive text-xs font-medium">
                      {pwdError}
                    </p>
                  )}

                  <div className="flex items-center justify-between pt-1">
                    {pwdSuccess ? (
                      <span
                        role="status"
                        className="flex items-center gap-1 text-xs font-medium text-emerald-700"
                      >
                        <CheckCircle2Icon className="size-3.5 text-emerald-600" aria-hidden="true" />
                        Master password updated!
                      </span>
                    ) : (
                      <span />
                    )}
                    <Button type="submit" disabled={pwdLoading}>
                      {pwdLoading ? "Updating..." : "Update Password"}
                      <ArrowRightIcon aria-hidden="true" />
                    </Button>
                  </div>
                </form>
              </div>

              <div className="flex flex-col gap-3 rounded-xl border bg-slate-50 p-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <RefreshCwIcon className="size-4 text-emerald-600" aria-hidden="true" />
                    <h2 className="font-semibold text-slate-900">Emergency Recovery Code</h2>
                  </div>
                  <div className="flex items-center gap-2">
                    {confirmRotate && (
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        onClick={() => setConfirmRotate(false)}
                      >
                        Cancel
                      </Button>
                    )}
                    <Button
                      type="button"
                      variant={confirmRotate ? "destructive" : "outline"}
                      size="sm"
                      onClick={handleRotateRecovery}
                      disabled={recLoading}
                    >
                      {recLoading
                        ? "Rotating..."
                        : confirmRotate
                          ? "Confirm Rotation"
                          : "Rotate Recovery Code"}
                    </Button>
                  </div>
                </div>

                <p className="text-muted-foreground text-xs leading-relaxed">
                  {confirmRotate
                    ? "Confirming revokes all previous emergency recovery codes and rewraps your vault DEK with a fresh 256-bit code."
                    : "The 256-bit emergency recovery key restores access if your master password is forgotten."}
                </p>

                {newRecoveryCode && (
                  <div className="flex flex-col gap-2 rounded-xl border border-amber-200 bg-amber-50 p-3.5 text-amber-900">
                    <div className="flex items-center gap-2 text-xs font-bold">
                      <AlertTriangleIcon className="size-4 text-amber-600" aria-hidden="true" />
                      <span>Save this new recovery code safely offline:</span>
                    </div>
                    <code className="rounded-lg border border-amber-200 bg-white p-2.5 text-center font-mono text-sm font-bold tracking-widest text-slate-900 select-all">
                      {newRecoveryCode}
                    </code>
                  </div>
                )}
              </div>
            </>
          )}

          {tab === "backup" && (
            <div className="flex flex-col gap-4 rounded-xl border bg-slate-50 p-4">
              <div className="flex items-center gap-2">
                <HardDriveIcon className="size-4 text-slate-700" aria-hidden="true" />
                <h2 className="font-semibold text-slate-900">Encrypted Vault Snapshots</h2>
              </div>

              <p className="text-muted-foreground text-xs leading-relaxed">
                Creates an authenticated `.bak` copy of the active encrypted container with
                Argon2id salts and AEAD headers intact for safe offline archival.
              </p>

              <Button type="button" onClick={handleCreateBackup} disabled={backupLoading} className="w-fit">
                {backupLoading ? "Creating Backup..." : "Create Encrypted Snapshot"}
                <ArrowRightIcon aria-hidden="true" />
              </Button>

              {backupPath && (
                <div className="flex flex-col gap-1 rounded-xl border border-emerald-200 bg-emerald-50 p-3 text-xs text-emerald-800">
                  <span className="flex items-center gap-1.5 font-semibold">
                    <CheckCircle2Icon className="size-3.5 text-emerald-600" aria-hidden="true" />
                    Snapshot saved:
                  </span>
                  <code className="font-mono text-[11px] break-all text-slate-700 select-all">
                    {backupPath}
                  </code>
                </div>
              )}
            </div>
          )}

          {tab === "info" && (
            <div className="flex flex-col gap-3 rounded-xl border bg-slate-50 p-4">
              <div className="flex items-center gap-2">
                <InfoIcon className="size-4 text-slate-700" aria-hidden="true" />
                <h2 className="font-semibold text-slate-900">Cryptographic Specifications</h2>
              </div>

              <div className="divide-y text-xs text-slate-600">
                <div className="flex justify-between gap-2 py-2">
                  <span className="font-medium text-slate-700">Symmetric Cipher</span>
                  <span className="font-mono text-slate-900">XChaCha20-Poly1305</span>
                </div>
                <div className="flex justify-between gap-2 py-2">
                  <span className="font-medium text-slate-700">Key Derivation</span>
                  <span className="font-mono text-slate-900">Argon2id (64MB, t=3, p=4)</span>
                </div>
                <div className="flex justify-between gap-2 py-2">
                  <span className="font-medium text-slate-700">Key Hierarchy</span>
                  <span className="font-mono text-slate-900">HKDF-SHA256 + Domain AAD</span>
                </div>
                <div className="flex justify-between gap-2 py-2">
                  <span className="font-medium text-slate-700">Cloud / Telemetry</span>
                  <span className="font-mono font-bold text-emerald-700">Zero Cloud / Offline</span>
                </div>
                <div className="flex justify-between gap-2 py-2">
                  <span className="font-medium text-slate-700">Vault Path</span>
                  <span className="max-w-xs truncate font-mono text-slate-800 select-all">
                    {status?.vault_path}
                  </span>
                </div>
              </div>
            </div>
          )}
        </div>

        <div className="flex justify-end pt-1">
          <Button type="button" variant="outline" onClick={onClose}>
            Close
          </Button>
        </div>
      </div>
    </KeeprCardModal>
  );
};
