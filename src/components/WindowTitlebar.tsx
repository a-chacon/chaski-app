import React, { useState, useEffect } from "react";
import {
  Button,
  ModalBody,
  ModalContent,
  ModalFooter,
  ModalHeader,
  Popover,
  PopoverContent,
  PopoverTrigger,
  Tooltip,
  useDisclosure,
} from "@heroui/react";
import Modal from "./ResponsiveModal";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { RiHome2Line, RiAddLine, RiCheckLine, RiCloseLine, RiEditLine, RiSidebarFoldLine, RiSidebarUnfoldLine, RiUserLine, RiSquareLine, RiSubtractLine } from "@remixicon/react";
import { useEntries } from '../IndexEntriesContext'
import { useNavigate } from "@tanstack/react-router";
import { useAppContext } from "../AppContext";
import NewAccountModal from "./NewAccountModal";
import { AccountInterface } from "../interfaces";
import { deleteAccount } from "../helpers/accountsData";
import SearchButton from "./SearchButton";


import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import EditAccountModal from "./EditAccountModal";
import { useNotification } from "../NotificationContext";

import { closeWindow, quitOnCloseRequest } from "../helpers/closeBehavior";
import { isMacOS } from "../helpers/platform";

const appWindow = getCurrentWindow();

const WindowTitlebar: React.FC = () => {
  const newAccountModal = useDisclosure();
  const deleteModal = useDisclosure();
  const editAccountModal = useDisclosure();
  const [accountToDelete, setAccountToDelete] = useState<AccountInterface | null>(null);
  const [accountToEdit, setAccountToEdit] = useState<AccountInterface | null>(null);
  const { t } = useTranslation(["titlebar", "common"]);
  const { addNotification } = useNotification();
  const { dropCache } = useEntries();
  const navigate = useNavigate();

  const {
    accounts,
    setAccounts,
    currentAccount,
    setCurrentAccount,
    sideBarOpen,
    setSideBarOpen,
    isMobile,
  } = useAppContext();

  // The traffic lights are hidden in full screen, so the toolbar doesn't need to leave room for them.
  const [isFullscreen, setIsFullscreen] = useState(false);

  useEffect(() => {
    if (!isMacOS) return;
    const sync = () => appWindow.isFullscreen().then(setIsFullscreen);
    sync();
    const unlisten = [appWindow.onResized(sync), quitOnCloseRequest()];
    return () => {
      unlisten.forEach((u) => u.then((f) => f()));
    };
  }, []);

  const openEditModal = (account: AccountInterface) => {
    setAccountToEdit(account);
    editAccountModal.onOpen();
  };

  const handleAccountUpdated = (updated: AccountInterface) => {
    setAccounts((prev) => prev.map((a) => (a.id === updated.id ? updated : a)));
    if (currentAccount?.id === updated.id) {
      setCurrentAccount(updated);
    }
  };

  useEffect(() => {
    const unlisten = listen<{ accountId: number; accountName: string; error: string }>(
      "account://sync-error",
      (event) => {
        addNotification(
          t("titlebar:syncError"),
          t("titlebar:syncErrorBody", { name: event.payload.accountName, error: event.payload.error }),
          "danger",
          10000
        );
      }
    );
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  const openDeleteModal = (account: AccountInterface) => {
    setAccountToDelete(account);
    deleteModal.onOpen();
  };

  const handleDeleteAccount = async () => {
    if (!accountToDelete?.id) {
      return;
    }

    await deleteAccount(accountToDelete.id);

    setAccounts((prevAccounts) => prevAccounts.filter((account) => account.id !== accountToDelete.id));

    if (currentAccount?.id === accountToDelete.id) {
      setCurrentAccount(null);
    }

    deleteModal.onClose();
    setAccountToDelete(null);
  };

  const handleHomeRedirect = () => {
    dropCache();
    navigate({ to: '/' });
  }

  const handleSelectAccount = async (account: AccountInterface) => {
    if (currentAccount?.id === account.id) {
      return;
    }

    setCurrentAccount(account);
    // Drop the cache only after leaving the old page, otherwise it refetches
    // its own entries (and re-caches them on unmount).
    await navigate({ to: '/' });
    dropCache();
  }

  return (
    <div className={`border-b border-default-200/70 bg-background/90 backdrop-blur px-1.5 flex items-center select-none gap-1 ${isMobile ? "h-14 px-3" : "h-10"} ${isMacOS && !isFullscreen ? "pl-20" : ""}`}>
      <div className={`flex items-center ${isMobile ? "w-full justify-between" : ""} text-primary-500`}>
        <Tooltip content={sideBarOpen ? t("titlebar:collapseSidebar") : t("titlebar:expandSidebar")} delay={300}>
          <Button
            color="default"
            variant="light"
            isIconOnly
            size={isMobile ? "md" : "sm"}
            aria-label={sideBarOpen ? t("titlebar:collapseSidebar") : t("titlebar:expandSidebar")}
            onPress={() => setSideBarOpen((prev) => !prev)}
          >
            {sideBarOpen ? <RiSidebarFoldLine size={isMobile ? 22 : 18} /> : <RiSidebarUnfoldLine size={isMobile ? 22 : 18} />}
          </Button>
        </Tooltip>
        <Tooltip content={t("titlebar:home")} delay={300}>
          <Button
            color="default"
            variant="light"
            isIconOnly
            size={isMobile ? "md" : "sm"}
            aria-label={t("titlebar:home")}
            onPress={handleHomeRedirect}
          >
            <RiHome2Line size={isMobile ? 22 : 18} />
          </Button>
        </Tooltip>
        <Tooltip content={t("titlebar:searchFeedsAndEntries")} delay={300}>
          <div>
            <SearchButton size={isMobile ? "md" : "sm"} iconSize={isMobile ? 22 : 18} />
          </div>
        </Tooltip>


        <Popover placement="bottom-end">
          <PopoverTrigger>
            <Button
              variant="light"
              size={isMobile ? "md" : "sm"}
              aria-label="Accounts"
              isIconOnly={isMobile}
            >
              <RiUserLine size={isMobile ? 22 : 18} />
              {!isMobile && (
                <Tooltip content={currentAccount ? t("titlebar:currentAccount", { name: currentAccount.name }) : t("titlebar:noAccountSelected")} delay={300}>
                  <span className="text-xs text-foreground-500 max-w-40 truncate px-1">{currentAccount?.name || t("titlebar:noAccount")}</span>
                </Tooltip>
              )}
            </Button>
          </PopoverTrigger>
          <PopoverContent>
            <div className={`py-2 ${isMobile ? "w-[calc(100vw-2rem)] max-w-sm" : "w-64"}`}>
              <div className="px-2 pb-2 border-b border-default-200">
                <Button size={isMobile ? "md" : "sm"} variant="flat" color="primary" className="w-full" onPress={newAccountModal.onOpen}>
                  <RiAddLine size={16} />
                  {t("titlebar:addAccount")}
                </Button>
              </div>

              <div className={`overflow-auto py-1 ${isMobile ? "max-h-[60dvh]" : "max-h-60"}`}>
                {accounts.map((account) => (
                  <div
                    key={account.id}
                    className={`px-2 flex items-center justify-between gap-2 hover:bg-default-100 rounded-md ${isMobile ? "py-2" : "py-1"}`}
                  >
                    <button
                      type="button"
                      className={`flex items-center gap-2 text-left flex-1 min-w-0 ${isMobile ? "text-base min-h-11" : "text-sm"}`}
                      onClick={() => handleSelectAccount(account)}
                    >
                      {currentAccount?.id === account.id ? (
                        <RiCheckLine size={16} className="text-success shrink-0" />
                      ) : (
                        <span className="w-4 shrink-0" />
                      )}
                      <span className="truncate">{account.name}</span>
                    </button>

                    <div className="flex items-center gap-0.5 shrink-0">
                      {account.kind === "greaderapi" && (
                        <>
                          <Tooltip content={t("titlebar:editAccount")} delay={300}>
                            <Button
                              size={isMobile ? "md" : "sm"}
                              variant="light"
                              color="default"
                              isIconOnly
                              onPress={() => openEditModal(account)}
                            >
                              <RiEditLine size={16} />
                            </Button>
                          </Tooltip>
                        </>
                      )}
                      <Tooltip content={t("titlebar:deleteAccount")} delay={300}>
                        <Button
                          size={isMobile ? "md" : "sm"}
                          variant="light"
                          color="danger"
                          isIconOnly
                          onPress={() => openDeleteModal(account)}
                        >
                          <RiCloseLine size={16} />
                        </Button>
                      </Tooltip>
                    </div>
                  </div>
                ))}

                {accounts.length === 0 && (
                  <p className="px-3 py-2 text-sm text-foreground-500">{t("titlebar:noAccountsYet")}</p>
                )}
              </div>
            </div>
          </PopoverContent>
        </Popover>
      </div>

      {!isMobile && (
        <div
          data-tauri-drag-region
          className="flex-1 h-full min-w-0"
        />
      )}

      <div className="flex items-center gap-1 text-primary-500">
        {!isMobile && !isMacOS && (
          <>
            <Button
              color="default"
              variant="light"
              isIconOnly
              size="sm"
              onPress={() => appWindow.minimize()}
            >
              <RiSubtractLine size={16} />
            </Button>
            <Button
              color="default"
              variant="light"
              isIconOnly
              size="sm"
              onPress={() => appWindow.toggleMaximize()}
            >
              <RiSquareLine size={16} />
            </Button>
            <Button
              color="default"
              variant="light"
              isIconOnly
              size="sm"
              onPress={() => closeWindow()}
            >
              <RiCloseLine size={16} />
            </Button>
          </>
        )}
      </div>

      <NewAccountModal
        isOpen={newAccountModal.isOpen}
        onOpen={newAccountModal.onOpen}
        onClose={newAccountModal.onClose}
        onOpenChange={newAccountModal.onOpenChange}
      />

      {accountToEdit && accountToEdit.kind === "greaderapi" && (
        <EditAccountModal
          account={accountToEdit}
          isOpen={editAccountModal.isOpen}
          onOpenChange={editAccountModal.onOpenChange}
          onUpdate={handleAccountUpdated}
        />
      )}

      <Modal isOpen={deleteModal.isOpen} onOpenChange={deleteModal.onOpenChange} backdrop="blur">
        <ModalContent>
          {(onClose) => (
            <>
              <ModalHeader>{t("titlebar:deleteAccount")}</ModalHeader>
              <ModalBody>
                <p>{t("titlebar:deleteAccountConfirm", { name: accountToDelete?.name })}</p>
                <p className="text-danger">{t("titlebar:thisActionCannotBeUndone")}</p>
              </ModalBody>
              <ModalFooter>
                <Button variant="light" onPress={onClose}>{t("common:cancel")}</Button>
                <Button color="danger" onPress={handleDeleteAccount}>{t("common:delete")}</Button>
              </ModalFooter>
            </>
          )}
        </ModalContent>
      </Modal>
    </div>
  );
};

export default WindowTitlebar;
