import { Autocomplete, AutocompleteItem } from "@heroui/react";
import { getFolders } from "../helpers/feedsData";
import { useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { FeedInterface } from "../interfaces";

interface FolderItem {
  label: string;
}

interface FolderFieldInterface {
  feed: FeedInterface;
}

export default function FolderField({ feed }: FolderFieldInterface) {
  const { t } = useTranslation('feeds');
  const defaultFolder = t('defaultFolder');
  const [availableFolders, setAvailableFolders] = useState<FolderItem[]>([]);

  if (!feed.folder) {
    feed.folder = defaultFolder;
  }

  useEffect(() => {
    const fetchFolders = async () => {
      const response = await getFolders(feed.account_id);
      const folders = Array.from(new Set([defaultFolder, ...response.filter(Boolean)])).map((folder) => ({ label: folder }));
      setAvailableFolders(folders);
    };

    fetchFolders();
  }, [defaultFolder, feed.account_id]);

  const updateFolder = (value: string) => {
    feed.folder = value || defaultFolder;
  };

  return (
    <Autocomplete
      autoFocus={!feed.id}
      menuTrigger="input"
      allowsCustomValue
      label={t('folder')}
      defaultItems={availableFolders}
      defaultInputValue={feed.folder || defaultFolder}
      onInputChange={updateFolder}
      onSelectionChange={(key) => {
        if (key) updateFolder(String(key));
      }}
    >
      {(item: FolderItem) => (
        <AutocompleteItem key={item.label}>
          {item.label}
        </AutocompleteItem>
      )}
    </Autocomplete>
  );
}
