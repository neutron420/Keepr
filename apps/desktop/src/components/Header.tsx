import React, { useState, useEffect } from "react";
import {
  Lock,
  HardDrive,
  Settings,
  ShieldCheck,
  Clock,
} from "lucide-react";
import { VaultStatus } from "../types";

interface HeaderProps {
  status: VaultStatus | null;
  onLock: () => void;
  onOpenSettings: () => void;
  onOpenAudit: () => void;
  onOpenBackup: () => void;
}

export const Header: React.FC<HeaderProps> = ({
  status,
  onLock,
  onOpenSettings,
  onOpenAudit,
  onOpenBackup,
}) => {
  const [timeLeft, setTimeLeft] = useState<number>(900); // 15 mins default

  useEffect(() => {
    const timer = setInterval(() => {
      setTimeLeft((prev) => (prev > 0 ? prev - 1 : 0));
    }, 1000);
    return () => clearInterval(timer);
  }, []);

  const formatTime = (seconds: number) => {
    const m = Math.floor(seconds / 60);
    const s = seconds % 60;
    return `${m}:${s < 10 ? "0" : ""}${s}`;
  };

  return (
    <header className="h-14 border-b border-slate-200 bg-white/95 backdrop-blur-md px-4 flex items-center justify-between select-none z-20 shadow-sm">
      <div className="flex items-center gap-3">
        <div className="w-8 h-8 rounded-xl overflow-hidden border border-slate-200 shadow-sm shrink-0 flex items-center justify-center bg-transparent">
          <img src="/logo.png" alt="Keepr Logo" className="w-full h-full object-cover" />
        </div>
        <div>
          <div className="flex items-center gap-2">
            <span className="font-bold text-sm tracking-tight text-slate-900 flex items-center gap-1.5">
              Keepr
              <span className="text-[10px] uppercase font-bold tracking-wider px-2 py-0.5 rounded-full bg-amber-50 text-amber-800 border border-amber-200">
                PRO
              </span>
            </span>
          </div>
        </div>

        <div className="h-4 w-px bg-slate-200 mx-1" />

        <div className="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-emerald-50 border border-emerald-200 text-emerald-700 text-xs font-medium">
          <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 animate-pulse" />
          <span>Local-First (Zero Cloud)</span>
        </div>
      </div>

      <div className="flex items-center gap-2">
        {status?.is_unlocked && (
          <div className="flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-slate-100 border border-slate-200 text-xs text-slate-600">
            <Clock className="w-3.5 h-3.5 text-slate-500" />
            <span className="font-mono text-slate-700 font-medium">Auto-lock: {formatTime(timeLeft)}</span>
          </div>
        )}

        <button
          onClick={onOpenAudit}
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-slate-50 hover:bg-slate-100 border border-slate-200 text-slate-700 hover:text-slate-900 text-xs font-medium transition-all shadow-sm"
          title="Verify Cryptographic Integrity"
        >
          <ShieldCheck className="w-3.5 h-3.5 text-emerald-600" />
          <span>Integrity Audit</span>
        </button>

        <button
          onClick={onOpenBackup}
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-slate-50 hover:bg-slate-100 border border-slate-200 text-slate-700 hover:text-slate-900 text-xs font-medium transition-all shadow-sm"
          title="Create Encrypted Backup"
        >
          <HardDrive className="w-3.5 h-3.5 text-indigo-600" />
          <span>Backup</span>
        </button>

        <button
          onClick={onOpenSettings}
          className="p-1.5 rounded-lg bg-slate-50 hover:bg-slate-100 border border-slate-200 text-slate-600 hover:text-slate-900 transition-all shadow-sm"
          title="Settings"
        >
          <Settings className="w-4 h-4" />
        </button>

        <div className="h-4 w-px bg-slate-200 mx-1" />

        <button
          onClick={onLock}
          className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-rose-50 hover:bg-rose-100 border border-rose-200 text-rose-700 hover:text-rose-800 text-xs font-medium transition-all shadow-sm"
          title="Lock Vault Now (Ctrl+L)"
        >
          <Lock className="w-3.5 h-3.5 text-rose-600" />
          <span>Lock Vault</span>
        </button>
      </div>
    </header>
  );
};
