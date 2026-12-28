// shared/ui Hint — Ark tooltip for icon-only controls: hover + focus
// reveal, Escape dismisses, screen readers get the label via aria.
import type { ReactNode } from "react";
import {
  TooltipContent,
  TooltipPositioner,
  TooltipRoot,
  TooltipTrigger,
} from "@ark-ui/react/tooltip";

export function Hint({ label, children }: { label: string; children: ReactNode }) {
  return (
    <TooltipRoot openDelay={250} closeDelay={0}>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipPositioner>
        <TooltipContent className="z-50 border-2 border-foreground bg-card px-2 py-1 font-tech text-[11px] text-foreground shadow-ink-sm">
          {label}
        </TooltipContent>
      </TooltipPositioner>
    </TooltipRoot>
  );
}
