import { createFileRoute, useRouter, Link } from "@tanstack/react-router";
import MainSectionLayout from "../components/layout/MainSectionLayout";
import { useEffect, useState } from "react";
import { EntryInterface } from "../interfaces";
import { createElement } from "react";
import parse, { Element, domToReact, attributesToProps, HTMLReactParserOptions } from "html-react-parser";
import { openUrl } from "@tauri-apps/plugin-opener";
import EntryActions from "../components/EntryActions";
import ThumbnailOrMedia from "../components/ThumbnailOrMedia";
import EntryShare from "../components/EntryShare";
import EntryFontSettings from "../components/EntryFontSettings";
import { usePullActions } from "../hooks/usePullActions";
import { RiArrowDownLine, RiArrowUpLine, RiArrowLeftLine, RiDownloadCloud2Line } from "@remixicon/react";
import { Button, Spinner, Tooltip } from "@heroui/react";
import { getEntry, scrapeEntry, updateEntryAsRead } from "../helpers/entriesData";
import { useAppContext } from "../AppContext";
import { useEntries } from "../IndexEntriesContext";
import { useTranslation } from 'react-i18next';
import { sanitizeUrl, resolveUrl, resolveSrcSet, externalPageUrl } from "../helpers/sanitizeUrl";
import ErrorBoundary, { ErrorMessage } from "../components/ErrorBoundary";

const MEDIA_TAGS = new Set(["img", "source", "video", "audio"]);
const VOID_TAGS = new Set(["img", "source", "area"]);
// Their clicks open in the browser
const LINK_TAGS = new Set(["a", "area"]);
// Not needed to read an article
const BLOCKED_TAGS = new Set(["script", "embed", "frame", "base", "meta", "link", "style"]);
// These open an element above the whole app, where the article wrapper cannot contain it
const BLOCKED_ATTRIBS = new Set(["popover", "commandfor"]);
// What an embedded page may be allowed to use, if the article asks for it
const FRAME_FEATURES = new Set(["autoplay", "encrypted-media", "picture-in-picture", "fullscreen"]);

/** Keeps only the names, so that each feature is limited to the page in `src`. */
const filterFrameFeatures = (allow = "") =>
  allow
    .split(";")
    .map((feature) => feature.trim().split(/\s+/)[0].toLowerCase())
    .filter((name) => FRAME_FEATURES.has(name))
    .join("; ") || undefined;

const isInMath = (node: Element): boolean =>
  node.name === "math" || (node.parent instanceof Element && isInMath(node.parent));

// Their page has no more text than the feed, so it isn't downloaded again on every visit
const completeEntries = new Set<number>();

const withStateOf = (entry: EntryInterface, { read, read_later, hide }: EntryInterface) => ({
  ...entry,
  read,
  read_later,
  hide,
});

export const Route = createFileRoute("/entries/$entryId")({
  // Load before rendering: the router restores the scroll position on the first render
  loader: async ({ params }) => {
    const entry = await getEntry(parseInt(params.entryId));
    if (entry) updateEntryAsRead(entry);
    return entry;
  },
  gcTime: 0,
  // A download that ends after moving to another entry must not change that one
  remountDeps: ({ params }) => params,
  component: Entry,
  pendingComponent: LoadingEntry,
  errorComponent: ({ error }) => (
    <MainSectionLayout>
      <ErrorMessage error={error} />
    </MainSectionLayout>
  ),
});

function LoadingEntry() {
  const { t } = useTranslation('entries');

  return (
    <MainSectionLayout>
      <div className="h-full w-full flex items-center justify-center gap-2 text-sm opacity-80">
        <Spinner size="sm" color="default" />
        {t('loadingEntry')}
      </div>
    </MainSectionLayout>
  );
}

function Entry() {
  const { t } = useTranslation(['entries', 'common']);
  const [entry, setEntry] = useState<EntryInterface | undefined>(Route.useLoaderData());
  const [isScrapingEntry, setIsScrapingEntry] = useState(false);
  const [scrapeFailed, setScrapeFailed] = useState(false);
  const [pendingEntry, setPendingEntry] = useState<EntryInterface>();
  const { currentTheme, isMobile } = useAppContext();
  const { setEntries } = useEntries();
  const buttonSize = isMobile ? "md" : "sm";
  const iconSize = isMobile ? 22 : 18;

  // The list keeps its own copy of each entry, which is shown again when going back
  const updateList = ({ id, read, read_later, hide }: EntryInterface) => {
    setEntries((entries) =>
      entries.map((e) => (e.id === id ? { ...e, read, read_later, hide } : e))
    );
  };

  // Opening an article marks it as read
  useEffect(() => {
    if (entry) updateList(entry);
  }, []);

  useEffect(() => {
    if (entry?.feed?.fetch_full_content && !entry.full_content_at && !completeEntries.has(entry.id!)) {
      fetchFullEntry(entry, true);
    }
  }, []);

  const fetchFullEntry = async (current: EntryInterface, automatic = false) => {
    setIsScrapingEntry(true);
    setScrapeFailed(false);
    const scraped = await scrapeEntry(current.id!);
    setIsScrapingEntry(false);

    const isReading = (document.getElementById("mainDiv")?.scrollTop ?? 0) > 0;
    if (!scraped || scraped.full_content_at === current.full_content_at) {
      const hasText = current.content || current.description;
      if (scraped && hasText) completeEntries.add(current.id!);
      setScrapeFailed(!automatic || !scraped || !hasText);
    } else if (automatic && current.content && isReading) {
      // Replacing the text now would move it under the reader
      setPendingEntry(scraped);
    } else {
      setEntry(scraped);
    }
  };

  const handleScrapeEntry = () => {
    if (entry) fetchFullEntry(entry);
  };

  // The answer may bring the downloaded text, which must not replace the one being read
  const updateState = (updated: EntryInterface) => {
    setEntry((current) => (current?.content ? withStateOf(current, updated) : { ...current, ...updated }));
    updateList(updated);
  };

  const { history } = useRouter();


  const pull = usePullActions({
    scrollerId: "mainDiv",
    disabled: !isMobile,
    onPullDown: handleScrapeEntry,
    // Placeholder action: customize as needed (e.g. next entry)
    onPullUp: () => history.back(),
  });

  useEffect(() => {
    if (pull.up > 0) {
      const el = document.getElementById("mainDiv");
      if (el) el.scrollTop = el.scrollHeight;
    }
  }, [pull.up]);



  const baseUrl = entry?.link || entry?.feed?.link;

  const parseOptions: HTMLReactParserOptions = {
    replace(node) {
      if (node instanceof Element) {
        if (BLOCKED_TAGS.has(node.name)) return <></>;
        // Any MathML element can be a link, and SVG can animate the address of one
        const { attributeName, attributename = attributeName } = node.attribs;
        if (/href/i.test(attributename)) return <></>;
        const keepsHref = LINK_TAGS.has(node.name) || (node.name === "image" && !isInMath(node));
        for (const [name, value] of Object.entries(node.attribs)) {
          // React ignores handlers, except on custom elements and elements with an `is` attribute
          const isHandler = /^on/i.test(name);
          const isOutsideLink = /href$/i.test(name) && !keepsHref && !value.startsWith("#");
          if (isHandler || isOutsideLink || BLOCKED_ATTRIBS.has(name)) delete node.attribs[name];
        }
      }
      if (node instanceof Element && node.name === "h1") {
        return <></>;
      }
      // Only the fallback content of an object
      if (node instanceof Element && node.name === "object") {
        return <>{domToReact(node.children as Parameters<typeof domToReact>[0], parseOptions)}</>;
      }
      // Embedded web pages, such as videos
      if (node instanceof Element && node.name === "iframe") {
        const src = externalPageUrl(resolveUrl(node.attribs.src, baseUrl));
        if (!src) return <></>;
        const { width, height, title, style, loading, referrerpolicy } = node.attribs;
        return (
          <iframe
            {...attributesToProps({ width, height, title, style, loading, referrerpolicy })}
            src={src}
            allow={filterFrameFeatures(node.attribs.allow)}
            allowFullScreen
            sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-presentation"
          />
        );
      }
      if (node instanceof Element && MEDIA_TAGS.has(node.name)) {
        const props: Record<string, unknown> = attributesToProps(node.attribs);
        if (props.src) props.src = resolveUrl(props.src as string, baseUrl);
        if (props.poster) props.poster = resolveUrl(props.poster as string, baseUrl);
        if (props.srcSet) props.srcSet = resolveSrcSet(props.srcSet as string, baseUrl);
        const children = VOID_TAGS.has(node.name)
          ? undefined
          : domToReact(node.children as Parameters<typeof domToReact>[0], parseOptions);
        return createElement(node.name, props, children);
      }
      if (node instanceof Element && LINK_TAGS.has(node.name)) {
        const { href, target: _target, rel: _rel, ...attribs } = node.attribs;
        const rest = attributesToProps(attribs);
        // In-page anchors stay as they are
        if (href?.startsWith("#")) return undefined;
        const cleanHref = href ? sanitizeUrl(resolveUrl(href, baseUrl)!) : undefined;
        const Link = node.name as "a" | "area";
        return (
          <Link
            {...rest}
            href={cleanHref}
            target="_blank"
            rel="noopener noreferrer"
            onClick={(e) => {
              e.preventDefault();
              e.stopPropagation();
              if (cleanHref) openUrl(cleanHref).catch(console.error);
            }}
          >
            {VOID_TAGS.has(node.name)
              ? undefined
              : domToReact(node.children as Parameters<typeof domToReact>[0], parseOptions)}
          </Link>
        );
      }
    },
  };

  // Feeds without content use their description as content: show it only once
  const isDescriptionContent =
    entry?.content?.replace(/<[^>]*>|＜[^＞]*＞/g, "") === entry?.description;

  const isDarkTheme = (theme: string) => theme.endsWith('-dark');

  return (
    entry && (
      <MainSectionLayout>
        <div className="flex flex-col md:p-4 mx-auto max-w-(--content-width) w-full min-w-0">
          <div className="flex justify-between bg-primary-100 border-primary-500 md:border sticky top-0 md:top-3 z-10 p-1.5 md:rounded-xl shadow-md md:shadow-xl [&_button[data-hover=true]]:bg-primary-200! [&_button[data-hover=true]]:text-primary-600!">
            <div className="flex flex-row">
              <EntryActions
                entry={entry}
                setEntry={updateState}
                backAfterAction={true}
                buttonSize={buttonSize}
                iconSize={iconSize}
              >
                <Button
                  color="default"
                  variant="light"
                  isIconOnly
                  size={buttonSize}
                  aria-label={t('common:back')}
                  onPress={() => history.back()}
                >
                  <RiArrowLeftLine size={iconSize} />
                </Button>
              </EntryActions>
            </div>
            <div className="flex items-center gap-1">
              <Tooltip content={t('fetchFullContent')}>
                <Button
                  color="default"
                  variant="light"
                  isIconOnly
                  size={buttonSize}
                  aria-label={t('fetchFullContent')}
                  isLoading={isScrapingEntry}
                  onPress={handleScrapeEntry}
                >
                  {!isScrapingEntry && <RiDownloadCloud2Line size={iconSize} />}
                </Button>
              </Tooltip>
              <EntryFontSettings buttonSize={buttonSize} iconSize={iconSize} />
              <EntryShare entry={entry} buttonSize={buttonSize} iconSize={iconSize} />
            </div>
          </div>
          <div className="px-4 md:px-0">
            <div>
              <div
                className="flex md:hidden items-center justify-center gap-2 text-sm overflow-hidden"
                style={{ height: pull.down, transition: pull.down ? "none" : "height 0.2s" }}
              >
                {pull.down >= pull.threshold ? (
                  <span className="flex items-center gap-2 text-primary">
                    <RiDownloadCloud2Line size={16} />
                    {t("releaseToFetchContent")}
                  </span>
                ) : pull.down > 20 ? (
                  <span className="flex items-center gap-2 text-foreground-500">
                    <RiArrowDownLine size={16} />
                    {t("pullDownToFetchContent")}
                  </span>
                ) : null}
              </div>
              <div className="flex flex-col justify-between w-full">
                <Link
                  to="/feeds/$feedId"
                  params={{ feedId: entry.feed!.id!.toString() }}
                  className="flex gap-2 items-center pt-6"
                >
                  <img
                    alt={entry.feed?.title}
                    className="h-5 w-5 object-cover"
                    src={entry.feed?.icon}
                  />
                  <span className="text-sm line-clamp-1">
                    {entry.feed?.title}
                  </span>
                </Link>
                <div className="flex flex-col py-6">
                  <h1 className="text-xl md:text-3xl font-semibold">
                    {entry.title}
                  </h1>
                </div>

                <ThumbnailOrMedia
                  entry={entry}
                />

              </div>


              {/* `contain-paint` keeps fixed and absolute elements of the article inside of it */}
              <div className={`prose md:prose-lg max-w-none text-foreground prose-a:text-foreground mx-auto w-full min-w-0 overflow-hidden contain-paint [&_pre]:overflow-x-auto [&_table]:block [&_table]:overflow-x-auto [&_img]:max-w-full [&_iframe]:max-w-full ${isDarkTheme(currentTheme) ? 'prose-invert' : ''}`}>
                <ErrorBoundary resetKey={`${entry.id}-${entry.content}`} title={t('common:errorContentTitle')}>
                  {!isDescriptionContent && (
                    <>
                      <p className="py-6 line-clamp-3">
                        {parse(entry.description || "", parseOptions)}
                      </p>
                      <hr />
                    </>
                  )}
                  {parse(entry.content || "", parseOptions)}
                </ErrorBoundary>
              </div>
              {pendingEntry && !entry.full_content_at && (
                <Button variant="flat" size="sm" className="self-center my-6" onPress={() => setEntry(withStateOf(pendingEntry, entry))}>
                  {t('showFullContent')}
                </Button>
              )}
              {scrapeFailed && (
                <p className="py-6 text-sm text-center text-foreground-500">
                  {t('fullContentFailed')}{" "}
                  <button className="underline cursor-pointer" onClick={() => openUrl(sanitizeUrl(entry.link)).catch(console.error)}>
                    {t('openWebsite')}
                  </button>
                </p>
              )}
              <div
                className="flex md:hidden items-center justify-center gap-2 text-sm overflow-hidden"
                style={{ height: pull.up, transition: pull.up ? "none" : "height 0.2s" }}
              >
                {pull.up > 20 && (
                  <span className={`flex items-center gap-2 ${pull.up >= pull.threshold ? "text-primary" : "text-foreground-500"}`}>
                    <RiArrowUpLine size={16} />
                    {pull.up >= pull.threshold
                      ? t("releaseToGoBack", { defaultValue: "Release to go back" })
                      : t("pullUpToGoBack", { defaultValue: "Pull up to go back" })}
                  </span>
                )}
              </div>
            </div>
          </div>
        </div>
      </MainSectionLayout>
    )
  );
}

export default Entry;
