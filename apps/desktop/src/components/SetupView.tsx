import { copySensitiveText } from "../api";
import React, { useState } from "react";
import { toast } from "sonner";
import {
  Eye,
  EyeOff,
  Copy,
  Check,
  AlertTriangle,
  Lock,
  ArrowRight,
} from "lucide-react";
import { api, isTauriEnvironment } from "../api";

interface SetupViewProps {
  onSetupSuccess: () => void;
}

export const SetupView: React.FC<SetupViewProps> = ({ onSetupSuccess }) => {
  const [step, setStep] = useState<1 | 2>(1);
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [keyFilePath, setKeyFilePath] = useState("");
  const [loading, setLoading] = useState(false);

  // Recovery code generated from setup
  const [recoveryCode, setRecoveryCode] = useState("");
  const [acknowledged, setAcknowledged] = useState(false);
  const [copied, setCopied] = useState(false);

  // Password strength calculations
  const hasMinLength = password.length >= 12;
  const hasLower = /[a-z]/.test(password);
  const hasUpper = /[A-Z]/.test(password);
  const hasNumber = /[0-9]/.test(password);
  const hasSpecial = /[^a-zA-Z0-9]/.test(password);

  const strengthScore = [
    hasMinLength,
    hasLower,
    hasUpper,
    hasNumber,
    hasSpecial,
  ].filter(Boolean).length;

  const handleStep1Submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!isTauriEnvironment()) {
      toast.error("Desktop application required", {
        description:
          "Please launch keepr-desktop.exe or run 'npm run tauri dev' so Keepr can encrypt and save your vault container locally.",
      });
      return;
    }
    if (!hasMinLength) {
      toast.error("Password must be at least 12 characters long");
      return;
    }
    if (password !== confirmPassword) {
      toast.error("Passwords do not match");
      return;
    }

    try {
      setLoading(true);
      const res = await api.setupVault(
        password,
        keyFilePath ? keyFilePath : undefined
      );
      setRecoveryCode(res.recovery_code);
      setStep(2);
    } catch (err) {
      toast.error("Vault setup failed", { description: String(err) });
    } finally {
      setLoading(false);
    }
  };

  const handleCopyRecovery = async () => {
    await copySensitiveText(recoveryCode);
    setCopied(true);
    setTimeout(() => setCopied(false), 3000);
  };

  const handleFinish = () => {
    if (!acknowledged) {
      toast.error("Please acknowledge that you have safely stored your recovery code.");
      return;
    }
    onSetupSuccess();
  };

  return (
    <div className="min-h-screen bg-[#f8fafc] flex items-center justify-center p-6 select-none">
      <div className="w-full max-w-lg rounded-2xl bg-white border border-slate-200/90 shadow-2xl shadow-slate-200/70 overflow-hidden flex flex-col">
        {/* Header */}
        <div className="p-6 border-b border-slate-100 bg-white flex items-center gap-3">
          <div className="w-12 h-12 rounded-xl overflow-hidden shadow-md shadow-amber-500/10 shrink-0 flex items-center justify-center bg-transparent">
            <img src="/logo.png" alt="Keepr Logo" className="w-full h-full object-cover" />
          </div>
          <div>
            <h1 className="text-base font-bold text-slate-900 tracking-tight flex items-center gap-2">
              <span>Keepr Setup</span>
              <span className="text-[10px] uppercase font-bold tracking-wider px-2 py-0.5 rounded-full bg-emerald-50 text-emerald-700 border border-emerald-200">
                LOCAL-FIRST
              </span>
            </h1>
            <p className="text-xs text-slate-500">
              Initialize your zero-cloud local secrets vault container
            </p>
          </div>
        </div>

        {!isTauriEnvironment() && (
          <div className="mx-6 mt-5 p-3.5 rounded-xl bg-amber-50 border border-amber-200 text-amber-900 text-xs flex items-start gap-2.5">
            <AlertTriangle className="w-4 h-4 text-amber-600 shrink-0 mt-0.5" />
            <div className="flex-1">
              <div className="font-semibold text-amber-900">Browser Tab Detected (Chrome)</div>
              <div className="text-[11px] text-amber-800 mt-0.5 leading-relaxed">
                You are viewing Keepr inside Chrome. To create and encrypt your vault container, please open the native desktop app: <strong>keepr-desktop.exe</strong> or run <strong>npm run tauri dev</strong>.
              </div>
            </div>
          </div>
        )}

        {/* Step Indicator */}
        <div className="px-6 py-2.5 bg-slate-50 border-b border-slate-100 flex items-center justify-between text-xs font-medium text-slate-400">
          <span className={step === 1 ? "text-slate-900 font-semibold" : ""}>
            1. Master Password
          </span>
          <span className="text-slate-300">→</span>
          <span className={step === 2 ? "text-slate-900 font-semibold" : ""}>
            2. Emergency Recovery Key
          </span>
        </div>

        {/* Step 1: Master Password */}
        {step === 1 && (
          <form onSubmit={handleStep1Submit} className="p-6 flex flex-col gap-5 text-xs">
            <div className="flex flex-col gap-1.5">
              <label className="text-slate-700 font-semibold text-xs">Create Master Password</label>
              <div className="relative">
                <input
                  type={showPassword ? "text" : "password"}
                  required
                  autoFocus
                  placeholder="Enter strong master password (min 12 characters)"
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

              {/* Strength meter bar */}
              <div className="flex gap-1 mt-1">
                {[1, 2, 3, 4, 5].map((i) => (
                  <div
                    key={i}
                    className={`h-1.5 flex-1 rounded-full transition-all ${
                      i <= strengthScore
                        ? strengthScore <= 2
                          ? "bg-rose-500"
                          : strengthScore <= 4
                          ? "bg-amber-500"
                          : "bg-emerald-500"
                        : "bg-slate-100"
                    }`}
                  />
                ))}
              </div>

              {/* Requirement checks */}
              <div className="grid grid-cols-2 gap-1 text-[11px] text-slate-500 mt-1">
                <span className={hasMinLength ? "text-emerald-600 font-medium" : ""}>
                  ✓ 12+ characters
                </span>
                <span className={hasUpper && hasLower ? "text-emerald-600 font-medium" : ""}>
                  ✓ Upper & lowercase
                </span>
                <span className={hasNumber ? "text-emerald-600 font-medium" : ""}>
                  ✓ At least 1 number
                </span>
                <span className={hasSpecial ? "text-emerald-600 font-medium" : ""}>
                  ✓ At least 1 symbol
                </span>
              </div>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-slate-700 font-semibold text-xs">Confirm Master Password</label>
              <input
                type={showPassword ? "text" : "password"}
                required
                placeholder="Re-enter master password"
                value={confirmPassword}
                onChange={(e) => setConfirmPassword(e.target.value)}
                className="w-full bg-slate-50 border border-slate-200 focus:bg-white focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl px-3.5 py-2.5 text-slate-900 font-mono text-xs transition-all"
              />
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-slate-600 font-medium">
                Optional Key-File Path (Dual-Factor Authentication)
              </label>
              <input
                type="text"
                placeholder="Optional absolute path to an external key file..."
                value={keyFilePath}
                onChange={(e) => setKeyFilePath(e.target.value)}
                className="w-full bg-slate-50 border border-slate-200 focus:bg-white focus:border-amber-500 focus:ring-2 focus:ring-amber-500/20 focus:outline-none rounded-xl px-3.5 py-2 text-slate-700 font-mono text-xs transition-all"
              />
              <span className="text-[10px] text-slate-400">
                If configured, this key file must be present at unlock time alongside your password.
              </span>
            </div>

            <button
              type="submit"
              disabled={loading || !hasMinLength}
              className="mt-2 w-full py-2.5 rounded-xl bg-slate-900 hover:bg-slate-800 disabled:opacity-50 text-white font-medium transition-all shadow-md shadow-slate-900/10 flex items-center justify-center gap-2"
            >
              <span>{loading ? "Initializing Cryptographic Vault..." : "Generate Recovery Key & Proceed"}</span>
              <ArrowRight className="w-4 h-4" />
            </button>
          </form>
        )}

        {/* Step 2: Emergency Recovery Key Confirmation */}
        {step === 2 && (
          <div className="p-6 flex flex-col gap-5 text-xs">
            <div className="p-3.5 rounded-xl bg-amber-50 border border-amber-200 text-amber-900 flex items-start gap-2.5">
              <AlertTriangle className="w-5 h-5 text-amber-600 shrink-0 mt-0.5" />
              <div className="text-[11px] leading-relaxed">
                <span className="font-semibold block text-amber-900">
                  CRITICAL: Store this recovery code offline now!
                </span>
                Keepr uses zero-knowledge local encryption. If you lose your master password,
                this recovery code is the <strong>only possible way</strong> to recover your secrets.
              </div>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-slate-700 font-semibold text-xs">
                256-Bit Emergency Recovery Key (Crockford Base32 + CRC-16)
              </label>
              <div className="p-4 rounded-xl bg-slate-50 border border-slate-200 text-center shadow-inner">
                <code className="text-sm font-mono font-bold tracking-widest text-slate-900 select-all block leading-relaxed break-all">
                  {recoveryCode}
                </code>
              </div>
              <button
                type="button"
                onClick={handleCopyRecovery}
                className="mt-1 flex items-center justify-center gap-1.5 py-2 rounded-xl bg-slate-100 hover:bg-slate-200 text-slate-700 font-medium transition-all"
              >
                {copied ? (
                  <>
                    <Check className="w-3.5 h-3.5 text-emerald-600" />
                    <span>Copied Recovery Code to Clipboard</span>
                  </>
                ) : (
                  <>
                    <Copy className="w-3.5 h-3.5" />
                    <span>Copy Recovery Code</span>
                  </>
                )}
              </button>
            </div>

            {/* Acknowledgment Checkbox */}
            <label className="flex items-start gap-2.5 cursor-pointer text-slate-700 p-3 rounded-xl bg-slate-50 border border-slate-200">
              <input
                type="checkbox"
                checked={acknowledged}
                onChange={(e) => setAcknowledged(e.target.checked)}
                className="rounded border-slate-300 text-amber-600 focus:ring-0 bg-white mt-0.5"
              />
              <span className="text-[11px] leading-snug">
                I have written down or safely backed up this 256-bit emergency recovery key. I understand
                that without it and my master password, my secrets are permanently lost.
              </span>
            </label>

            <button
              type="button"
              onClick={handleFinish}
              disabled={!acknowledged}
              className="w-full py-2.5 rounded-xl bg-slate-900 hover:bg-slate-800 disabled:opacity-50 text-white font-medium transition-all shadow-md shadow-slate-900/10 flex items-center justify-center gap-2"
            >
              <Lock className="w-4 h-4" />
              <span>Enter Vault</span>
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
