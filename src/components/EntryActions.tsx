import {
  RiBookmarkLine,
  RiCheckLine,
  RiCheckDoubleLine,
  RiExternalLinkLine,
  RiBookmarkFill,
  RiCloseLine,
  RiEyeLine,
} from "@remixicon/react";
import { EntryInterface } from "../interfaces";
import { Tooltip, Button } from "@heroui/react";
import {
  updateEntryAsRead,
  updateEntryAsUnRead,
  updateEntryReadLater,
  updateEntryNotReadLater,
  updateEntryAsReadAndHide,
  updateEntry,
} from "../helpers/entriesData";
import { useRouter } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useTranslation } from "react-i18next";
import { sanitizeUrl } from "../helpers/sanitizeUrl";

interface EntryActionsProps {
  entry: EntryInterface;
  setEntry: (entry: EntryInterface) => void;
  className?: String;
  children?: React.ReactNode;
  backAfterAction?: boolean;
  buttonSize?: "sm" | "md";
  iconSize?: number;
}

const EntryActions: React.FC<EntryActionsProps> = ({
  entry,
  setEntry,
  className,
  children,
  backAfterAction = false,
  buttonSize = "sm",
  iconSize = 24,
}) => {
  const { history } = useRouter();
  const { t } = useTranslation("entries");

  const [readLater, setReadLater] = useState(entry.read_later);
  const [read, setRead] = useState(entry.read);

  useEffect(() => {
    setReadLater(entry.read_later);
    setRead(entry.read);
  }, [entry]);

  const handleHideEntry = async (entry: EntryInterface) => {
    try {
      const updatedEntry = await updateEntryAsReadAndHide(entry);

      if (updatedEntry) {
        setEntry({
          ...entry,
          ...updatedEntry,
        });
      }
    } catch (error) {
      console.error("Failed to update entry:", error);
    }
  };

  const handleUnhideEntry = async (entry: EntryInterface) => {
    try {
      const updatedEntry = await updateEntry({
        ...entry,
        hide: 0,
      });

      if (updatedEntry) {
        setEntry({
          ...entry,
          ...updatedEntry,
        });
      }
    } catch (error) {
      console.error("Failed to update entry:", error);
    }
  };

  const handleOpenInBrowser = async (entry: EntryInterface) => {
    try {
      const updatedEntry = await updateEntryAsRead(entry);
      if (updatedEntry) {
        setEntry({
          ...entry,
          ...updatedEntry,
        });
      }
    } catch (error) {
      console.error("Failed to mark entry as read before opening browser:", error);
    }

    try {
      await openUrl(sanitizeUrl(entry.link));
    } catch (error) {
      console.error("Failed to open link in browser:", error);
    }
  };

  const handleMarkAsRead = async (entry: EntryInterface) => {
    try {
      const updatedEntry = await updateEntryAsRead(entry);
      if (updatedEntry) {
        setEntry({
          ...entry,
          ...updatedEntry,
        });
      }
    } catch (error) {
      console.error("Failed to update entry:", error);
    }
  };

  const handleMarkAsUnread = async (entry: EntryInterface) => {
    try {
      const updatedEntry = await updateEntryAsUnRead(entry);
      if (updatedEntry) {
        setEntry({
          ...entry,
          ...updatedEntry,
        });
      }

      if (backAfterAction) {
        history.go(-1);
      }
    } catch (error) {
      console.error("Failed to update entry:", error);
    }
  };

  const handleMarkReadLater = async (entry: EntryInterface) => {
    try {
      const updatedEntry = await updateEntryReadLater(entry);
      if (updatedEntry) {
        setEntry({
          ...entry,
          ...updatedEntry,
        });
      }

      if (backAfterAction) {
        history.go(-1);
      }
    } catch (error) {
      console.error("Failed to update entry:", error);
    }
  };

  const handleUnMarkReadLater = async (entry: EntryInterface) => {
    try {
      const updatedEntry = await updateEntryNotReadLater(entry);
      if (updatedEntry) {
        setEntry({
          ...entry,
          ...updatedEntry,
        });
      }
    } catch (error) {
      console.error("Failed to update entry:", error);
    }
  };

  const showOptionalOptions = () => {
    if (entry.hide) {
      return (
        <Tooltip content={t("unhide")}>
          <Button
            color="default"
            variant="light"
            isIconOnly
            size={buttonSize}
            aria-label={t("unhide")}
            onPress={() => handleUnhideEntry(entry)}
          >
            <RiEyeLine size={iconSize} />
          </Button>
        </Tooltip>
      );
    }

    return (
      <Tooltip content={t("hide")}>
        <Button
          color="default"
          variant="light"
          isIconOnly
          size={buttonSize}
          aria-label={t("hide")}
          onPress={() => handleHideEntry(entry)}
        >
          <RiCloseLine size={iconSize} />
        </Button>
      </Tooltip>
    );
  };

  return (
    <div className={"flex items-center gap-1 " + className}>
      {children}

      {!readLater ? (
        <Tooltip content={t("markForReadLater")}>
          <Button
            color="default"
            variant="light"
            isIconOnly
            size={buttonSize}
            aria-label={t("markForReadLater")}
            onPress={() => handleMarkReadLater(entry)}
          >
            <RiBookmarkLine size={iconSize} />
          </Button>
        </Tooltip>
      ) : (
        <Tooltip content={t("unmarkReadLater")}>
          <Button
            color="default"
            variant="light"
            isIconOnly
            size={buttonSize}
            aria-label={t("unmarkReadLater")}
            onPress={() => handleUnMarkReadLater(entry)}
          >
            <RiBookmarkFill size={iconSize} />
          </Button>
        </Tooltip>
      )}

      {read ? (
        <Tooltip content={t("markAsUnread")}>
          <Button
            color="default"
            variant="light"
            isIconOnly
            size={buttonSize}
            aria-label={t("markAsUnread")}
            onPress={() => handleMarkAsUnread(entry)}
          >
            <RiCheckDoubleLine size={iconSize} />
          </Button>
        </Tooltip>
      ) : (
        <Tooltip content={t("markAsRead")}>
          <Button
            color="default"
            variant="light"
            isIconOnly
            size={buttonSize}
            aria-label={t("markAsRead")}
            onPress={() => handleMarkAsRead(entry)}
          >
            <RiCheckLine size={iconSize} />
          </Button>
        </Tooltip>
      )}

      {showOptionalOptions()}

      <Tooltip content={t("visitWebsite", { link: entry.link })} className="w-80">
        <Button
          color="default"
          variant="light"
          isIconOnly
          size={buttonSize}
          onPress={() => handleOpenInBrowser(entry)}
          aria-label="Open entry in browser"
        >
          <RiExternalLinkLine size={iconSize} />
        </Button>
      </Tooltip>
    </div>
  );
};

export default EntryActions;
