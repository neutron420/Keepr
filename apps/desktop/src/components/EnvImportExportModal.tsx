import { copySensitiveText } from "../api";
import React, { useEffect, useId, useState } from "react";
import { ArrowRightIcon, CheckIcon, CopyIcon, DownloadIcon, FileTextIcon, UploadIcon } from "lucide-react";
import { toast } from "sonner";
import { KeeprCardModal } from "./KeeprPatternCard";
import { KeeprButtonGroup } from "./KeeprButtonGroup";
import { api } from "../api";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";

interface EnvImportExportModalProps {
  isOpen: boolean;
  initialMode: "import" | "export";
  onClose: () => void;
  projectName: string;
  envName: string;
  onImportComplete: () => void;
}

export const EnvImportExportModal: React.FC<EnvImportExportModalProps> = ({
  isOpen,
  initialMode,
  onClose,
  projectName,
  envName,
  onImportComplete,
}) => {
  const [mode, setMode] = useState<"import" | "export">(initialMode);
  const [importContent, setImportContent] = useState("");
  const [overwrite, setOverwrite] = useState(true);
  const [exportContent, setExportContent] = useState("");
  const [copied, setCopied] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const importAreaId = useId();
  const exportAreaId = useId();
  const overwriteId = useId();

  useEffect(() => {
    setMode(initialMode);
    setError(null);
  }, [initialMode, isOpen]);

  useEffect(() => {
    if (isOpen && mode === "export") {
      setLoading(true);
      setError(null);
      api
        .exportEnv(projectName, envName)
        .then((res) => setExportContent(res))
        .catch((err) => setError("Export failed: " + err))
        .finally(() => setLoading(false));
    }
  }, [isOpen, mode, projectName, envName]);

  const handleImportSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!importContent.trim()) {
      setError("Please paste valid .env content before importing.");
      document.getElementById(importAreaId)?.focus();
      return;
    }

    try {
      setLoading(true);
      setError(null);
      const count = await api.importEnv(
        projectName,
        envName,
        importContent,
        overwrite
      );
      toast.success(`Imported ${count} variables into ${projectName} (${envName})`);
      setImportContent("");
      onImportComplete();
      onClose();
    } catch (err) {
      setError("Import failed: " + err);
    } finally {
      setLoading(false);
    }
  };

  const handleCopyExport = async () => {
    await copySensitiveText(exportContent);
    setCopied(true);
    toast.success("Exported .env copied to clipboard", {
      description: `${projectName} · ${envName}`,
    });
    setTimeout(() => setCopied(false), 2500);
  };

  return (
    <KeeprCardModal
      isOpen={isOpen}
      onClose={onClose}
      badgeIcon={<FileTextIcon aria-hidden="true" />}
      badgeLabel={mode === "import" ? "Import .env" : "Export .env"}
      title={`${projectName} / ${envName}`}
      description={
        mode === "import"
          ? "Paste standard KEY=VALUE lines to encrypt into this environment."
          : "Review or copy formatted .env entries for local build tooling."
      }
      maxWidthClass="max-w-xl"
    >
      <div className="flex flex-col gap-4">
        <div className="flex justify-center">
          <KeeprButtonGroup
            ariaLabel="Env transfer mode"
            size="sm"
            items={[
              {
                id: "import",
                label: "Import .env",
                tooltip: "Paste .env key=value lines and encrypt them into Keepr",
                icon: <UploadIcon aria-hidden="true" />,
                pressed: mode === "import",
                onClick: () => {
                  setMode("import");
                  setError(null);
                },
              },
              {
                id: "export",
                label: "Export .env",
                tooltip: "Preview and copy variables formatted as .env lines",
                icon: <DownloadIcon aria-hidden="true" />,
                pressed: mode === "export",
                onClick: () => {
                  setMode("export");
                  setError(null);
                },
              },
            ]}
          />
        </div>

        {error && (
          <p role="status" aria-live="polite" className="text-destructive text-xs font-medium">
            {error}
          </p>
        )}

        {mode === "import" ? (
          <form onSubmit={handleImportSubmit} className="flex flex-col gap-4">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={importAreaId}>
                Paste .env File Contents <span aria-hidden="true">*</span>
              </Label>
              <Textarea
                id={importAreaId}
                name="envImport"
                rows={9}
                required
                placeholder={`# Example .env\nDATABASE_URL="postgres://user:pass@localhost:5432/mydb"\nAPI_SECRET_KEY=sk_live_93812039123\nPORT=3000`}
                value={importContent}
                onChange={(e) => {
                  setImportContent(e.target.value);
                  if (error) setError(null);
                }}
                className="min-h-44 resize-y font-mono text-xs leading-relaxed"
              />
            </div>

            <div className="flex items-center gap-2.5">
              <Checkbox
                id={overwriteId}
                checked={overwrite}
                onCheckedChange={(checked) => setOverwrite(checked === true)}
              />
              <Label htmlFor={overwriteId} className="cursor-pointer font-normal">
                Overwrite variables if they already exist
              </Label>
            </div>

            <div className="flex items-center justify-end gap-2 pt-2">
              <Button type="button" variant="outline" onClick={onClose}>
                Cancel
              </Button>
              <Button type="submit" disabled={loading}>
                <UploadIcon aria-hidden="true" />
                {loading ? "Importing..." : "Parse & Import"}
                <ArrowRightIcon aria-hidden="true" />
              </Button>
            </div>
          </form>
        ) : (
          <div className="flex flex-col gap-4">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={exportAreaId}>Exported .env Output</Label>
              <Textarea
                id={exportAreaId}
                name="envExport"
                readOnly
                rows={9}
                value={loading ? "Generating export..." : exportContent}
                className="min-h-44 resize-y font-mono text-xs leading-relaxed select-all"
              />
            </div>

            <div className="flex items-center justify-end gap-2 pt-2">
              <Button type="button" variant="outline" onClick={onClose}>
                Close
              </Button>
              <Button type="button" onClick={handleCopyExport}>
                {copied ? (
                  <>
                    <CheckIcon aria-hidden="true" className="text-emerald-400" />
                    Copied!
                  </>
                ) : (
                  <>
                    <CopyIcon aria-hidden="true" />
                    Copy to Clipboard
                    <ArrowRightIcon aria-hidden="true" />
                  </>
                )}
              </Button>
            </div>
          </div>
        )}
      </div>
    </KeeprCardModal>
  );
};
