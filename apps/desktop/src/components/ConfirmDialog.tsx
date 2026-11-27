import React from "react";
import { AlertTriangle, Trash2 } from "lucide-react";
import { KeeprCardModal } from "./KeeprPatternCard";
import { Button } from "@/components/ui/button";

interface ConfirmDialogProps {
  isOpen: boolean;
  onClose: () => void;
  onConfirm: () => void | Promise<void>;
  badgeLabel?: string;
  title: string;
  description: string;
  confirmLabel?: string;
  cancelLabel?: string;
  isSubmitting?: boolean;
}

/**
 * In-app confirmation modal rendered on the native `<dialog>` top layer,
 * replacing browser `window.confirm()` dialogs that display WebView origin titles.
 */
export const ConfirmDialog: React.FC<ConfirmDialogProps> = ({
  isOpen,
  onClose,
  onConfirm,
  badgeLabel = "Destructive Action",
  title,
  description,
  confirmLabel = "Delete",
  cancelLabel = "Cancel",
  isSubmitting = false,
}) => {
  return (
    <KeeprCardModal
      isOpen={isOpen}
      onClose={() => {
        if (!isSubmitting) onClose();
      }}
      badgeIcon={<Trash2 className="text-rose-600" aria-hidden="true" />}
      badgeLabel={badgeLabel}
      title={title}
      maxWidthClass="max-w-md"
    >
      <div className="space-y-4">
        <div className="flex items-start gap-2.5 rounded-xl border border-rose-200 bg-rose-50/70 p-3 text-xs leading-relaxed text-rose-900">
          <AlertTriangle
            className="mt-0.5 size-4 shrink-0 text-rose-600"
            aria-hidden="true"
          />
          <p>{description}</p>
        </div>

        <div className="flex items-center justify-end gap-2 pt-1">
          <Button
            type="button"
            variant="outline"
            onClick={onClose}
            disabled={isSubmitting}
          >
            {cancelLabel}
          </Button>
          <Button
            type="button"
            variant="destructive"
            className="bg-rose-600 text-white hover:bg-rose-700"
            onClick={onConfirm}
            disabled={isSubmitting}
          >
            <Trash2 aria-hidden="true" />
            {isSubmitting ? "Deleting..." : confirmLabel}
          </Button>
        </div>
      </div>
    </KeeprCardModal>
  );
};
