import React, { useState, useEffect } from "react";
import { X, ShieldCheck, CheckCircle2, AlertCircle, RefreshCw } from "lucide-react";
import { IntegrityReport } from "../types";
import { api } from "../api";

interface AuditModalProps {
  isOpen: boolean;
  onClose: () => void;
}

export const AuditModal: React.FC<AuditModalProps> = ({ isOpen, onClose }) => {
  const [report, setReport] = useState<IntegrityReport | null>(null);
  const [loading, setLoading] = useState(false);

  const runAudit = async () => {
    try {
      setLoading(true);
      const res = await api.verifyIntegrity();
      setReport(res);
    } catch (err) {
      setReport({
        valid_magic: false,
        valid_envelope: false,
        valid_header_cbor: false,
        valid_header_hash: false,
        error_message: String(err),
      });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (isOpen) {
      runAudit();
    }
  }, [isOpen]);

  if (!isOpen) return null;

  const checks = [
    {
      title: "Magic Envelope Signature",
      desc: "Validates 4-byte 'DEVV' container magic identifier",
      passed: report?.valid_magic,
    },
    {
      title: "Binary Envelope Parsing",
      desc: "Checks format version, header length, and binary alignment",
      passed: report?.valid_envelope,
    },
    {
      title: "CBOR Metadata Structure",
      desc: "Validates deterministic CBOR serialization of vault header",
      passed: report?.valid_header_cbor,
    },
    {
      title: "Header Integrity Hash",
      desc: "Verifies SHA-256 checksum of raw CBOR header against envelope",
      passed: report?.valid_header_hash,
    },
    {
      title: "AEAD Payload Authentication Tag",
      desc: "Verifies XChaCha20-Poly1305 MAC tag with domain-separated AAD",
      passed: report?.valid_payload_auth,
    },
  ];

  const allPassed =
    report &&
    report.valid_magic &&
    report.valid_envelope &&
    report.valid_header_cbor &&
    report.valid_header_hash &&
    (report.valid_payload_auth === undefined || report.valid_payload_auth === true);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 backdrop-blur-sm p-4">
      <div className="w-full max-w-lg rounded-2xl bg-white border border-slate-200 shadow-2xl overflow-hidden flex flex-col">
        {/* Header */}
        <div className="px-5 py-4 border-b border-slate-100 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <div className="w-7 h-7 rounded-lg bg-emerald-50 border border-emerald-200 flex items-center justify-center">
              <ShieldCheck className="w-4 h-4 text-emerald-600" />
            </div>
            <h2 className="text-sm font-semibold text-slate-800">Cryptographic Integrity Audit</h2>
          </div>
          <button
            onClick={onClose}
            className="text-slate-400 hover:text-slate-600 transition-colors p-1"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Audit Body */}
        <div className="p-5 flex flex-col gap-4 text-xs">
          {/* Status banner */}
          <div
            className={`p-3 rounded-xl border flex items-center gap-2.5 ${
              allPassed
                ? "bg-emerald-50 border-emerald-200 text-emerald-800"
                : "bg-rose-50 border-rose-200 text-rose-800"
            }`}
          >
            {allPassed ? (
              <CheckCircle2 className="w-4 h-4 text-emerald-600 shrink-0" />
            ) : (
              <AlertCircle className="w-4 h-4 text-rose-600 shrink-0" />
            )}
            <span className="font-medium">
              {loading
                ? "Running cryptographic verification..."
                : allPassed
                ? "All integrity and cryptographic checks passed successfully."
                : "Integrity alert: One or more checks failed."}
            </span>
          </div>

          {/* Checklist */}
          <div className="space-y-1.5 border border-slate-200 rounded-xl p-3 bg-slate-50/70">
            {checks.map((c, i) => (
              <div
                key={i}
                className="flex items-center justify-between py-2 border-b border-slate-200/60 last:border-0"
              >
                <div>
                  <div className="font-semibold text-slate-800">{c.title}</div>
                  <div className="text-[10px] text-slate-500">{c.desc}</div>
                </div>
                <div>
                  {loading ? (
                    <RefreshCw className="w-3.5 h-3.5 text-slate-400 animate-spin" />
                  ) : c.passed === true ? (
                    <span className="text-[11px] font-medium text-emerald-600 flex items-center gap-1 bg-emerald-100/60 px-2 py-0.5 rounded-full">
                      <CheckCircle2 className="w-3.5 h-3.5" />
                      Passed
                    </span>
                  ) : c.passed === false ? (
                    <span className="text-[11px] font-medium text-rose-600 flex items-center gap-1 bg-rose-100/60 px-2 py-0.5 rounded-full">
                      <AlertCircle className="w-3.5 h-3.5" />
                      Failed
                    </span>
                  ) : (
                    <span className="text-[10px] text-slate-400">Locked</span>
                  )}
                </div>
              </div>
            ))}
          </div>

          {report?.error_message && (
            <div className="p-2.5 rounded-lg bg-rose-50 border border-rose-200 text-rose-700 text-[11px] font-mono">
              {report.error_message}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-5 py-3 border-t border-slate-100 flex items-center justify-between bg-slate-50/50">
          <button
            onClick={runAudit}
            disabled={loading}
            className="flex items-center gap-1.5 text-xs text-slate-600 hover:text-slate-900 font-medium transition-colors"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            <span>Re-run Audit</span>
          </button>
          <button
            onClick={onClose}
            className="px-4 py-1.5 rounded-lg bg-slate-200/80 hover:bg-slate-300 border border-slate-300 text-slate-700 font-medium transition-all text-xs"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
};
