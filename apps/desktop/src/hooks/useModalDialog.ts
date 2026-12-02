import { useEffect, useRef } from "react";

interface UseModalDialogOptions {
  open: boolean;
  onClose: () => void;
  onOpen?: () => void;
}

/**
 * Synchronizes React `open` state with native `<dialog>.showModal()` / `.close()`,
 * handles StrictMode unmount cleanup safely, and provides backdrop-click dismissal
 * for environments without native `closedby="any"`.
 */
export function useModalDialog({ open, onClose, onOpen }: UseModalDialogOptions) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const programmaticCloseRef = useRef(false);
  const onOpenRef = useRef(onOpen);

  useEffect(() => {
    onOpenRef.current = onOpen;
  }, [onOpen]);

  useEffect(() => {
    const dlg = dialogRef.current;
    if (!dlg) return;

    if (open && !dlg.open) {
      onOpenRef.current?.();
      if (typeof dlg.showModal === "function") {
        dlg.showModal();
      } else {
        dlg.setAttribute("open", "");
      }
    } else if (!open && dlg.open) {
      programmaticCloseRef.current = true;
      if (typeof dlg.close === "function") {
        dlg.close();
      } else {
        dlg.removeAttribute("open");
      }
    }

    return () => {
      if (dlg.open) {
        programmaticCloseRef.current = true;
        if (typeof dlg.close === "function") {
          dlg.close();
        } else {
          dlg.removeAttribute("open");
        }
      }
    };
  }, [open]);

  useEffect(() => {
    const dlg = dialogRef.current;
    if (!dlg) return;

    const onNativeClose = () => {
      if (programmaticCloseRef.current) {
        programmaticCloseRef.current = false;
        return;
      }
      onClose();
    };
    dlg.addEventListener("close", onNativeClose);

    const onBackdropClick = (event: MouseEvent) => {
      if ("closedBy" in HTMLDialogElement.prototype) return;
      if (event.target !== dlg) return;
      const rect = dlg.getBoundingClientRect();
      const inside =
        rect.top <= event.clientY &&
        event.clientY <= rect.top + rect.height &&
        rect.left <= event.clientX &&
        event.clientX <= rect.left + rect.width;
      if (!inside) {
        if (typeof dlg.close === "function") {
          dlg.close();
        } else {
          onClose();
        }
      }
    };
    dlg.addEventListener("click", onBackdropClick);

    return () => {
      dlg.removeEventListener("close", onNativeClose);
      dlg.removeEventListener("click", onBackdropClick);
    };
  }, [onClose]);

  return dialogRef;
}
