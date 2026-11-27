"use client";

import {
  createContext,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { ArrowRightIcon, XIcon } from "lucide-react";
import { cn } from "@/lib/utils";
import { Badge } from "@/components/reui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";

const KeeprDialogContainerContext = createContext<HTMLElement | null>(null);

export function useKeeprDialogContainer() {
  return useContext(KeeprDialogContainerContext);
}

interface KeeprPatternCardProps {
  badgeIcon?: ReactNode;
  badgeLabel: string;
  title?: string;
  titleId?: string;
  headingAs?: "h1" | "h2";
  description?: string;
  ctaLabel?: string;
  onCtaClick?: () => void;
  secondaryCta?: ReactNode;
  onClose?: () => void;
  className?: string;
  contentClassName?: string;
  children?: ReactNode;
}

/**
 * Unified ReUI card component (Card + CardContent + Badge + centered copy + CTA)
 * used across Keepr creation dialogs, settings/audit modals, KPIs, and empty states.
 */
export function KeeprPatternCard({
  badgeIcon,
  badgeLabel,
  title,
  titleId,
  headingAs = "h1",
  description,
  ctaLabel,
  onCtaClick,
  secondaryCta,
  onClose,
  className,
  contentClassName,
  children,
}: KeeprPatternCardProps) {
  const Heading = headingAs;
  return (
    <Card className={cn("relative w-full overflow-hidden p-0 shadow-sm", className)}>
      {onClose && (
        <button
          type="button"
          onClick={onClose}
          aria-label="Close dialog"
          className="absolute top-3.5 right-3.5 z-10 inline-flex size-7 items-center justify-center rounded-full border border-slate-200 bg-white text-slate-500 transition-colors hover:bg-slate-50 hover:text-slate-900 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-slate-900"
        >
          <XIcon className="size-3.5" aria-hidden="true" />
        </button>
      )}

      <CardContent
        className={cn(
          "flex flex-col items-center gap-4 p-6 text-center",
          contentClassName
        )}
      >
        <Badge variant="outline">
          {badgeIcon}
          {badgeLabel}
        </Badge>

        {title && (
          <Heading
            id={titleId}
            className="text-foreground text-center text-base font-semibold tracking-tight"
          >
            {title}
          </Heading>
        )}

        {description && (
          <p className="text-muted-foreground max-w-sm text-center text-sm leading-relaxed">
            {description}
          </p>
        )}

        {children}

        {(ctaLabel || secondaryCta) && (
          <div className="flex flex-wrap items-center justify-center gap-2 pt-1">
            {secondaryCta}
            {ctaLabel && onCtaClick && (
              <Button type="button" className="w-fit" onClick={onCtaClick}>
                {ctaLabel}
                <ArrowRightIcon aria-hidden="true" />
              </Button>
            )}
          </div>
        )}
      </CardContent>
    </Card>
  );
}

interface KeeprCardModalProps {
  isOpen: boolean;
  onClose: () => void;
  badgeIcon?: ReactNode;
  badgeLabel: string;
  title: string;
  description?: string;
  maxWidthClass?: string;
  children: ReactNode;
}

/**
 * Accessible native `<dialog>` modal rendering KeeprPatternCard in the top layer
 * with Esc dismissal, light-dismiss outside clicks, and scroll containment.
 */
export function KeeprCardModal({
  isOpen,
  onClose,
  badgeIcon,
  badgeLabel,
  title,
  description,
  maxWidthClass = "max-w-md",
  children,
}: KeeprCardModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const [dialogEl, setDialogEl] = useState<HTMLElement | null>(null);
  const titleId = useId();

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (isOpen) {
      setDialogEl(dialog);
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close();
      setDialogEl(null);
    }
  }, [isOpen]);

  // Fallback light-dismiss when native HTMLDialogElement.closedBy is unsupported.
  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog || "closedBy" in HTMLDialogElement.prototype) return;

    const isOutside = (e: PointerEvent) => {
      const rect = dialog.getBoundingClientRect();
      return (
        e.clientX < rect.left ||
        e.clientX > rect.right ||
        e.clientY < rect.top ||
        e.clientY > rect.bottom
      );
    };

    let pressedOutside = false;
    const handlePointerDown = (e: PointerEvent) => {
      pressedOutside = isOutside(e);
    };
    const handlePointerUp = (e: PointerEvent) => {
      if (pressedOutside && isOutside(e)) {
        dialog.close();
      }
      pressedOutside = false;
    };

    dialog.addEventListener("pointerdown", handlePointerDown);
    dialog.addEventListener("pointerup", handlePointerUp);
    return () => {
      dialog.removeEventListener("pointerdown", handlePointerDown);
      dialog.removeEventListener("pointerup", handlePointerUp);
    };
  }, []);

  return (
    <dialog
      ref={dialogRef}
      {...({ closedby: "any" } as Record<string, string>)}
      aria-labelledby={titleId}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClose={() => {
        if (isOpen) onClose();
      }}
      className={cn("keepr-dialog w-full", maxWidthClass)}
    >
      {isOpen && (
        <KeeprDialogContainerContext.Provider value={dialogEl}>
          <KeeprPatternCard
            badgeIcon={badgeIcon}
            badgeLabel={badgeLabel}
            title={title}
            titleId={titleId}
            description={description}
            onClose={onClose}
            className="shadow-2xl"
          >
            <div className="w-full text-left">{children}</div>
          </KeeprPatternCard>
        </KeeprDialogContainerContext.Provider>
      )}
    </dialog>
  );
}
