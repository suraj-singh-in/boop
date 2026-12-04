import { ModalPanel } from "./ModalPanel";
import type { ModalPanelProps } from "./ModalPanel";

export type DrawerProps = Omit<ModalPanelProps, "placement">;

/** Modal panel anchored to the right edge (420 px wide). */
export function Drawer(props: DrawerProps) {
  return <ModalPanel {...props} placement="right" />;
}
