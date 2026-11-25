import React, { useEffect, useState } from "react";
import {
  AlertCircleIcon,
  ArrowRightIcon,
  CheckCircle2Icon,
  RefreshCwIcon,
  ShieldCheckIcon,
} from "lucide-react";
import { KeeprCardModal } from "./KeeprPatternCard";
import { Badge } from "@/components/reui/badge";
import { Button } from "@/components/ui/button";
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

  const checks = [
    {
      title: "Magic Envelope Signature",
      desc: "Validates 4-byte 'DEVV' container magic identifier",
      passed: report?.valid_magic,
    },
    {
      title: "Binary Envelope Parsing",
      desc: "Checks format version, header length, and alignment",
      passed: report?.valid_envelope,
    },
    {
      title: "CBOR Metadata Structure",
      desc: "Validates deterministic CBOR header serialization",
      passed: report?.valid_header_cbor,
    },
    {
      title: "Header Integrity Hash",
      desc: "Verifies SHA-256 checksum of CBOR header vs envelope",
      passed: report?.valid_header_hash,
    },
    {
      title: "AEAD Payload Authentication Tag",
      desc: "Verifies XChaCha20-Poly1305 MAC tag with domain AAD",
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
    <KeeprCardModal
      isOpen={isOpen}
      onClose={onClose}
      badgeIcon={<ShieldCheckIcon aria-hidden="true" />}
      badgeLabel="Integrity Audit"
      title="Cryptographic Vault Verification"
      description="Inspects binary container framing, header digests, and AEAD payload authentication."
      maxWidthClass="max-w-lg"
    >
      <div className="flex flex-col gap-4">
        <div
          role="status"
          aria-live="polite"
          className={`flex items-center gap-2.5 rounded-xl border p-3 text-xs font-medium ${
            allPassed
              ? "border-emerald-200 bg-emerald-50 text-emerald-800"
              : "border-rose-200 bg-rose-50 text-rose-800"
          }`}
        >
          {allPassed ? (
            <CheckCircle2Icon className="size-4 shrink-0 text-emerald-600" aria-hidden="true" />
          ) : (
            <AlertCircleIcon className="size-4 shrink-0 text-rose-600" aria-hidden="true" />
          )}
          <span>
            {loading
              ? "Running cryptographic verification..."
              : allPassed
                ? "All integrity and cryptographic checks passed."
                : "Integrity alert: One or more checks failed."}
          </span>
        </div>

        <div className="divide-y rounded-xl border bg-slate-50/70 px-3">
          {checks.map((c) => (
            <div key={c.title} className="flex items-center justify-between gap-3 py-2.5">
              <div className="min-w-0">
                <div className="text-xs font-semibold text-slate-900">{c.title}</div>
                <div className="text-muted-foreground text-[11px]">{c.desc}</div>
              </div>
              <div className="shrink-0">
                {loading ? (
                  <RefreshCwIcon className="size-3.5 animate-spin text-slate-400" aria-hidden="true" />
                ) : c.passed === true ? (
                  <Badge variant="success-outline">Passed</Badge>
                ) : c.passed === false ? (
                  <Badge variant="destructive-outline">Failed</Badge>
                ) : (
                  <Badge variant="outline">Locked</Badge>
                )}
              </div>
            </div>
          ))}
        </div>

        {report?.error_message && (
          <div className="rounded-lg border border-rose-200 bg-rose-50 p-2.5 font-mono text-[11px] text-rose-700">
            {report.error_message}
          </div>
        )}

        <div className="flex items-center justify-between pt-2">
          <Button type="button" variant="outline" onClick={runAudit} disabled={loading}>
            <RefreshCwIcon className={loading ? "animate-spin" : ""} aria-hidden="true" />
            Re-run Audit
          </Button>
          <Button type="button" onClick={onClose}>
            Done
            <ArrowRightIcon aria-hidden="true" />
          </Button>
        </div>
      </div>
    </KeeprCardModal>
  );
};
