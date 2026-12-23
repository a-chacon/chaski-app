import React from "react";
import { ModalContent, ModalHeader, ModalBody } from "@heroui/react";
import Modal from "./ResponsiveModal";

interface FeedbackModalInterface {
  isOpen: boolean;
  onOpenChange: (open: boolean) => void;
}

const FeedbackModal: React.FC<FeedbackModalInterface> = ({ isOpen, onOpenChange }) => {
  return (
    <Modal size="xl" scrollBehavior="outside" isOpen={isOpen} onOpenChange={onOpenChange} backdrop="opaque">
      <ModalContent>
        {() => (
          <>
            <ModalHeader className="flex flex-row items-center">
              {/* Modal Header */}
            </ModalHeader>
            <ModalBody>
              <iframe
                src="https://tally.so/embed/wQk5Yg?alignLeft=1&hideTitle=1&transparentBackground=1"
                sandbox="allow-scripts allow-same-origin allow-forms"
                loading="lazy"
                width="100%"
                height="500"
                frameBorder="0"
                marginHeight={0}
                marginWidth={0}
                title="Feedback form"
                className="rounded-xl"
              ></iframe>
            </ModalBody>
          </>
        )}
      </ModalContent>
    </Modal>
  );
};

export default FeedbackModal;
