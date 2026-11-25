import React, { useEffect, useId, useState } from "react";
import { ArrowRightIcon, FolderPlusIcon } from "lucide-react";
import { KeeprCardModal } from "./KeeprPatternCard";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

interface ProjectModalProps {
  isOpen: boolean;
  onClose: () => void;
  onCreate: (name: string, description?: string) => void;
}

export const ProjectModal: React.FC<ProjectModalProps> = ({
  isOpen,
  onClose,
  onCreate,
}) => {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [error, setError] = useState<string | null>(null);
  const nameId = useId();
  const nameHelpId = useId();
  const descId = useId();

  useEffect(() => {
    if (!isOpen) {
      setError(null);
    }
  }, [isOpen]);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = name.trim();
    if (!trimmed) {
      setError("Project name is required.");
      document.getElementById(nameId)?.focus();
      return;
    }
    setError(null);
    onCreate(trimmed, description.trim() || undefined);
    setName("");
    setDescription("");
  };

  return (
    <KeeprCardModal
      isOpen={isOpen}
      onClose={onClose}
      badgeIcon={<FolderPlusIcon aria-hidden="true" />}
      badgeLabel="New Project"
      title="Create a Vault Project"
      description="Group encrypted secrets and environment variables by service or application."
      maxWidthClass="max-w-md"
    >
      <form onSubmit={handleSubmit} className="flex flex-col gap-4">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={nameId}>
            Project Name <span aria-hidden="true">*</span>
          </Label>
          <Input
            id={nameId}
            name="projectName"
            type="text"
            required
            autoFocus
            autoCorrect="off"
            autoCapitalize="none"
            spellCheck={false}
            aria-invalid={Boolean(error)}
            aria-describedby={nameHelpId}
            placeholder="e.g. backend-api, my-nextjs-app"
            value={name}
            onChange={(e) => {
              setName(e.target.value.toLowerCase().replace(/[^a-z0-9-_]/g, ""));
              if (error) setError(null);
            }}
            className="h-9 font-mono"
          />
          <span id={nameHelpId} className="text-muted-foreground text-xs">
            Alphanumeric characters, dashes, and underscores only.
          </span>
          {error && (
            <p role="status" aria-live="polite" className="text-destructive text-xs font-medium">
              {error}
            </p>
          )}
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={descId}>Description (Optional)</Label>
          <Input
            id={descId}
            name="projectDescription"
            type="text"
            placeholder="Brief description of this service or app"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            className="h-9"
          />
        </div>

        <div className="flex items-center justify-end gap-2 pt-2">
          <Button type="button" variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit">
            Create Project
            <ArrowRightIcon aria-hidden="true" />
          </Button>
        </div>
      </form>
    </KeeprCardModal>
  );
};
