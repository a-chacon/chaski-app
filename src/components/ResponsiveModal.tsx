import { Modal, ModalProps } from "@heroui/react";
import { useIsMobileViewport } from "../helpers/useIsMobileViewport";

/**
 * Drop-in replacement for HeroUI's Modal that becomes a full screen
 * modal on small viewports.
 */
export default function ResponsiveModal({
  size,
  radius,
  placement,
  classNames,
  scrollBehavior,
  ...props
}: ModalProps) {
  const isMobile = useIsMobileViewport();

  if (!isMobile) {
    return (
      <Modal
        size={size}
        radius={radius}
        placement={placement}
        classNames={classNames}
        scrollBehavior={scrollBehavior}
        {...props}
      />
    );
  }

  return (
    <Modal
      {...props}
      size="full"
      radius="none"
      scrollBehavior="inside"
      classNames={{
        ...classNames,
        wrapper: `${classNames?.wrapper ?? ""} h-dvh`,
        closeButton: `${classNames?.closeButton ?? ""} top-[max(0.5rem,env(safe-area-inset-top))] right-2 w-10 h-10 p-0 flex items-center justify-center [&>svg]:w-6 [&>svg]:h-6`,
        base: `${classNames?.base ?? ""} m-0 rounded-none`,
        body: `${classNames?.body ?? ""} overflow-y-auto`,
        footer: `${classNames?.footer ?? ""} pb-[max(0.75rem,env(safe-area-inset-bottom))]`,
        header: `${classNames?.header ?? ""} pt-[max(0.75rem,env(safe-area-inset-top))]`,
      }}
    />
  );
}
