// shared/ui Modal — Ark dialog: focus trap, Escape, outside-click policy,
// labelled-by wiring. Controlled (open + onOpenChange).
import type { ReactNode } from "react";
import {
  DialogBackdrop,
  DialogCloseTrigger,
  DialogContent,
  DialogDescription,
  DialogPositioner,
  DialogRoot,
  DialogTitle,
} from "@ark-ui/react/dialog";

export function Modal({
  open,
  onOpenChange,
  title,
  description,
  children,
  wide,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  children: ReactNode;
  wide?: boolean;
}) {
  return (
    <DialogRoot open={open} onOpenChange={(d) => onOpenChange(d.open)} modal>
      <DialogBackdrop className="fixed inset-0 z-50 bg-black/55" />
      <DialogPositioner className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto p-6">
        <DialogContent
          className={`w-full border-2 border-foreground bg-background shadow-overlay ${
            wide ? "max-w-2xl" : "max-w-md"
          }`}
        >
          <div className="flex items-start justify-between gap-2 border-b border-separator bg-card px-4 py-3">
            <div>
              <DialogTitle className="font-display text-2xl text-stencil">{title}</DialogTitle>
              {description && (
                <DialogDescription className="mt-1 text-xs text-muted-foreground">
                  {description}
                </DialogDescription>
              )}
            </div>
            <DialogCloseTrigger
              aria-label="Cerrar diálogo"
              className="press shrink-0 border-2 border-foreground bg-background px-2 py-1 text-xs font-semibold"
            >
              ✕
            </DialogCloseTrigger>
          </div>
          <div className="p-4">{children}</div>
        </DialogContent>
      </DialogPositioner>
    </DialogRoot>
  );
}
