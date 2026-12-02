import { Modal as BurrowModal, type ModalProps } from "@burrow/ui";

/** Burrow's sheet, kept until it is answered: a press beside it doesn't close it (the owner's choice). */
export function Modal(props: Omit<ModalProps, "dismissOnScrim">) {
  return <BurrowModal {...props} dismissOnScrim={false} />;
}
