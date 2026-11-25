"use client";

import type { ReactNode } from "react";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { ButtonGroup } from "@/components/ui/button-group";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";

export interface KeeprButtonGroupItem {
  id: string;
  label?: string;
  tooltip: string;
  icon?: ReactNode;
  active?: boolean;
  pressed?: boolean;
  ariaLabel?: string;
  disabled?: boolean;
  className?: string;
  onClick: () => void;
}

interface KeeprButtonGroupProps {
  items: KeeprButtonGroupItem[];
  ariaLabel: string;
  size?: "default" | "sm" | "xs" | "icon-sm" | "icon-xs";
  className?: string;
}

/**
 * Shared ButtonGroup + Tooltip control bar matching Keepr's ReUI outline button style.
 * Supports mutually exclusive toggle groups (`pressed`) as well as one-shot action bars.
 */
export function KeeprButtonGroup({
  items,
  ariaLabel,
  size = "default",
  className,
}: KeeprButtonGroupProps) {
  return (
    <ButtonGroup aria-label={ariaLabel} className={className}>
      {items.map((item) => {
        const isSelected = Boolean(item.active ?? item.pressed);
        return (
          <Tooltip key={item.id}>
            <TooltipTrigger
              render={
                <Button
                  type="button"
                  variant="outline"
                  size={size}
                  disabled={item.disabled}
                  aria-label={item.ariaLabel ?? item.label}
                  aria-pressed={item.pressed}
                  className={cn(isSelected ? "bg-muted font-medium" : "", item.className)}
                  onClick={item.onClick}
                >
                  {item.icon}
                  {item.label}
                </Button>
              }
            />
            <TooltipContent className="max-w-52 text-center">
              {item.tooltip}
            </TooltipContent>
          </Tooltip>
        );
      })}
    </ButtonGroup>
  );
}
