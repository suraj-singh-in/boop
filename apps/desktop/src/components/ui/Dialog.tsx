import { ModalPanel } from "./ModalPanel";
import type { ModalPanelProps } from "./ModalPanel";

export type DialogProps = Omit<ModalPanelProps, "placement">;

/** Centred modal dialog with title, optional description, body and footer actions. */
export function Dialog(props: DialogProps) {
  return <ModalPanel {...props} placement="center" />;
}
