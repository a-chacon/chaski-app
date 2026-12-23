import {
  Input,
  ModalContent,
  ModalHeader,
  ModalBody,
  Card,
  CardBody,
  Button,
  useDisclosure,
} from "@heroui/react";
import Modal from "./ResponsiveModal";
import { RiSearchLine, RiCloseLine, RiSearch2Line } from "@remixicon/react";
import { useEffect, useState } from "react";
import { fullTextSearch } from "../helpers/searchData";
import { SearchResultsInterface } from "../interfaces";
import { Link } from "@tanstack/react-router";
import { useAppContext } from "../AppContext";
import { useTranslation } from 'react-i18next';


interface SearchModalProps {
  size?: "sm" | "md" | "lg";
  iconSize?: number;
}

export default function SearchModal({ size = "sm", iconSize = 18 }: SearchModalProps) {
  const { t } = useTranslation('search');
  const { t: tTitlebar } = useTranslation('titlebar');
  const { currentAccount } = useAppContext();
  const { isOpen, onOpen, onOpenChange } = useDisclosure();
  const [value, setValue] = useState("");
  const [results, setResults] = useState<SearchResultsInterface>({
    feeds: [],
    entries: [],
  });

  useEffect(() => {
    setValue("");
    setResults({ feeds: [], entries: [] });
  }, [isOpen]);

  const handleInputChange = async (input: string) => {
    setValue(input);
    if (input.length >= 3) {
      if (!currentAccount?.id) {
        setResults({ feeds: [], entries: [] });
        return;
      }

      let result = await fullTextSearch(input, currentAccount.id);
      if (result) {
        setResults(result);
      }
    }
  };

  const entries = results.entries ?? [];

  return (
    <>
      <Button
        onPress={onOpen}
        variant="light"
        size={size}
        isIconOnly
        aria-label={tTitlebar('searchFeedsAndEntries')}
      >
        <RiSearchLine size={iconSize} />
      </Button>

      <Modal
        backdrop="opaque"
        isOpen={isOpen}
        onOpenChange={onOpenChange}
        radius="lg"
        hideCloseButton={true}
        scrollBehavior="inside"
        placement="center"
      >
        <ModalContent>
          {(onClose) => (
            <>
              <ModalHeader className="flex flex-col gap-1">
                <Input
                  startContent={<RiSearch2Line></RiSearch2Line>}
                  endContent={
                    <Button
                      onPress={onClose}
                      size="sm"
                      isIconOnly
                      color="primary"
                      variant="light"
                      aria-label="Like"
                    >
                      <RiCloseLine />
                    </Button>
                  }
                  value={value}
                  onValueChange={handleInputChange}
                  autoFocus
                  variant="underlined"
                />
              </ModalHeader>
              <ModalBody>
                {results.feeds.length === 0 && entries.length === 0 ? (
                  <p className="p-10 text-center">{t('noResults')}</p>
                ) : (
                  <>
                    <h2 className="font-semibold">{t('feeds')}</h2>
                    <ul>
                      {results.feeds.map((feed) => (
                        <li key={feed.id} className="py-2">
                          <Link
                            to="/feeds/$feedId"
                            params={{ feedId: feed.id!.toString() }}
                            onClick={() => {
                              onClose();
                            }}
                          >
                            <Card>
                              <CardBody>
                                <p className="line-clamp-1">
                                  {feed.title} -{" "}
                                  <span className="text-sm">
                                    {feed.description}
                                  </span>
                                </p>
                              </CardBody>
                            </Card>
                          </Link>
                        </li>
                      ))}
                    </ul>

                    <h2 className="font-semibold">{t('entries')}</h2>
                    <ul>
                      {entries.map((entry) => (
                        <li key={entry.id} className="py-2">
                          <Link
                            to="/entries/$entryId"
                            params={{ entryId: entry.id?.toString() || "" }}
                            onClick={() => {
                              onClose();
                            }}
                          >
                            <Card>
                              <CardBody>
                                <p className="line-clamp-1">{entry.title}</p>
                              </CardBody>
                            </Card>
                          </Link>
                        </li>
                      ))}
                    </ul>
                  </>
                )}
              </ModalBody>
            </>
          )}
        </ModalContent>
      </Modal>
    </>
  );
}
