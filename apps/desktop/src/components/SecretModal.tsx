import React, { useEffect, useId, useState } from "react";
import { ArrowRightIcon, KeyRoundIcon, SparklesIcon } from "lucide-react";
import { KeeprCardModal } from "./KeeprPatternCard";
import { SecretSummary } from "../types";
import { api } from "../api";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";

interface SecretModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSave: (
    key: string,
    value: string,
    isSecret: boolean,
    category?: string
  ) => void;
  editingSecret?: SecretSummary | null;
  projectName: string;
  envName: string;
}

export const SecretModal: React.FC<SecretModalProps> = ({
  isOpen,
  onClose,
  onSave,
  editingSecret,
  projectName,
  envName,
}) => {
  const [key, setKey] = useState("");
  const [value, setValue] = useState("");
  const [isSecret, setIsSecret] = useState(true);
  const [category, setCategory] = useState("API Key");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const keyInputId = useId();
  const valueInputId = useId();
  const categoryId = useId();
  const maskedCheckboxId = useId();

  useEffect(() => {
    setError(null);
    if (editingSecret) {
      setKey(editingSecret.key);
      setIsSecret(editingSecret.is_secret);
      setCategory(editingSecret.category || "API Key");
      setLoading(true);
      api
        .revealSecret(projectName, envName, editingSecret.key)
        .then((val) => setValue(val))
        .catch(() => setValue(""))
        .finally(() => setLoading(false));
    } else {
      setKey("");
      setValue("");
      setIsSecret(true);
      setCategory("API Key");
    }
  }, [editingSecret, isOpen, projectName, envName]);

  const handleGenerateSecret = () => {
    const chars =
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_!@#$%^&*()";
    let gen = "";
    const array = new Uint8Array(32);
    crypto.getRandomValues(array);
    for (let i = 0; i < array.length; i++) {
      gen += chars[array[i] % chars.length];
    }
    setValue(gen);
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmedKey = key.trim();
    if (!trimmedKey) {
      setError("Variable key is required.");
      document.getElementById(keyInputId)?.focus();
      return;
    }
    setError(null);
    onSave(trimmedKey, value, isSecret, category || undefined);
  };

  return (
    <KeeprCardModal
      isOpen={isOpen}
      onClose={onClose}
      badgeIcon={<KeyRoundIcon aria-hidden="true" />}
      badgeLabel={editingSecret ? "Edit Variable" : "New Variable"}
      title={editingSecret ? `Update ${editingSecret.key}` : "Add Environment Variable"}
      description={`Project: ${projectName} · Environment: ${envName}`}
      maxWidthClass="max-w-lg"
    >
      <form onSubmit={handleSubmit} className="flex flex-col gap-4">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={keyInputId}>
            Variable Key <span aria-hidden="true">*</span>
          </Label>
          <Input
            id={keyInputId}
            name="secretKey"
            type="text"
            required
            autoFocus={!editingSecret}
            disabled={Boolean(editingSecret)}
            autoCorrect="off"
            autoCapitalize="none"
            spellCheck={false}
            aria-invalid={Boolean(error)}
            placeholder="e.g. DATABASE_URL, STRIPE_SECRET_KEY"
            value={key}
            onChange={(e) => {
              setKey(e.target.value.toUpperCase().replace(/\s+/g, "_"));
              if (error) setError(null);
            }}
            className="h-9 font-mono"
          />
          {error && (
            <p role="status" aria-live="polite" className="text-destructive text-xs font-medium">
              {error}
            </p>
          )}
        </div>

        <div className="flex flex-col gap-1.5">
          <div className="flex items-center justify-between gap-2">
            <Label htmlFor={valueInputId}>
              Value <span aria-hidden="true">*</span>
            </Label>
            <Button
              type="button"
              variant="ghost"
              size="xs"
              onClick={handleGenerateSecret}
              className="text-amber-700 hover:text-amber-800"
            >
              <SparklesIcon aria-hidden="true" className="size-3.5 text-amber-500" />
              Generate 32-char Secret
            </Button>
          </div>
          <Textarea
            id={valueInputId}
            name="secretValue"
            rows={4}
            required
            autoFocus={Boolean(editingSecret)}
            placeholder={loading ? "Loading plaintext..." : "Enter secret value..."}
            value={value}
            onChange={(e) => setValue(e.target.value)}
            className="min-h-24 resize-y font-mono text-xs"
          />
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor={categoryId}>Category</Label>
            <select
              id={categoryId}
              name="category"
              value={category}
              onChange={(e) => setCategory(e.target.value)}
              className="border-input bg-background focus-visible:border-ring focus-visible:ring-ring/50 h-9 rounded-lg border px-2.5 text-sm outline-none focus-visible:ring-3"
            >
              <option value="API Key">API Key</option>
              <option value="Database">Database</option>
              <option value="Authentication">Authentication</option>
              <option value="Cloud">Cloud / AWS / GCP</option>
              <option value="Payment">Payment / Stripe</option>
              <option value="Config">Configuration</option>
              <option value="Other">Other</option>
            </select>
          </div>

          <div className="flex flex-col justify-end gap-1 pb-0.5">
            <div className="flex items-center gap-2">
              <Checkbox
                id={maskedCheckboxId}
                checked={isSecret}
                onCheckedChange={(checked) => setIsSecret(checked === true)}
              />
              <Label htmlFor={maskedCheckboxId} className="cursor-pointer">
                Masked Secret
              </Label>
            </div>
            <span className="text-muted-foreground text-xs">
              Hidden by default in table views.
            </span>
          </div>
        </div>

        <div className="flex items-center justify-end gap-2 pt-2">
          <Button type="button" variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit">
            Save Secret
            <ArrowRightIcon aria-hidden="true" />
          </Button>
        </div>
      </form>
    </KeeprCardModal>
  );
};
