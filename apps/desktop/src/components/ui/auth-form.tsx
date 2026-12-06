import { copySensitiveText } from "../../api";
"use client";

import * as React from "react";
import { useState } from "react";
import {
  ChevronLeft,
  KeyRound,
  FileKey,
  RotateCcw,
  Eye,
  EyeOff,
  Copy,
  Check,
  AlertCircle,
  Fingerprint,
} from "lucide-react";
import { motion } from "framer-motion";
import { ShaderBackground } from "@/components/ui/shader-background";
import { VaultStatus } from "../../types";
import { api, isTauriEnvironment } from "../../api";

export interface AuthFormProps {
  status: VaultStatus | null;
  initialMode?: "login" | "register";
  onSuccess: () => void;
  onBack: () => void;
}

export const AuthForm: React.FC<AuthFormProps> = ({
  status,
  initialMode,
  onSuccess,
  onBack,
}) => {
  const vaultExists = Boolean(status?.exists);
  const [mode, setMode] = useState<"login" | "register" | "recovery">(
    initialMode ?? (vaultExists ? "login" : "register"),
  );
  const [email, setEmail] = useState<string>(() => {
    try {
      return localStorage.getItem("keepr_profile_email") || "";
    } catch {
      return "";
    }
  });
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [useKeyFile, setUseKeyFile] = useState(false);
  const [keyFilePath, setKeyFilePath] = useState("");
  const [recoveryCodeInput, setRecoveryCodeInput] = useState("");

  // Generated recovery code after creating a new account/vault
  const [generatedRecoveryCode, setGeneratedRecoveryCode] = useState<string | null>(null);
  const [acknowledged, setAcknowledged] = useState(false);
  const [copiedRecovery, setCopiedRecovery] = useState(false);

  const [confirmReplaceVault, setConfirmReplaceVault] = useState(false);
  const [loading, setLoading] = useState(false);
  const [helloLoading, setHelloLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const windowsHelloEnabled = Boolean(status?.windows_hello_enabled);
  const windowsHelloAvailable = Boolean(status?.windows_hello_available);

  const switchMode = (next: "login" | "register" | "recovery") => {
    setMode(next);
    setError(null);
    setConfirmReplaceVault(false);
  };

  const handleWindowsHelloUnlock = async () => {
    if (!isTauriEnvironment()) {
      setError(
        "Keepr is open in a browser tab. Launch keepr-desktop.exe or run 'npm run tauri dev' to unlock with Windows Hello.",
      );
      return;
    }

    try {
      setHelloLoading(true);
      setError(null);
      await api.unlockWithWindowsHello();
      setPassword("");
      onSuccess();
    } catch (err) {
      setError(String(err));
    } finally {
      setHelloLoading(false);
    }
  };

  const handleLoginSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!isTauriEnvironment()) {
      setError(
        "Keepr is open in a browser tab. Launch keepr-desktop.exe or run 'npm run tauri dev' to unlock your vault.",
      );
      return;
    }
    if (!password) {
      setError("Please enter your master password.");
      return;
    }

    try {
      setLoading(true);
      setError(null);
      if (email.trim()) {
        try {
          localStorage.setItem("keepr_profile_email", email.trim());
        } catch {
          // ignore storage errors
        }
      }
      await api.unlockVault(
        password,
        useKeyFile && keyFilePath.trim() ? keyFilePath.trim() : undefined,
        undefined,
      );
      setPassword("");
      onSuccess();
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleRegisterSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!isTauriEnvironment()) {
      setError(
        "Keepr is open in a browser tab. Launch keepr-desktop.exe or run 'npm run tauri dev' to create a vault.",
      );
      return;
    }
    if (password.length < 12) {
      setError("Master password must be at least 12 characters long.");
      return;
    }
    if (password !== confirmPassword) {
      setError("Passwords do not match.");
      return;
    }
    if (vaultExists && !confirmReplaceVault) {
      setConfirmReplaceVault(true);
      return;
    }

    try {
      setLoading(true);
      setError(null);
      if (vaultExists) {
        await api.resetVault();
      }
      if (email.trim()) {
        try {
          localStorage.setItem("keepr_profile_email", email.trim());
        } catch {
          // ignore storage errors
        }
      }
      const res = await api.setupVault(
        password,
        useKeyFile && keyFilePath.trim() ? keyFilePath.trim() : undefined,
      );
      setPassword("");
      setConfirmPassword("");
      setGeneratedRecoveryCode(res.recovery_code);
      setConfirmReplaceVault(false);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleRecoverySubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!isTauriEnvironment()) {
      setError(
        "Keepr is open in a browser tab. Launch keepr-desktop.exe or run 'npm run tauri dev' to unlock your vault.",
      );
      return;
    }
    if (!recoveryCodeInput.trim()) {
      setError("Please paste your 256-bit emergency recovery key.");
      return;
    }

    try {
      setLoading(true);
      setError(null);
      await api.unlockVault(undefined, undefined, recoveryCodeInput.trim());
      onSuccess();
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleResetVault = async () => {
    if (!isTauriEnvironment()) {
      setError("Please open keepr-desktop.exe to reset your local vault.");
      return;
    }
    try {
      setLoading(true);
      setError(null);
      await api.resetVault();
      switchMode("register");
      onSuccess();
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleCopyRecovery = async () => {
    if (!generatedRecoveryCode) return;
    await copySensitiveText(generatedRecoveryCode);
    setCopiedRecovery(true);
    setTimeout(() => setCopiedRecovery(false), 3000);
  };

  return (
    <div className="relative min-h-screen w-full overflow-y-auto text-zinc-800 selection:bg-zinc-200 flex flex-col">
      <ShaderBackground className="fixed inset-0 z-0 pointer-events-none" />

      <div className="relative z-20 flex items-center justify-between px-6 pt-5 shrink-0">
        <BackButton onClick={onBack} />
      </div>

      <div className="relative z-10 flex-1 flex items-center justify-center px-4 pb-16 pt-4">
        <motion.div
          initial={{ opacity: 0, y: 20 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.8, ease: "easeOut" }}
          className="relative z-10 mx-auto w-full max-w-md p-4"
        >
          <Logo />

          {generatedRecoveryCode ? (
            <div>
              <div className="mb-6 text-center">
                <h1 className="text-2xl font-semibold text-zinc-900">Save your recovery key</h1>
                <p className="mt-2 text-sm text-zinc-600">
                  Store this 256-bit emergency key offline — it is the only way to recover your
                  vault if you forget your password.
                </p>
              </div>

              <div className="mb-4 rounded-md border border-zinc-300 bg-white/95 p-4 text-center">
                <code className="block break-all font-mono text-sm font-bold tracking-widest text-zinc-900 select-all">
                  {generatedRecoveryCode}
                </code>
              </div>

              <div className="mb-4">
                <ActionButton
                  type="button"
                  fullWidth
                  onClick={handleCopyRecovery}
                  icon={copiedRecovery ? <Check size={16} /> : <Copy size={16} />}
                >
                  {copiedRecovery ? "Copied to clipboard" : "Copy recovery key"}
                </ActionButton>
              </div>

              <label className="mb-6 flex cursor-pointer items-start gap-2.5 rounded-md border border-zinc-300 bg-white/95 p-3 text-xs text-zinc-700">
                <input
                  type="checkbox"
                  checked={acknowledged}
                  onChange={(e) => setAcknowledged(e.target.checked)}
                  className="mt-0.5 rounded border-zinc-300"
                />
                <span>
                  I have saved my recovery key somewhere safe and understand Keepr cannot reset lost
                  keys remotely.
                </span>
              </label>

              <Button
                type="button"
                disabled={!acknowledged}
                onClick={onSuccess}
                className="w-full disabled:opacity-50"
              >
                Open Keepr Dashboard
              </Button>
            </div>
          ) : (
            <>
              <Header mode={mode} onSwitchMode={switchMode} vaultExists={vaultExists} />

              {error && (
                <div className="mb-4 flex items-center gap-2 rounded-md border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-700">
                  <AlertCircle className="size-4 shrink-0 text-rose-500" />
                  <span className="break-words">{error}</span>
                </div>
              )}

              {mode === "login" && vaultExists && windowsHelloEnabled && (
                <div className="mb-4 rounded-lg border border-blue-200/80 bg-white/95 p-3 shadow-xs">
                  <button
                    type="button"
                    onClick={handleWindowsHelloUnlock}
                    disabled={loading || helloLoading || !windowsHelloAvailable}
                    className="flex w-full items-center justify-center gap-2 rounded-md border border-blue-600/20 bg-blue-50 px-4 py-2.5 text-sm font-semibold text-blue-800 transition-colors hover:bg-blue-100 disabled:cursor-not-allowed disabled:opacity-60"
                  >
                    <Fingerprint className="size-4 text-blue-600" />
                    <span>
                      {helloLoading
                        ? "Waiting for Windows Hello..."
                        : "Unlock with Windows Hello"}
                    </span>
                  </button>
                  {!windowsHelloAvailable && status?.windows_hello_reason && (
                    <p className="mt-2 text-center text-[11px] text-amber-700">
                      {status.windows_hello_reason} Use Master Password or Recovery Key below.
                    </p>
                  )}
                </div>
              )}

              {confirmReplaceVault && mode === "register" && vaultExists && (
                <div className="mb-4 rounded-md border border-amber-300 bg-amber-50/95 p-3 text-xs text-amber-900">
                  <p className="font-semibold">An existing local vault was found.</p>
                  <p className="mt-1 text-amber-800">
                    Creating a new vault will move your previous locked file to a `.reset.bak`
                    backup. Click &ldquo;Create account&rdquo; again to proceed.
                  </p>
                </div>
              )}

              {mode === "recovery" ? (
                <form onSubmit={handleRecoverySubmit}>
                  <div className="mb-6">
                    <div className="mb-1.5 flex items-end justify-between">
                      <label htmlFor="recovery-input" className="block text-sm text-zinc-600">
                        256-Bit Recovery Key
                      </label>
                      <button
                        type="button"
                        onClick={() => switchMode("login")}
                        className="text-sm text-blue-600 hover:underline"
                      >
                        Use password instead
                      </button>
                    </div>
                    <textarea
                      id="recovery-input"
                      rows={3}
                      required
                      placeholder="7K7W-NMCB-HQJ9-..."
                      value={recoveryCodeInput}
                      onChange={(e) => setRecoveryCodeInput(e.target.value.toUpperCase())}
                      className="w-full rounded-md border border-zinc-300 bg-white/95 px-3 py-2 font-mono text-sm text-zinc-900 placeholder-zinc-400 transition-colors focus:border-blue-600 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                    />
                  </div>
                  <Button type="submit" disabled={loading} className="w-full">
                    {loading ? "Verifying Recovery Key..." : "Recover & Unlock Vault"}
                  </Button>
                </form>
              ) : mode === "register" ? (
                <form onSubmit={handleRegisterSubmit}>
                  <div className="mb-3">
                    <label htmlFor="email-input" className="mb-1.5 block text-sm text-zinc-600">
                      Developer Email / Profile
                    </label>
                    <input
                      id="email-input"
                      type="text"
                      placeholder="you@domain.dev"
                      value={email}
                      onChange={(e) => setEmail(e.target.value)}
                      className="w-full rounded-md border border-zinc-300 bg-white/95 px-3 py-2 text-zinc-900 placeholder-zinc-400 transition-colors focus:border-blue-600 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                    />
                  </div>

                  <div className="mb-3">
                    <div className="mb-1.5 flex items-end justify-between">
                      <label htmlFor="password-input" className="block text-sm text-zinc-600">
                        Master Password
                      </label>
                      <span className="text-xs text-zinc-500">{password.length}/12+ chars</span>
                    </div>
                    <div className="relative">
                      <input
                        id="password-input"
                        type={showPassword ? "text" : "password"}
                        required
                        placeholder="••••••••••••"
                        value={password}
                        onChange={(e) => setPassword(e.target.value)}
                        className="w-full rounded-md border border-zinc-300 bg-white/95 px-3 py-2 pr-10 font-mono text-zinc-900 placeholder-zinc-400 transition-colors focus:border-blue-600 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                      />
                      <button
                        type="button"
                        onClick={() => setShowPassword((prev) => !prev)}
                        aria-label={showPassword ? "Hide password" : "Show password"}
                        className="absolute right-3 top-1/2 -translate-y-1/2 text-zinc-400 hover:text-zinc-600"
                      >
                        {showPassword ? <EyeOff size={16} /> : <Eye size={16} />}
                      </button>
                    </div>
                  </div>

                  <div className="mb-5">
                    <label
                      htmlFor="confirm-password-input"
                      className="mb-1.5 block text-sm text-zinc-600"
                    >
                      Confirm Master Password
                    </label>
                    <input
                      id="confirm-password-input"
                      type={showPassword ? "text" : "password"}
                      required
                      placeholder="••••••••••••"
                      value={confirmPassword}
                      onChange={(e) => setConfirmPassword(e.target.value)}
                      className="w-full rounded-md border border-zinc-300 bg-white/95 px-3 py-2 font-mono text-zinc-900 placeholder-zinc-400 transition-colors focus:border-blue-600 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                    />
                  </div>

                  {useKeyFile && (
                    <div className="mb-5">
                      <label
                        htmlFor="keyfile-input"
                        className="mb-1.5 block text-sm text-zinc-600"
                      >
                        Optional Key-File Path (2FA)
                      </label>
                      <input
                        id="keyfile-input"
                        type="text"
                        placeholder="Absolute path to local key-file..."
                        value={keyFilePath}
                        onChange={(e) => setKeyFilePath(e.target.value)}
                        className="w-full rounded-md border border-zinc-300 bg-white/95 px-3 py-2 font-mono text-xs text-zinc-900 placeholder-zinc-400 transition-colors focus:border-blue-600 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
                      />
                    </div>
                  )}

                  <Button type="submit" disabled={loading} className="w-full">
                    {loading
                      ? "Initializing Argon2id Vault..."
                      : vaultExists && confirmReplaceVault
                        ? "Confirm & Create New Account"
                        : "Create account"}
                  </Button>
                </form>
              ) : (
                <LoginForm
                  email={email}
                  password={password}
                  showPassword={showPassword}
                  useKeyFile={useKeyFile}
                  keyFilePath={keyFilePath}
                  loading={loading}
                  onEmailChange={setEmail}
                  onPasswordChange={setPassword}
                  onToggleShowPassword={() => setShowPassword((prev) => !prev)}
                  onKeyFilePathChange={setKeyFilePath}
                  onForgot={() => switchMode("recovery")}
                  onSubmit={handleLoginSubmit}
                />
              )}

              <Divider />

              {confirmReplaceVault && mode !== "register" && vaultExists && (
                <div className="mb-4 rounded-md border border-rose-300 bg-rose-50/95 p-3 text-xs text-rose-900">
                  <p className="font-semibold">Reset locked vault &amp; start fresh?</p>
                  <p className="mt-1 text-rose-800">
                    Your previous vault will be safely backed up as `.reset.bak` so you can create a
                    fresh account immediately.
                  </p>
                  <div className="mt-3 flex gap-2">
                    <button
                      type="button"
                      onClick={() => setConfirmReplaceVault(false)}
                      className="rounded-md border border-zinc-300 bg-white px-3 py-1.5 font-medium text-zinc-700 hover:bg-zinc-100"
                    >
                      Cancel
                    </button>
                    <button
                      type="button"
                      onClick={handleResetVault}
                      disabled={loading}
                      className="rounded-md bg-rose-600 px-3 py-1.5 font-medium text-white hover:bg-rose-700"
                    >
                      {loading ? "Resetting..." : "Confirm Reset Vault"}
                    </button>
                  </div>
                </div>
              )}

              <ActionButtons
                mode={mode}
                useKeyFile={useKeyFile}
                vaultExists={vaultExists}
                onToggleKeyFile={() => setUseKeyFile((prev) => !prev)}
                onToggleRecovery={() =>
                  switchMode(mode === "recovery" ? (vaultExists ? "login" : "register") : "recovery")
                }
                onResetVault={() => setConfirmReplaceVault((prev) => !prev)}
              />
            </>
          )}
        </motion.div>
      </div>
    </div>
  );
};

const BackButton: React.FC<{ onClick: () => void }> = ({ onClick }) => (
  <ActionButton type="button" onClick={onClick} icon={<ChevronLeft size={16} />}>
    Go back
  </ActionButton>
);

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  className?: string;
}

const Button: React.FC<ButtonProps> = ({ children, className, ...props }) => (
  <button
    className={`rounded-md bg-gradient-to-br from-blue-500 to-blue-700 px-4 py-2.5 text-base font-medium text-white shadow-sm transition-colors hover:from-blue-600 hover:to-blue-800 active:opacity-95 ${className || ""}`}
    {...props}
  >
    {children}
  </button>
);

const Logo: React.FC = () => (
  <div className="mb-5 flex items-center justify-center">
    <img src="/logo.png" alt="Keepr" className="h-8 w-8 rounded-md object-cover shadow-sm" />
    <span className="ml-2 text-xl font-bold text-zinc-900">Keepr</span>
  </div>
);

const Header: React.FC<{
  mode: "login" | "register" | "recovery";
  vaultExists: boolean;
  onSwitchMode: (mode: "login" | "register" | "recovery") => void;
}> = ({ mode, vaultExists, onSwitchMode }) => (
  <div className="mb-6 text-center">
    <h1 className="text-2xl font-semibold text-zinc-900">
      {mode === "register"
        ? "Create your Keepr account"
        : mode === "recovery"
          ? "Recover your vault"
          : "Sign in to your account"}
    </h1>
    <p className="mt-2 text-sm text-zinc-600">
      {mode === "register" ? (
        <>
          Already have an account?{" "}
          <button
            type="button"
            onClick={() => onSwitchMode("login")}
            className="font-medium text-blue-600 hover:underline"
          >
            Sign in.
          </button>
        </>
      ) : (
        <>
          {vaultExists ? "Want a new vault? " : "Don't have an account? "}
          <button
            type="button"
            onClick={() => onSwitchMode("register")}
            className="font-medium text-blue-600 hover:underline"
          >
            Create one.
          </button>
        </>
      )}
    </p>
  </div>
);

const ActionButtons: React.FC<{
  mode: "login" | "register" | "recovery";
  useKeyFile: boolean;
  vaultExists: boolean;
  onToggleKeyFile: () => void;
  onToggleRecovery: () => void;
  onResetVault: () => void;
}> = ({ mode, useKeyFile, vaultExists, onToggleKeyFile, onToggleRecovery, onResetVault }) => (
  <div className="space-y-3">
    <div className="grid grid-cols-2 gap-3">
      <ActionButton type="button" onClick={onToggleKeyFile} icon={<FileKey size={16} />}>
        {useKeyFile ? "Hide Key-File" : "Key-File"}
      </ActionButton>
      <ActionButton type="button" onClick={onToggleRecovery} icon={<KeyRound size={16} />}>
        {mode === "recovery" ? "Password Login" : "Recovery Key"}
      </ActionButton>
      {vaultExists && (
        <ActionButton
          type="button"
          fullWidth
          onClick={onResetVault}
          icon={<RotateCcw size={15} />}
        >
          Reset Vault &amp; Start Fresh
        </ActionButton>
      )}
    </div>
  </div>
);

interface ActionButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  icon?: React.ReactNode;
  fullWidth?: boolean;
  children?: React.ReactNode;
}

const ActionButton: React.FC<ActionButtonProps> = ({
  icon,
  fullWidth,
  children,
  className,
  ...props
}) => (
  <button
    className={`flex items-center justify-center gap-2 rounded-md border border-zinc-300 bg-white/90 px-4 py-2 text-sm font-medium text-zinc-800 shadow-xs transition-colors hover:bg-zinc-100 hover:text-zinc-900 active:bg-zinc-200/70 ${fullWidth ? "col-span-2" : ""} ${className || ""}`}
    {...props}
  >
    {icon}
    {children && <span>{children}</span>}
  </button>
);

const Divider: React.FC = () => (
  <div className="my-5 flex items-center gap-3">
    <div className="h-[1px] flex-1 bg-zinc-300" />
    <span className="shrink-0 whitespace-nowrap text-xs font-medium text-zinc-500">OR</span>
    <div className="h-[1px] flex-1 bg-zinc-300" />
  </div>
);

const LoginForm: React.FC<{
  email: string;
  password: string;
  showPassword: boolean;
  useKeyFile: boolean;
  keyFilePath: string;
  loading: boolean;
  onEmailChange: (v: string) => void;
  onPasswordChange: (v: string) => void;
  onToggleShowPassword: () => void;
  onKeyFilePathChange: (v: string) => void;
  onForgot: () => void;
  onSubmit: (e: React.FormEvent) => void;
}> = ({
  email,
  password,
  showPassword,
  useKeyFile,
  keyFilePath,
  loading,
  onEmailChange,
  onPasswordChange,
  onToggleShowPassword,
  onKeyFilePathChange,
  onForgot,
  onSubmit,
}) => (
  <form onSubmit={onSubmit}>
    <div className="mb-3">
      <label htmlFor="email-input" className="mb-1.5 block text-sm text-zinc-600">
        Email / Profile
      </label>
      <input
        id="email-input"
        type="text"
        placeholder="you@domain.dev"
        value={email}
        onChange={(e) => onEmailChange(e.target.value)}
        className="w-full rounded-md border border-zinc-300 bg-white/95 px-3 py-2 text-zinc-900 placeholder-zinc-400 transition-colors focus:border-blue-600 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
      />
    </div>
    <div className="mb-5">
      <div className="mb-1.5 flex items-end justify-between">
        <label htmlFor="password-input" className="block text-sm text-zinc-600">
          Master Password
        </label>
        <button
          type="button"
          onClick={onForgot}
          className="text-sm font-medium text-blue-600 hover:underline"
        >
          Forgot?
        </button>
      </div>
      <div className="relative">
        <input
          id="password-input"
          type={showPassword ? "text" : "password"}
          required
          autoFocus
          placeholder="••••••••••••"
          value={password}
          onChange={(e) => onPasswordChange(e.target.value)}
          className="w-full rounded-md border border-zinc-300 bg-white/95 px-3 py-2 pr-10 font-mono text-zinc-900 placeholder-zinc-400 transition-colors focus:border-blue-600 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
        />
        <button
          type="button"
          onClick={onToggleShowPassword}
          aria-label={showPassword ? "Hide password" : "Show password"}
          className="absolute right-3 top-1/2 -translate-y-1/2 text-zinc-400 hover:text-zinc-600"
        >
          {showPassword ? <EyeOff size={16} /> : <Eye size={16} />}
        </button>
      </div>
    </div>

    {useKeyFile && (
      <div className="mb-5">
        <label htmlFor="login-keyfile-input" className="mb-1.5 block text-sm text-zinc-600">
          Key-File Path (Optional 2FA)
        </label>
        <input
          id="login-keyfile-input"
          type="text"
          placeholder="Path to key-file if configured..."
          value={keyFilePath}
          onChange={(e) => onKeyFilePathChange(e.target.value)}
          className="w-full rounded-md border border-zinc-300 bg-white/95 px-3 py-2 font-mono text-xs text-zinc-900 placeholder-zinc-400 transition-colors focus:border-blue-600 focus:outline-none focus:ring-2 focus:ring-blue-500/20"
        />
      </div>
    )}

    <Button type="submit" disabled={loading} className="w-full">
      {loading ? "Unsealing Argon2id Vault..." : "Sign in"}
    </Button>
  </form>
);

export default AuthForm;
