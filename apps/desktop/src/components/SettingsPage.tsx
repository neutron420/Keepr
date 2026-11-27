"use client";

import React, { useCallback, useEffect, useId, useRef, useState } from "react";
import {
  AlertCircleIcon,
  AlertTriangleIcon,
  ArrowRightIcon,
  CheckCircle2Icon,
  CheckIcon,
  CopyIcon,
  EyeIcon,
  EyeOffIcon,
  FingerprintIcon,
  HardDriveIcon,
  InfoIcon,
  KeyRoundIcon,
  LockIcon,
  RefreshCwIcon,
  ShieldCheckIcon,
  SlidersHorizontalIcon,
  TimerIcon,
  type LucideIcon,
} from "lucide-react";
import { toast } from "sonner";
import { cn } from "@/lib/utils";
import { Badge } from "@/components/reui/badge";
import { KeeprPatternCard } from "./KeeprPatternCard";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import type { DashboardMetrics, VaultStatus, WindowsHelloStatus } from "../types";
import { api } from "../api";

export type SettingsTab = "security" | "backup" | "architecture";

interface SettingsPageProps {
  status: VaultStatus | null;
  metrics: DashboardMetrics | null;
  activeTab: SettingsTab;
  onTabChange: (tab: SettingsTab) => void;
  onRefreshStatus: () => void;
  onOpenAudit: () => void;
  onLock: () => void;
}

const SETTINGS_TABS: ReadonlyArray<{
  id: SettingsTab;
  label: string;
  icon: LucideIcon;
}> = [
  { id: "security", label: "Security & Access", icon: KeyRoundIcon },
  { id: "backup", label: "Backups & Recovery", icon: HardDriveIcon },
  { id: "architecture", label: "Vault & Architecture", icon: InfoIcon },
];

function formatBytes(bytes: number) {
  if (bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  return `${(bytes / 1024).toFixed(1)} KB`;
}

function formatAutoLockLabel(seconds?: number) {
  if (!seconds || seconds <= 0) return "15 min idle lock";
  const mins = Math.round(seconds / 60);
  return `${mins} min idle lock`;
}

export const SettingsPage: React.FC<SettingsPageProps> = ({
  status,
  metrics,
  activeTab,
  onTabChange,
  onRefreshStatus,
  onOpenAudit,
  onLock,
}) => {
  const baseId = useId();
  const pageTitleId = `${baseId}-title`;
  const pwdFormTitleId = `${baseId}-pwd-title`;
  const helloFormTitleId = `${baseId}-hello-title`;

  const oldPwdId = `${baseId}-old-pwd`;
  const newPwdId = `${baseId}-new-pwd`;
  const confirmPwdId = `${baseId}-confirm-pwd`;
  const helloPwdId = `${baseId}-hello-pwd`;
  const helloKfId = `${baseId}-hello-kf`;

  const oldPwdRef = useRef<HTMLInputElement>(null);
  const newPwdRef = useRef<HTMLInputElement>(null);
  const confirmPwdRef = useRef<HTMLInputElement>(null);
  const helloPwdRef = useRef<HTMLInputElement>(null);

  const tabButtonRefs = useRef<Record<SettingsTab, HTMLButtonElement | null>>({
    security: null,
    backup: null,
    architecture: null,
  });
  const panelRefs = useRef<Record<SettingsTab, HTMLDivElement | null>>({
    security: null,
    backup: null,
    architecture: null,
  });

  // Password form state (deferred validation after blur/submit)
  const [oldPassword, setOldPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [showOldPwd, setShowOldPwd] = useState(false);
  const [showNewPwd, setShowNewPwd] = useState(false);
  const [showConfirmPwd, setShowConfirmPwd] = useState(false);
  const [touchedPwd, setTouchedPwd] = useState({ old: false, next: false, confirm: false });
  const [submittedPwd, setSubmittedPwd] = useState(false);
  const [pwdLoading, setPwdLoading] = useState(false);
  const [pwdServerError, setPwdServerError] = useState<string | null>(null);
  const [pwdSuccess, setPwdSuccess] = useState(false);

  // Recovery rotation state
  const [confirmRotate, setConfirmRotate] = useState(false);
  const [newRecoveryCode, setNewRecoveryCode] = useState<string | null>(null);
  const [copiedRecovery, setCopiedRecovery] = useState(false);
  const [recLoading, setRecLoading] = useState(false);

  // Encrypted backup snapshot state
  const [backupPath, setBackupPath] = useState<string | null>(null);
  const [copiedBackupPath, setCopiedBackupPath] = useState(false);
  const [backupLoading, setBackupLoading] = useState(false);

  // Windows Hello enrollment state
  const [helloStatus, setHelloStatus] = useState<WindowsHelloStatus | null>(null);
  const [helloConfirming, setHelloConfirming] = useState(false);
  const [helloPassword, setHelloPassword] = useState("");
  const [showHelloPwd, setShowHelloPwd] = useState(false);
  const [helloKeyFile, setHelloKeyFile] = useState("");
  const [helloTouched, setHelloTouched] = useState(false);
  const [helloSubmitted, setHelloSubmitted] = useState(false);
  const [helloLoading, setHelloLoading] = useState(false);
  const [helloError, setHelloError] = useState<string | null>(null);

  // Vault path copy feedback
  const [copiedVaultPath, setCopiedVaultPath] = useState(false);

  const [liveStatusMsg, setLiveStatusMsg] = useState("");

  const refreshHelloStatus = useCallback(async () => {
    try {
      const hs = await api.getWindowsHelloStatus();
      setHelloStatus(hs);
    } catch {
      setHelloStatus(null);
    }
  }, []);

  useEffect(() => {
    refreshHelloStatus();
  }, [refreshHelloStatus, status?.windows_hello_enabled]);

  // Support native Find-in-Page (`beforematch`) across hidden="until-found" tabpanels
  useEffect(() => {
    const cleanups: Array<() => void> = [];
    for (const tabDef of SETTINGS_TABS) {
      const el = panelRefs.current[tabDef.id];
      if (!el) continue;
      const onBeforeMatch = () => onTabChange(tabDef.id);
      el.addEventListener("beforematch", onBeforeMatch);
      cleanups.push(() => el.removeEventListener("beforematch", onBeforeMatch));
    }
    return () => cleanups.forEach((fn) => fn());
  }, [onTabChange]);

  // Derived field errors shown only after blur on edited fields or submit
  const oldPwdError =
    (submittedPwd || touchedPwd.old) && !oldPassword
      ? "Enter your current master password."
      : null;

  const newPwdError =
    submittedPwd || touchedPwd.next
      ? !newPassword
        ? "Enter a new master password."
        : newPassword.length < 12
          ? "Password must be at least 12 characters."
          : null
      : null;

  const confirmPwdError =
    submittedPwd || touchedPwd.confirm
      ? !confirmPassword
        ? "Confirm your new master password."
        : newPassword !== confirmPassword
          ? "Passwords do not match."
          : null
      : null;

  const helloPwdError =
    (helloSubmitted || helloTouched) && !helloPassword
      ? "Enter your current master password to enroll Windows Hello."
      : null;

  const handleTabKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const currentIndex = SETTINGS_TABS.findIndex((t) => t.id === activeTab);
    if (currentIndex === -1) return;

    let nextIndex: number | null = null;
    if (e.key === "ArrowRight") nextIndex = (currentIndex + 1) % SETTINGS_TABS.length;
    else if (e.key === "ArrowLeft")
      nextIndex = (currentIndex - 1 + SETTINGS_TABS.length) % SETTINGS_TABS.length;
    else if (e.key === "Home") nextIndex = 0;
    else if (e.key === "End") nextIndex = SETTINGS_TABS.length - 1;

    if (nextIndex !== null) {
      e.preventDefault();
      const targetTab = SETTINGS_TABS[nextIndex].id;
      onTabChange(targetTab);
      const btn = tabButtonRefs.current[targetTab];
      btn?.focus();
      btn?.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  };

  const handleChangePassword = async (e: React.FormEvent) => {
    e.preventDefault();
    setPwdServerError(null);
    setPwdSuccess(false);
    setSubmittedPwd(true);

    if (!oldPassword) {
      oldPwdRef.current?.focus();
      return;
    }
    if (!newPassword || newPassword.length < 12) {
      newPwdRef.current?.focus();
      return;
    }
    if (!confirmPassword || newPassword !== confirmPassword) {
      confirmPwdRef.current?.focus();
      return;
    }

    try {
      setPwdLoading(true);
      await api.changePassword(oldPassword, newPassword);
      setPwdSuccess(true);
      setLiveStatusMsg("Master password updated cleanly.");
      toast.success("Master password rotated cleanly");
      setOldPassword("");
      setNewPassword("");
      setConfirmPassword("");
      setTouchedPwd({ old: false, next: false, confirm: false });
      setSubmittedPwd(false);
      setShowOldPwd(false);
      setShowNewPwd(false);
      setShowConfirmPwd(false);
      setTimeout(() => setPwdSuccess(false), 4500);
      onRefreshStatus();
    } catch (err) {
      const msg = `Password change failed: ${err}`;
      setPwdServerError(msg);
      setLiveStatusMsg(msg);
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
      setCopiedRecovery(false);
      setConfirmRotate(false);
      setLiveStatusMsg("Emergency recovery code rotated.");
      toast.success("Emergency recovery key rotated");
      onRefreshStatus();
    } catch (err) {
      toast.error(`Failed to rotate recovery code: ${err}`);
    } finally {
      setRecLoading(false);
    }
  };

  const handleCopyText = async (
    value: string,
    onFlag: React.Dispatch<React.SetStateAction<boolean>>,
    toastLabel: string,
  ) => {
    await navigator.clipboard.writeText(value);
    onFlag(true);
    toast.success(toastLabel);
    setTimeout(() => onFlag(false), 2500);
  };

  const handleCreateBackup = async () => {
    try {
      setBackupLoading(true);
      const path = await api.createBackup();
      setBackupPath(path);
      setCopiedBackupPath(false);
      setLiveStatusMsg("Encrypted vault snapshot created.");
      toast.success("Encrypted snapshot created");
    } catch (err) {
      toast.error(`Backup failed: ${err}`);
    } finally {
      setBackupLoading(false);
    }
  };

  const handleEnableWindowsHello = async (e: React.FormEvent) => {
    e.preventDefault();
    setHelloError(null);
    setHelloSubmitted(true);
    if (!helloPassword) {
      helloPwdRef.current?.focus();
      return;
    }

    try {
      setHelloLoading(true);
      await api.enableWindowsHello(
        helloPassword,
        helloKeyFile.trim() ? helloKeyFile.trim() : undefined,
      );
      setHelloConfirming(false);
      setHelloTouched(false);
      setHelloSubmitted(false);
      await refreshHelloStatus();
      onRefreshStatus();
      setLiveStatusMsg("Windows Hello unlock enabled.");
      toast.success("Windows Hello Unlock enabled for this vault");
    } catch (err) {
      setHelloError(String(err));
    } finally {
      setHelloPassword("");
      setHelloKeyFile("");
      setShowHelloPwd(false);
      setHelloLoading(false);
    }
  };

  const handleDisableWindowsHello = async () => {
    try {
      setHelloLoading(true);
      setHelloError(null);
      await api.disableWindowsHello();
      await refreshHelloStatus();
      onRefreshStatus();
      setLiveStatusMsg("Windows Hello unlock disabled.");
      toast.success("Windows Hello Unlock disabled and slot removed");
    } catch (err) {
      setHelloError(String(err));
    } finally {
      setHelloLoading(false);
    }
  };

  const vaultGen = metrics?.vault_generation ?? status?.generation ?? 1;
  const containerSize = formatBytes(metrics?.vault_size_bytes ?? 0);
  const helloSummaryTitle = helloStatus?.enabled
    ? "Enabled"
    : helloStatus?.available
      ? "Not Enrolled"
      : "Unavailable";

  const hiddenUntilFoundProp = (isHidden: boolean): Record<string, unknown> =>
    isHidden ? { hidden: "until-found" } : {};

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-4">
      <div aria-live="polite" className="visually-hidden">
        {liveStatusMsg}
      </div>

      {/* Page title row styled cleanly to match DashboardShell */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1
            id={pageTitleId}
            tabIndex={-1}
            className="text-foreground text-lg font-semibold tracking-tight outline-none"
          >
            Vault Settings
          </h1>
          <p className="text-muted-foreground text-xs">
            Manage master credentials, Windows Hello biometrics, offline snapshots, and crypto specs.
          </p>
        </div>

        <Badge variant="outline" className="gap-1.5 font-mono text-[11px]">
          <SlidersHorizontalIcon className="size-3.5" aria-hidden="true" />
          Gen #{vaultGen} · 100% Local Container
        </Badge>
      </div>

      {/* Overview-inspired 3-card status strip */}
      <div className="grid gap-3 sm:grid-cols-3">
        <KeeprPatternCard
          className="shadow-xs"
          contentClassName="gap-2 p-4"
          headingAs="h2"
          badgeIcon={<ShieldCheckIcon aria-hidden="true" />}
          badgeLabel="Cipher & KDF"
          title="XChaCha20-Poly1305"
          description="Argon2id (64 MB, t=3, p=4) with HKDF-SHA256 key wrapping."
        />
        <KeeprPatternCard
          className="shadow-xs"
          contentClassName="gap-2 p-4"
          headingAs="h2"
          badgeIcon={<FingerprintIcon aria-hidden="true" />}
          badgeLabel="Windows Hello"
          title={helloSummaryTitle}
          description={
            helloStatus?.enabled && helloStatus.enrolled_at
              ? `Enrolled on this device · ${new Date(helloStatus.enrolled_at * 1000).toLocaleDateString()}`
              : "Device-bound Passport KSP biometric unlock slot."
          }
        />
        <KeeprPatternCard
          className="shadow-xs"
          contentClassName="gap-2 p-4"
          headingAs="h2"
          badgeIcon={<HardDriveIcon aria-hidden="true" />}
          badgeLabel="Local Container"
          title={`Gen #${vaultGen} (${containerSize})`}
          description="Offline authenticated binary container stored on disk."
        />
      </div>

      {/* Accessible tablist bar */}
      <div
        role="tablist"
        aria-label="Settings sections"
        onKeyDown={handleTabKeyDown}
        className="border-border flex flex-nowrap items-center gap-1 overflow-x-auto border-b"
      >
        {SETTINGS_TABS.map(({ id, label, icon: Icon }) => {
          const isSelected = activeTab === id;
          return (
            <button
              key={id}
              ref={(el) => {
                tabButtonRefs.current[id] = el;
              }}
              type="button"
              role="tab"
              id={`${baseId}-tab-${id}`}
              aria-selected={isSelected}
              tabIndex={isSelected ? 0 : -1}
              onClick={() => onTabChange(id)}
              className={cn(
                "keepr-tab inline-flex shrink-0 cursor-pointer items-center gap-2 px-3.5 py-2.5 text-xs font-medium whitespace-nowrap transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-slate-900",
                isSelected ? "text-foreground" : "text-muted-foreground hover:text-foreground",
              )}
            >
              <Icon className="size-3.5 shrink-0" aria-hidden="true" />
              <span>{label}</span>
            </button>
          );
        })}
      </div>

      {/* Panel 1: Security & Access */}
      <div
        ref={(el) => {
          panelRefs.current.security = el;
        }}
        role="tabpanel"
        aria-labelledby={`${baseId}-tab-security`}
        {...hiddenUntilFoundProp(activeTab !== "security")}
      >
        <div className="grid gap-3 lg:grid-cols-2">
          {/* Left card: Change Master Password */}
          <Card size="sm" className="shadow-xs">
            <CardHeader className="border-b pb-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className="bg-muted flex size-7 items-center justify-center rounded-lg border">
                    <KeyRoundIcon className="text-foreground size-3.5" aria-hidden="true" />
                  </span>
                  <div>
                    <CardTitle>
                      <h2 id={pwdFormTitleId} className="text-sm font-semibold">
                        Change Master Password
                      </h2>
                    </CardTitle>
                    <CardDescription className="text-xs">
                      Rewraps the container key header immediately.
                    </CardDescription>
                  </div>
                </div>
                <Badge variant="outline" className="font-mono text-[10px]">
                  Zero Re-encryption
                </Badge>
              </div>
            </CardHeader>

            <CardContent className="pt-1">
              <form
                aria-labelledby={pwdFormTitleId}
                onSubmit={handleChangePassword}
                noValidate
                className="flex flex-col gap-3.5"
              >
                <div className="flex flex-col gap-1.5">
                  <Label htmlFor={oldPwdId} className="text-xs font-medium">
                    Current Master Password <span aria-hidden="true">*</span>
                  </Label>
                  <div className="relative">
                    <Input
                      ref={oldPwdRef}
                      id={oldPwdId}
                      name="currentPassword"
                      type={showOldPwd ? "text" : "password"}
                      required
                      autoComplete="current-password"
                      placeholder="Enter current master password"
                      value={oldPassword}
                      aria-invalid={Boolean(oldPwdError)}
                      aria-describedby={oldPwdError ? `${oldPwdId}-error` : undefined}
                      onBlur={() => setTouchedPwd((prev) => ({ ...prev, old: true }))}
                      onChange={(e) => {
                        setOldPassword(e.target.value);
                        setPwdServerError(null);
                      }}
                      className="keepr-field h-9 bg-background pr-9"
                    />
                    <button
                      type="button"
                      onClick={() => setShowOldPwd((v) => !v)}
                      aria-pressed={showOldPwd}
                      aria-label={showOldPwd ? "Hide current password" : "Show current password"}
                      className="text-muted-foreground hover:text-foreground absolute top-1/2 right-2.5 -translate-y-1/2 rounded p-0.5"
                    >
                      {showOldPwd ? (
                        <EyeOffIcon className="size-3.5" aria-hidden="true" />
                      ) : (
                        <EyeIcon className="size-3.5" aria-hidden="true" />
                      )}
                    </button>
                  </div>
                  {oldPwdError && (
                    <p
                      id={`${oldPwdId}-error`}
                      className="text-destructive flex items-center gap-1 text-[11px] font-medium"
                    >
                      <AlertCircleIcon className="size-3 shrink-0" aria-hidden="true" />
                      {oldPwdError}
                    </p>
                  )}
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div className="flex flex-col gap-1.5">
                    <Label htmlFor={newPwdId} className="text-xs font-medium">
                      New Password <span aria-hidden="true">*</span>
                    </Label>
                    <span id={`${newPwdId}-hint`} className="text-muted-foreground text-[11px]">
                      At least 12 characters.
                    </span>
                    <div className="relative">
                      <Input
                        ref={newPwdRef}
                        id={newPwdId}
                        name="newPassword"
                        type={showNewPwd ? "text" : "password"}
                        required
                        minLength={12}
                        autoComplete="new-password"
                        placeholder="New password"
                        value={newPassword}
                        aria-invalid={Boolean(newPwdError)}
                        aria-describedby={
                          newPwdError ? `${newPwdId}-hint ${newPwdId}-error` : `${newPwdId}-hint`
                        }
                        onBlur={() => setTouchedPwd((prev) => ({ ...prev, next: true }))}
                        onChange={(e) => {
                          setNewPassword(e.target.value);
                          setPwdServerError(null);
                        }}
                        className="keepr-field h-9 bg-background pr-9"
                      />
                      <button
                        type="button"
                        onClick={() => setShowNewPwd((v) => !v)}
                        aria-pressed={showNewPwd}
                        aria-label={showNewPwd ? "Hide new password" : "Show new password"}
                        className="text-muted-foreground hover:text-foreground absolute top-1/2 right-2.5 -translate-y-1/2 rounded p-0.5"
                      >
                        {showNewPwd ? (
                          <EyeOffIcon className="size-3.5" aria-hidden="true" />
                        ) : (
                          <EyeIcon className="size-3.5" aria-hidden="true" />
                        )}
                      </button>
                    </div>
                    {newPwdError && (
                      <p
                        id={`${newPwdId}-error`}
                        className="text-destructive flex items-center gap-1 text-[11px] font-medium"
                      >
                        <AlertCircleIcon className="size-3 shrink-0" aria-hidden="true" />
                        {newPwdError}
                      </p>
                    )}
                  </div>

                  <div className="flex flex-col gap-1.5">
                    <Label htmlFor={confirmPwdId} className="text-xs font-medium">
                      Confirm Password <span aria-hidden="true">*</span>
                    </Label>
                    <span id={`${confirmPwdId}-hint`} className="text-muted-foreground text-[11px]">
                      Re-enter your new password.
                    </span>
                    <div className="relative">
                      <Input
                        ref={confirmPwdRef}
                        id={confirmPwdId}
                        name="confirmNewPassword"
                        type={showConfirmPwd ? "text" : "password"}
                        required
                        minLength={12}
                        autoComplete="new-password"
                        placeholder="Confirm password"
                        value={confirmPassword}
                        aria-invalid={Boolean(confirmPwdError)}
                        aria-describedby={
                          confirmPwdError
                            ? `${confirmPwdId}-hint ${confirmPwdId}-error`
                            : `${confirmPwdId}-hint`
                        }
                        onBlur={() => setTouchedPwd((prev) => ({ ...prev, confirm: true }))}
                        onChange={(e) => {
                          setConfirmPassword(e.target.value);
                          setPwdServerError(null);
                        }}
                        className="keepr-field h-9 bg-background pr-9"
                      />
                      <button
                        type="button"
                        onClick={() => setShowConfirmPwd((v) => !v)}
                        aria-pressed={showConfirmPwd}
                        aria-label={
                          showConfirmPwd ? "Hide confirm password" : "Show confirm password"
                        }
                        className="text-muted-foreground hover:text-foreground absolute top-1/2 right-2.5 -translate-y-1/2 rounded p-0.5"
                      >
                        {showConfirmPwd ? (
                          <EyeOffIcon className="size-3.5" aria-hidden="true" />
                        ) : (
                          <EyeIcon className="size-3.5" aria-hidden="true" />
                        )}
                      </button>
                    </div>
                    {confirmPwdError && (
                      <p
                        id={`${confirmPwdId}-error`}
                        className="text-destructive flex items-center gap-1 text-[11px] font-medium"
                      >
                        <AlertCircleIcon className="size-3 shrink-0" aria-hidden="true" />
                        {confirmPwdError}
                      </p>
                    )}
                  </div>
                </div>

                {pwdServerError && (
                  <p
                    role="status"
                    className="text-destructive flex items-center gap-1.5 rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs font-medium"
                  >
                    <AlertCircleIcon className="size-3.5 shrink-0" aria-hidden="true" />
                    {pwdServerError}
                  </p>
                )}

                <div className="flex items-center justify-between gap-2 border-t pt-3">
                  {pwdSuccess ? (
                    <span
                      role="status"
                      className="flex items-center gap-1.5 text-xs font-medium text-emerald-700"
                    >
                      <CheckCircle2Icon className="size-3.5 text-emerald-600" aria-hidden="true" />
                      Master password updated cleanly
                    </span>
                  ) : (
                    <span className="text-muted-foreground text-[11px]">
                      Keeps all project secrets encrypted in place
                    </span>
                  )}
                  <Button type="submit" size="sm" disabled={pwdLoading}>
                    {pwdLoading ? "Updating..." : "Update Password"}
                    <ArrowRightIcon aria-hidden="true" />
                  </Button>
                </div>
              </form>
            </CardContent>
          </Card>

          {/* Right column: Windows Hello + Session Protection */}
          <div className="flex flex-col gap-3">
            <Card size="sm" className="shadow-xs">
              <CardHeader className="border-b pb-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <span className="flex size-7 items-center justify-center rounded-lg border bg-blue-50">
                      <FingerprintIcon className="size-3.5 text-blue-600" aria-hidden="true" />
                    </span>
                    <div>
                      <CardTitle>
                        <h2 id={helloFormTitleId} className="text-sm font-semibold">
                          Windows Hello Unlock
                        </h2>
                      </CardTitle>
                      <CardDescription className="text-xs">
                        Hardware-backed biometric or PIN unlock on this PC.
                      </CardDescription>
                    </div>
                  </div>
                  <span
                    className={cn(
                      "rounded-full px-2.5 py-0.5 text-[10px] font-semibold",
                      helloStatus?.enabled
                        ? "bg-emerald-100 text-emerald-800"
                        : helloStatus?.available
                          ? "bg-slate-100 text-slate-700"
                          : "bg-amber-100 text-amber-800",
                    )}
                  >
                    {helloSummaryTitle}
                  </span>
                </div>
              </CardHeader>

              <CardContent className="flex flex-col gap-3 pt-1">
                <p className="text-muted-foreground text-xs leading-relaxed">
                  Uses hardware{" "}
                  <code className="bg-muted rounded px-1 py-0.5 font-mono text-[11px] text-foreground">
                    KeyCredentialManager
                  </code>{" "}
                  bound strictly to this Windows device. Your Master Password and 256-bit Recovery
                  Key always stay valid for restoring on another PC.
                </p>

                {helloError && (
                  <p role="status" className="text-destructive text-xs font-medium">
                    {helloError}
                  </p>
                )}

                {!helloStatus?.available && helloStatus?.unavailable_reason && (
                  <div className="rounded-lg border border-amber-200 bg-amber-50 p-2.5 text-[11px] text-amber-900">
                    {helloStatus.unavailable_reason}
                  </div>
                )}

                {helloStatus?.enabled ? (
                  <div className="flex flex-wrap items-center justify-between gap-2 border-t pt-3">
                    <span className="text-muted-foreground font-mono text-[11px]">
                      Enrolled locally
                      {helloStatus.enrolled_at
                        ? ` · ${new Date(helloStatus.enrolled_at * 1000).toLocaleDateString()}`
                        : ""}
                    </span>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={handleDisableWindowsHello}
                      disabled={helloLoading}
                    >
                      {helloLoading ? "Removing..." : "Disable Windows Hello"}
                    </Button>
                  </div>
                ) : helloStatus?.available ? (
                  helloConfirming ? (
                    <form
                      aria-labelledby={helloFormTitleId}
                      onSubmit={handleEnableWindowsHello}
                      noValidate
                      className="flex flex-col gap-2.5 border-t pt-3"
                    >
                      <div className="flex flex-col gap-1">
                        <Label htmlFor={helloPwdId} className="text-xs font-medium">
                          Confirm Current Master Password <span aria-hidden="true">*</span>
                        </Label>
                        <div className="relative">
                          <Input
                            ref={helloPwdRef}
                            id={helloPwdId}
                            name="helloMasterPassword"
                            type={showHelloPwd ? "text" : "password"}
                            required
                            autoComplete="current-password"
                            placeholder="Master password"
                            value={helloPassword}
                            aria-invalid={Boolean(helloPwdError)}
                            aria-describedby={helloPwdError ? `${helloPwdId}-error` : undefined}
                            onBlur={() => setHelloTouched(true)}
                            onChange={(e) => {
                              setHelloPassword(e.target.value);
                              setHelloError(null);
                            }}
                            className="keepr-field h-9 bg-background pr-9"
                          />
                          <button
                            type="button"
                            onClick={() => setShowHelloPwd((v) => !v)}
                            aria-pressed={showHelloPwd}
                            aria-label={
                              showHelloPwd ? "Hide master password" : "Show master password"
                            }
                            className="text-muted-foreground hover:text-foreground absolute top-1/2 right-2.5 -translate-y-1/2 rounded p-0.5"
                          >
                            {showHelloPwd ? (
                              <EyeOffIcon className="size-3.5" aria-hidden="true" />
                            ) : (
                              <EyeIcon className="size-3.5" aria-hidden="true" />
                            )}
                          </button>
                        </div>
                        {helloPwdError && (
                          <p
                            id={`${helloPwdId}-error`}
                            className="text-destructive flex items-center gap-1 text-[11px] font-medium"
                          >
                            <AlertCircleIcon className="size-3 shrink-0" aria-hidden="true" />
                            {helloPwdError}
                          </p>
                        )}
                      </div>

                      <div className="flex flex-col gap-1">
                        <Label htmlFor={helloKfId} className="text-xs font-medium">
                          Key-File Path (Optional 2FA)
                        </Label>
                        <Input
                          id={helloKfId}
                          name="helloKeyFile"
                          type="text"
                          placeholder="Leave blank if not using a key file"
                          value={helloKeyFile}
                          onChange={(e) => setHelloKeyFile(e.target.value)}
                          className="h-9 bg-background font-mono text-xs"
                        />
                      </div>

                      <div className="flex items-center justify-end gap-2 pt-1">
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          onClick={() => {
                            setHelloConfirming(false);
                            setHelloPassword("");
                            setHelloKeyFile("");
                            setHelloTouched(false);
                            setHelloSubmitted(false);
                            setHelloError(null);
                          }}
                        >
                          Cancel
                        </Button>
                        <Button type="submit" size="sm" disabled={helloLoading}>
                          {helloLoading ? "Confirming in Windows..." : "Confirm & Enroll"}
                          <ArrowRightIcon aria-hidden="true" />
                        </Button>
                      </div>
                    </form>
                  ) : (
                    <div className="flex justify-end border-t pt-3">
                      <Button
                        type="button"
                        size="sm"
                        onClick={() => setHelloConfirming(true)}
                        disabled={helloLoading}
                      >
                        <FingerprintIcon aria-hidden="true" />
                        Enable Windows Hello
                      </Button>
                    </div>
                  )
                ) : null}
              </CardContent>
            </Card>

            {/* Runtime Session Guard Card */}
            <Card size="sm" className="shadow-xs">
              <CardHeader className="border-b pb-3">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <span className="bg-muted flex size-7 items-center justify-center rounded-lg border">
                      <TimerIcon className="text-foreground size-3.5" aria-hidden="true" />
                    </span>
                    <div>
                      <CardTitle>
                        <h2 className="text-sm font-semibold">Session &amp; Memory Guard</h2>
                      </CardTitle>
                      <CardDescription className="text-xs">
                        Active desktop zeroization and OS lock rules.
                      </CardDescription>
                    </div>
                  </div>
                  <Button type="button" variant="outline" size="sm" onClick={onLock}>
                    <LockIcon aria-hidden="true" />
                    Lock Now
                  </Button>
                </div>
              </CardHeader>
              <CardContent className="pt-0">
                <div className="divide-y text-xs">
                  <div className="flex items-center justify-between gap-2 py-2.5">
                    <span className="text-muted-foreground">Auto-lock policy</span>
                    <span className="font-mono font-medium">
                      {formatAutoLockLabel(status?.auto_lock_seconds)}
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-2 py-2.5">
                    <span className="text-muted-foreground">Capture exclusion</span>
                    <span className="font-mono font-medium text-emerald-700">
                      Active (WDA_EXCLUDEFROMCAPTURE)
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-2 py-2.5">
                    <span className="text-muted-foreground">OS lock &amp; sleep trigger</span>
                    <span className="font-mono font-medium text-emerald-700">
                      Monitored (Zeroizes DEK)
                    </span>
                  </div>
                </div>
              </CardContent>
            </Card>
          </div>
        </div>
      </div>

      {/* Panel 2: Backups & Recovery */}
      <div
        ref={(el) => {
          panelRefs.current.backup = el;
        }}
        role="tabpanel"
        aria-labelledby={`${baseId}-tab-backup`}
        {...hiddenUntilFoundProp(activeTab !== "backup")}
      >
        <div className="grid gap-3 lg:grid-cols-2">
          {/* Left card: Offline Encrypted Snapshots */}
          <Card size="sm" className="shadow-xs">
            <CardHeader className="border-b pb-3">
              <div className="flex items-center gap-2">
                <span className="bg-muted flex size-7 items-center justify-center rounded-lg border">
                  <HardDriveIcon className="text-foreground size-3.5" aria-hidden="true" />
                </span>
                <div>
                  <CardTitle>
                    <h2 className="text-sm font-semibold">Encrypted Vault Snapshots</h2>
                  </CardTitle>
                  <CardDescription className="text-xs">
                    Portable authenticated <code className="font-mono">.bak</code> copies for
                    offline backup.
                  </CardDescription>
                </div>
              </div>
            </CardHeader>

            <CardContent className="flex flex-col gap-3 pt-1">
              <p className="text-muted-foreground text-xs leading-relaxed">
                Generates a complete copy of <code className="font-mono">vault.devvault</code> with
                Argon2id salts and XChaCha20-Poly1305 AEAD headers intact. Only someone with your
                Master Password or 256-bit Recovery Key can open a snapshot.
              </p>

              <div>
                <Button type="button" size="sm" onClick={handleCreateBackup} disabled={backupLoading}>
                  {backupLoading ? "Creating Backup..." : "Create Encrypted Snapshot"}
                  <ArrowRightIcon aria-hidden="true" />
                </Button>
              </div>

              {backupPath && (
                <div className="flex flex-col gap-2 rounded-xl border border-emerald-200 bg-emerald-50/90 p-3 text-xs text-emerald-900">
                  <div className="flex items-center justify-between gap-2">
                    <span className="flex items-center gap-1.5 font-semibold">
                      <CheckCircle2Icon className="size-3.5 text-emerald-600" aria-hidden="true" />
                      Snapshot saved
                    </span>
                    <Button
                      type="button"
                      variant="outline"
                      size="xs"
                      onClick={() =>
                        handleCopyText(
                          backupPath,
                          setCopiedBackupPath,
                          "Snapshot path copied to clipboard",
                        )
                      }
                    >
                      {copiedBackupPath ? <CheckIcon aria-hidden="true" /> : <CopyIcon aria-hidden="true" />}
                      {copiedBackupPath ? "Copied" : "Copy Path"}
                    </Button>
                  </div>
                  <code className="bg-background rounded-md border border-emerald-200 px-2.5 py-1.5 font-mono text-[11px] break-all text-slate-800 select-all">
                    {backupPath}
                  </code>
                </div>
              )}
            </CardContent>
          </Card>

          {/* Right card: Emergency 256-Bit Recovery Code */}
          <Card size="sm" className="shadow-xs">
            <CardHeader className="border-b pb-3">
              <div className="flex items-start justify-between gap-3">
                <div className="flex min-w-0 items-center gap-2">
                  <span className="flex size-7 shrink-0 items-center justify-center rounded-lg border bg-emerald-50">
                    <RefreshCwIcon className="size-3.5 text-emerald-600" aria-hidden="true" />
                  </span>
                  <div className="min-w-0">
                    <CardTitle>
                      <h2 className="text-sm font-semibold">Emergency Recovery Key</h2>
                    </CardTitle>
                    <CardDescription className="text-xs">
                      256-bit fallback key for forgotten passwords or new PCs.
                    </CardDescription>
                  </div>
                </div>

                <div className="flex shrink-0 items-center gap-2">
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
                        : "Rotate Recovery Key"}
                  </Button>
                </div>
              </div>
            </CardHeader>

            <CardContent className="flex flex-col gap-3 pt-1">
              <p className="text-muted-foreground text-xs leading-relaxed">
                {confirmRotate
                  ? "Confirming revokes every older recovery code and wraps your vault DEK with a fresh 256-bit code."
                  : "Store your 256-bit recovery key safely offline (for example in an encrypted cloud note or physical safe) so you can unlock backups after an OS reinstall."}
              </p>

              {newRecoveryCode && (
                <div className="flex flex-col gap-2.5 rounded-xl border border-amber-200 bg-amber-50 p-3.5 text-amber-950">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 text-xs font-semibold">
                      <AlertTriangleIcon className="size-4 text-amber-600" aria-hidden="true" />
                      <span>Save this new recovery code offline</span>
                    </div>
                    <Button
                      type="button"
                      variant="outline"
                      size="xs"
                      onClick={() =>
                        handleCopyText(
                          newRecoveryCode,
                          setCopiedRecovery,
                          "Recovery code copied to clipboard",
                        )
                      }
                    >
                      {copiedRecovery ? <CheckIcon aria-hidden="true" /> : <CopyIcon aria-hidden="true" />}
                      {copiedRecovery ? "Copied" : "Copy Key"}
                    </Button>
                  </div>
                  <code className="rounded-lg border border-amber-200 bg-white p-2.5 text-center font-mono text-sm font-bold tracking-widest text-slate-900 select-all">
                    {newRecoveryCode}
                  </code>
                </div>
              )}
            </CardContent>
          </Card>
        </div>
      </div>

      {/* Panel 3: Vault & Architecture */}
      <div
        ref={(el) => {
          panelRefs.current.architecture = el;
        }}
        role="tabpanel"
        aria-labelledby={`${baseId}-tab-architecture`}
        {...hiddenUntilFoundProp(activeTab !== "architecture")}
      >
        <div className="grid gap-3 lg:grid-cols-2">
          <Card size="sm" className="shadow-xs">
            <CardHeader className="border-b pb-3">
              <div className="flex items-center gap-2">
                <span className="bg-muted flex size-7 items-center justify-center rounded-lg border">
                  <ShieldCheckIcon className="text-foreground size-3.5" aria-hidden="true" />
                </span>
                <div>
                  <CardTitle>
                    <h2 className="text-sm font-semibold">Cryptographic Specifications</h2>
                  </CardTitle>
                  <CardDescription className="text-xs">
                    Authenticated local encryption primitives baked into every container.
                  </CardDescription>
                </div>
              </div>
            </CardHeader>
            <CardContent className="pt-0">
              <div className="divide-y text-xs">
                <div className="flex items-center justify-between gap-2 py-2.5">
                  <span className="text-muted-foreground">Symmetric Cipher</span>
                  <span className="font-mono font-medium">XChaCha20-Poly1305</span>
                </div>
                <div className="flex items-center justify-between gap-2 py-2.5">
                  <span className="text-muted-foreground">Key Derivation</span>
                  <span className="font-mono font-medium">Argon2id (64MB, t=3, p=4)</span>
                </div>
                <div className="flex items-center justify-between gap-2 py-2.5">
                  <span className="text-muted-foreground">Key Hierarchy</span>
                  <span className="font-mono font-medium">HKDF-SHA256 + Domain AAD</span>
                </div>
                <div className="flex items-center justify-between gap-2 py-2.5">
                  <span className="text-muted-foreground">Memory Protection</span>
                  <span className="font-mono font-medium">VirtualLock + Zeroize</span>
                </div>
                <div className="flex items-center justify-between gap-2 py-2.5">
                  <span className="text-muted-foreground">Network &amp; Cloud Sync</span>
                  <span className="font-mono font-semibold text-emerald-700">
                    Zero Cloud / 100% Offline
                  </span>
                </div>
              </div>
            </CardContent>
          </Card>

          <Card size="sm" className="shadow-xs">
            <CardHeader className="border-b pb-3">
              <div className="flex items-start justify-between gap-3">
                <div className="flex min-w-0 items-center gap-2">
                  <span className="bg-muted flex size-7 shrink-0 items-center justify-center rounded-lg border">
                    <InfoIcon className="text-foreground size-3.5" aria-hidden="true" />
                  </span>
                  <div className="min-w-0">
                    <CardTitle>
                      <h2 className="text-sm font-semibold">Container Storage &amp; Audit</h2>
                    </CardTitle>
                    <CardDescription className="text-xs">
                      File location, format metadata, and integrity check.
                    </CardDescription>
                  </div>
                </div>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="shrink-0"
                  onClick={onOpenAudit}
                >
                  <ShieldCheckIcon aria-hidden="true" />
                  Verify Integrity
                </Button>
              </div>
            </CardHeader>
            <CardContent className="flex flex-col gap-3 pt-1">
              <div className="flex flex-col gap-1.5 rounded-xl border bg-slate-50/70 p-3">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-muted-foreground text-[11px] font-medium">
                    Active Vault Container Path
                  </span>
                  {status?.vault_path && (
                    <Button
                      type="button"
                      variant="outline"
                      size="xs"
                      onClick={() =>
                        handleCopyText(
                          status.vault_path,
                          setCopiedVaultPath,
                          "Vault path copied to clipboard",
                        )
                      }
                    >
                      {copiedVaultPath ? (
                        <CheckIcon aria-hidden="true" />
                      ) : (
                        <CopyIcon aria-hidden="true" />
                      )}
                      {copiedVaultPath ? "Copied" : "Copy"}
                    </Button>
                  )}
                </div>
                <code className="font-mono text-[11px] break-all text-slate-800 select-all">
                  {status?.vault_path || "Unknown"}
                </code>
              </div>

              <div className="divide-y text-xs">
                <div className="flex items-center justify-between gap-2 py-2">
                  <span className="text-muted-foreground">Format / Schema Version</span>
                  <span className="font-mono font-medium">
                    v{status?.format_version ?? 2} / v{status?.schema_version ?? 1}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2 py-2">
                  <span className="text-muted-foreground">Container Revision &amp; Size</span>
                  <span className="font-mono font-medium">
                    Gen #{vaultGen} ({containerSize})
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2 py-2">
                  <span className="text-muted-foreground">Windows Hello Slot</span>
                  <span className="font-mono font-medium">
                    {status?.windows_hello_enabled ? "Enrolled (Passport KSP)" : "Not Enrolled"}
                  </span>
                </div>
              </div>
            </CardContent>
          </Card>
        </div>
      </div>
    </div>
  );
};

export default SettingsPage;
