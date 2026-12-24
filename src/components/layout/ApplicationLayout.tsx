import React, { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useTranslation } from 'react-i18next';
import { useRouter } from "@tanstack/react-router";
import i18n from "../../i18n";
import { listen } from "@tauri-apps/api/event";
import SideBar from "../SideBar";
import { AppContext } from "../../AppContext";
import { AccountInterface, ConfigurationInterface } from "../../interfaces";
import { load } from '@tauri-apps/plugin-store';
import FeedbackModal from "../FeedbackModal";
import WindowTitlebar from "../WindowTitlebar";
import WindowResizeHandles from "../WindowResizeHandles";
import { indexAccounts } from "../../helpers/accountsData";
import { useDisclosure } from "@heroui/react";
import {
  indexConfigurations,
  updateConfiguration,
} from "../../helpers/configurationsData";
import { NotificationProvider, useNotification } from "../../NotificationContext";
import { Alert, Button } from "@heroui/react";
import updater from "../../helpers/updater";
import { KeyboardProvider } from "../../keyboard/KeyboardProvider";
import { type as osType } from "@tauri-apps/plugin-os";
import { useSwipeNavigation } from "../../hooks/useSwipeNavigation";
import { fonts } from "../../helpers/fonts";
import { useEntries } from "../../IndexEntriesContext";

interface ApplicationProps {
  children: React.ReactNode;
}

type ThemeMode = "system" | "light" | "dark";
const DEFAULT_THEME_COLOR = "orange";

const OPML_IMPORT_PROGRESS_EVENT = "opml://import-progress";
const NOTIFICATION_OPEN_ROUTE_EVENT = "notification://open-route";

interface OpmlImportProgressPayload {
  status?: "started" | "progress" | "finished" | "error";
  message?: string;
  detected?: number;
  processed?: number;
  added?: number;
  errors?: number;
  currentUrl?: string | null;
}

const UpdaterBootstrap: React.FC<{ isMobilePlatform: boolean }> = ({ isMobilePlatform }) => {
  const { addNotification } = useNotification();

  useEffect(() => {
    if (isMobilePlatform) return;
    updater(addNotification);
  }, [addNotification, isMobilePlatform]);

  return null;
};

const ApplicationLayout: React.FC<ApplicationProps> = ({ children }) => {
  const { t } = useTranslation(['alerts', 'common']);
  useSwipeNavigation();
  const router = useRouter();
  const { dropCache } = useEntries();
  const [sideBarOpen, setSideBarOpen] = useState(true);
  const [isSidebarHoverVisible, setIsSidebarHoverVisible] = useState(false);
  const [entriesLayout, setEntriesLayout] = useState<string>("list");
  const [entriesOrder, setEntriesOrder] = useState<"desc" | "asc">("desc");
  const [showReadEntries, setShowReadEntries] = useState<boolean>(true);
  const [showHiddenEntries, setShowHiddenEntries] = useState<boolean>(false);
  const [themeColor, setThemeColor] = useState<string>(DEFAULT_THEME_COLOR);
  const [themeMode, setThemeMode] = useState<ThemeMode>("system");
  const [systemDark, setSystemDark] = useState<boolean>(
    () => window.matchMedia('(prefers-color-scheme: dark)').matches,
  );
  const appliedThemeRef = useRef<string | null>(null);
  const resolvedMode = themeMode === "system" ? (systemDark ? "dark" : "light") : themeMode;
  const currentTheme = `${themeColor}-${resolvedMode}`;
  const [isMobile, setIsMobile] = useState(false);
  const [configurations, setConfigurations] = useState<
    ConfigurationInterface[]
  >([]);
  const [accounts, setAccounts] = useState<
    AccountInterface[]>([]);
  const [currentAccount, setCurrentAccount] = useState<AccountInterface | null>(null);
  const [persistedCurrentAccountId, setPersistedCurrentAccountId] = useState<number | null>(null);
  const [persistedAccountIdLoaded, setPersistedAccountIdLoaded] = useState<boolean>(false);
  const [currentFont, setCurrentFont] = useState<string>("font-opensans");
  const [currentFontSize, setCurrentFontSize] = useState<number>(16);
  const [currentFontSpace, setCurrentFontSpace] = useState<number>(0);
  const [contentWidth, setContentWidth] = useState<number>(768);
  const [currentMarkAsReadOnHover, setCurrentMarkAsReadOnHover] = useState<boolean>(false);
  const [currentLanguage, setCurrentLanguage] = useState<string>("en");
  const [showFeedbackAlert, setShowFeedbackAlert] = useState<boolean>(false);
  const [showOpmlImportAlert, setShowOpmlImportAlert] = useState<boolean>(false);
  const [isOpmlImportRunning, setIsOpmlImportRunning] = useState<boolean>(false);
  const [opmlImportProgress, setOpmlImportProgress] = useState<{
    message: string;
    detected: number;
    processed: number;
    added: number;
    errors: number;
  }>({
    message: "",
    detected: 0,
    processed: 0,
    added: 0,
    errors: 0,
  });
  const feedbackModalState = useDisclosure();
  const isTauriApp = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

  const handleSetCurrentFont = (font: string) => {
    if (font === "") {
      return;
    }

    let configuration = configurations.find((x) => x.name === "APP_FONT");
    if (configuration && configuration.value !== font) {
      configuration.value = font;
      updateConfiguration(configuration);
    }

    setCurrentFont(font);

    const body = document.body;
    body.classList.remove(...fonts.map((f) => f.key));
    body.classList.add(font);
  };

  const handleSetMarkAsReadOnHover = (mark_as_read_on_hover: boolean) => {
    let configuration = configurations.find((x) => x.name === "MARK_AS_READ_ON_HOVER");
    if (configuration && configuration.value !== mark_as_read_on_hover.toString()) {
      configuration.value = mark_as_read_on_hover.toString();
      updateConfiguration(configuration);
    }

    setCurrentMarkAsReadOnHover(mark_as_read_on_hover);
  };

  const handleSetCurrentFontSize = (font_size: number) => {
    let configuration = configurations.find((x) => x.name === "APP_FONT_SIZE");
    if (configuration && configuration.value !== font_size.toString()) {
      configuration.value = font_size.toString();
      updateConfiguration(configuration);
    }

    setCurrentFontSize(font_size);
    const root = document.documentElement;
    root.style.setProperty('--font-size-base', font_size.toString() + "px");
  };

  const handleSetCurrentFontSpace = (font_space: number) => {
    let configuration = configurations.find((x) => x.name === "APP_FONT_SPACE");
    if (configuration && configuration.value !== font_space.toString()) {
      configuration.value = font_space.toString();
      updateConfiguration(configuration);
    }

    setCurrentFontSpace(font_space);
    const root = document.documentElement;
    root.style.setProperty('--letter-spacing', font_space.toString() + "em");
  };

  const isMobilePlatform: boolean = (() => {
    try {
      const os = osType();
      return os === "android" || os === "ios";
    } catch {
      return false;
    }
  })();

  // Desktop window that is neither maximized nor fullscreen: draw a margin + shadow
  // so the frameless transparent window stays visible over similar backgrounds.
  const [isWindowExpanded, setIsWindowExpanded] = useState(false);
  const isFloatingWindow = isTauriApp && !isMobilePlatform && !isWindowExpanded;

  useEffect(() => {
    if (!isTauriApp || isMobilePlatform) return;
    const appWindow = getCurrentWindow();
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    const sync = async () => {
      try {
        const [maximized, fullscreen] = await Promise.all([
          appWindow.isMaximized(),
          appWindow.isFullscreen(),
        ]);
        if (!cancelled) setIsWindowExpanded(maximized || fullscreen);
      } catch (error) {
        console.error("Failed to read window state:", error);
      }
    };

    sync();
    appWindow.onResized(sync).then((fn) => {
      if (cancelled) fn(); else unlisten = fn;
    });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [isTauriApp, isMobilePlatform]);

  const isMobileViewPort = () => {
    return window.innerWidth < 768
  };

  const updateIsMobileStatus = () => {
    setIsMobile(isMobilePlatform && isMobileViewPort());
  }

  const handleSetCurrentLanguage = async (lang: string) => {
    const store = await load('settings.json', { autoSave: true });
    await store.set('app-language', { value: lang });
    i18n.changeLanguage(lang);
    setCurrentLanguage(lang);
  };

  const applyContentWidth = (width: number) => {
    setContentWidth(width);
  };

  useEffect(() => {
    document.documentElement.style.setProperty(
      '--content-width',
      isMobile ? "100%" : contentWidth.toString() + "px"
    );
  }, [contentWidth, isMobile]);

  const handleSetContentWidth = async (width: number) => {
    applyContentWidth(width);
    const store = await load('settings.json', { autoSave: true });
    await store.set('content-width', { value: width });
  };

  const getPersistedContentWidth = async () => {
    const store = await load('settings.json', { autoSave: true });
    const stored = await store.get<{ value: number }>('content-width');
    applyContentWidth(stored?.value ?? 768);
  };

  const handleSetEntriesLayout = async (layout: string) => {
    const store = await load('settings.json', { autoSave: true });
    await store.set('entries-layout', { value: layout });
    setEntriesLayout(layout);
  };

  const handleSetEntriesOrder = async (order: "desc" | "asc") => {
    const store = await load('settings.json', { autoSave: true });
    await store.set('entries-order', { value: order });
    setEntriesOrder(order);
  };

  const getPersistedEntriesOrder = async () => {
    const store = await load('settings.json', { autoSave: true });
    const stored = await store.get<{ value: "desc" | "asc" }>('entries-order');
    setEntriesOrder(stored?.value === 'asc' ? 'asc' : 'desc');
  };

  const handleSetShowReadEntries = async (show: boolean) => {
    const store = await load('settings.json', { autoSave: true });
    await store.set('show-read-entries', { value: show });
    setShowReadEntries(show);
  };

  const handleSetShowHiddenEntries = async (show: boolean) => {
    const store = await load('settings.json', { autoSave: true });
    await store.set('show-hidden-entries', { value: show });
    setShowHiddenEntries(show);
  };

  const getPersistedEntriesLayout = async () => {
    const store = await load('settings.json', { autoSave: true });
    const stored = await store.get<{ value: string }>('entries-layout');
    setEntriesLayout(stored?.value ?? 'list');
  };

  const getPersistedShowReadEntries = async () => {
    const store = await load('settings.json', { autoSave: true });
    const stored = await store.get<{ value: boolean }>('show-read-entries');
    setShowReadEntries(stored?.value ?? true);
  };

  const getPersistedShowHiddenEntries = async () => {
    const store = await load('settings.json', { autoSave: true });
    const stored = await store.get<{ value: boolean }>('show-hidden-entries');
    setShowHiddenEntries(stored?.value ?? false);
  };

  const getCurrentConfigLanguage = async () => {
    const store = await load('settings.json', { autoSave: true });
    const persisted = await store.get<{ value: string }>('app-language');
    const lang = persisted?.value ?? navigator.language.split('-')[0];
    const supported = ['en', 'es'];
    return supported.includes(lang) ? lang : 'en';
  };

  const setCurrentConfigurations = async () => {
    let results = await indexConfigurations();
    setConfigurations(results);
  };

  useEffect(() => {
    setCurrentConfigurations();
    getCurrentAccounts();
    getPersistedCurrentAccountId();
    getPersistedEntriesLayout();
    getPersistedContentWidth();
    getPersistedEntriesOrder();
    getPersistedShowReadEntries();
    getPersistedShowHiddenEntries();
    getCurrentConfigLanguage().then((lang) => {
      i18n.changeLanguage(lang);
      setCurrentLanguage(lang);
    });

    updateIsMobileStatus()
    setSideBarOpen(!isMobileViewPort());

    const feedbackTimer = setTimeout(() => {
      setShowFeedbackAlert(true);
    }, 30 * 60 * 1000); // 30 minutes

    window.addEventListener("resize", updateIsMobileStatus);
    return () => {
      window.removeEventListener("resize", updateIsMobileStatus);
      clearTimeout(feedbackTimer);
    };
  }, []);

  useEffect(() => {
    getCurrentConfigTheme();
    getCurrentConfigFont();
    getCurrentConfigFontSize();
    getCurrentConfigFontSpace();
    getCurrentConfigMarkAsReadOnHover();
  }, [configurations]);

  useEffect(() => {
    if (sideBarOpen) {
      setIsSidebarHoverVisible(false);
    }
  }, [sideBarOpen]);

  useEffect(() => {
    if (!isTauriApp) return;
    const unlisten = listen<string>(NOTIFICATION_OPEN_ROUTE_EVENT, async (event) => {
      await router.navigate({ to: event.payload });
      // The cached list of the feed would not include its new entries.
      if (event.payload.startsWith("/feeds/")) dropCache();
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [isTauriApp, router]);

  useEffect(() => {
    if (!isTauriApp) {
      return;
    }

    let unlisten: (() => void) | undefined;

    const setupListener = async () => {
      unlisten = await listen<OpmlImportProgressPayload>(OPML_IMPORT_PROGRESS_EVENT, (event) => {
        const payload = event.payload ?? {};
        const status = payload.status;

        setOpmlImportProgress((prev) => ({
          message: payload.message ?? prev.message,
          detected: payload.detected ?? prev.detected,
          processed: payload.processed ?? prev.processed,
          added: payload.added ?? prev.added,
          errors: payload.errors ?? prev.errors,
        }));

        if (status === "started" || status === "progress") {
          setIsOpmlImportRunning(true);
          setShowOpmlImportAlert(true);
          return;
        }

        if (status === "finished" || status === "error") {
          setIsOpmlImportRunning(false);
          setShowOpmlImportAlert(true);
        }
      });
    };

    setupListener();

    return () => {
      if (unlisten) {
        unlisten();
      }
    };
  }, [isTauriApp]);

  const getCurrentAccounts = async () => {
    try {
      const accountResponse = await indexAccounts()
      setAccounts(accountResponse);
    } catch (error) {
      console.error("Error fetching feeds:", error);
    }
  };

  const getPersistedCurrentAccountId = async () => {
    const store = await load('settings.json', { autoSave: true });
    const persistedAccount = await store.get<{ value: number | null }>('current-account-id');

    if (typeof persistedAccount?.value === "number") {
      setPersistedCurrentAccountId(persistedAccount.value);
    } else {
      setPersistedCurrentAccountId(null);
    }
    setPersistedAccountIdLoaded(true);
  };

  const getCurrentConfigMarkAsReadOnHover = () => {
    let result = configurations.find((x) => x.name === "MARK_AS_READ_ON_HOVER");
    if (result) {
      handleSetMarkAsReadOnHover(result.value === "true");
    } else {
      handleSetMarkAsReadOnHover(false);
    }
  };

  const getCurrentConfigFontSpace = () => {
    let result = configurations.find((x) => x.name === "APP_FONT_SPACE");
    if (result) {
      handleSetCurrentFontSpace(Number(result.value));
    } else {
      handleSetCurrentFontSpace(0);
    }
  };

  const getCurrentConfigFontSize = () => {
    let result = configurations.find((x) => x.name === "APP_FONT_SIZE");
    if (result) {
      handleSetCurrentFontSize(Number(result.value));
    } else {
      handleSetCurrentFontSize(16);
    }
  };

  const getCurrentConfigFont = () => {
    let result = configurations.find((x) => x.name === "APP_FONT");
    if (result) {
      handleSetCurrentFont(result.value);
    } else {
      handleSetCurrentFont("font-arial");
    }
  };

  const getCurrentConfigTheme = async () => {
    const store = await load('settings.json', { autoSave: false });
    const color = await store.get<{ value: string }>('theme-color');
    const mode = await store.get<{ value: ThemeMode }>('theme-mode');

    if (color && mode) {
      setThemeColor(color.value);
      setThemeMode(mode.value);
      return;
    }

    // Migrate legacy `theme` value (e.g. "blue-dark") or fall back to defaults.
    const legacy = await store.get<{ value: string }>('theme');
    const match = legacy?.value?.match(/^(\w+)-(light|dark)$/);
    setThemeColor(match ? match[1] : DEFAULT_THEME_COLOR);
    setThemeMode(match ? (match[2] as ThemeMode) : "system");
  };

  useEffect(() => {
    if (!persistedAccountIdLoaded) {
      return;
    }

    if (accounts.length === 0) {
      setCurrentAccount(null);
      return;
    }

    const currentAccountStillExists = !!currentAccount &&
      accounts.some((account) => account.id === currentAccount.id);

    if (currentAccountStillExists) {
      return;
    }

    const persistedAccount = accounts.find((account) => account.id === persistedCurrentAccountId);

    if (persistedAccount) {
      setCurrentAccount(persistedAccount);
      return;
    }

    setCurrentAccount(accounts[0]);
  }, [accounts, currentAccount, persistedCurrentAccountId, persistedAccountIdLoaded]);

  useEffect(() => {
    if (!persistedAccountIdLoaded) {
      return;
    }

    const persistCurrentAccount = async () => {
      const store = await load('settings.json', { autoSave: true });
      await store.set('current-account-id', { value: currentAccount?.id ?? null });
    };

    persistCurrentAccount();
  }, [currentAccount, persistedAccountIdLoaded]);

  const handleSetThemeColor = async (color: string) => {
    setThemeColor(color);
    const store = await load('settings.json', { autoSave: true });
    await store.set('theme-color', { value: color });
    await store.set('theme-mode', { value: themeMode });
  };

  const handleSetThemeMode = async (mode: ThemeMode) => {
    setThemeMode(mode);
    const store = await load('settings.json', { autoSave: true });
    await store.set('theme-mode', { value: mode });
    await store.set('theme-color', { value: themeColor });
  };

  // Track OS color scheme changes (works in desktop webviews and Android WebView).
  useEffect(() => {
    const query = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    setSystemDark(query.matches);
    query.addEventListener('change', onChange);
    return () => query.removeEventListener('change', onChange);
  }, []);

  useEffect(() => {
    setThemeClasses(currentTheme);
  }, [currentTheme]);

  // Converts a HeroUI HSL CSS variable value like "0 0% 100%" to "#rrggbb"
  const hslCssVarToHex = (hsl: string): string => {
    const [h, s, l] = hsl.split(' ').map(parseFloat);
    const sRatio = s / 100;
    const lRatio = l / 100;
    const k = (n: number) => (n + h / 30) % 12;
    const a = sRatio * Math.min(lRatio, 1 - lRatio);
    const f = (n: number) => lRatio - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
    const toHex = (x: number) => Math.round(x * 255).toString(16).padStart(2, '0');
    return `#${toHex(f(0))}${toHex(f(8))}${toHex(f(4))}`;
  };

  const setThemeClasses = (newTheme: string) => {
    if (appliedThemeRef.current) {
      document.body.classList.remove(appliedThemeRef.current);
    }
    document.body.classList.add(newTheme);
    appliedThemeRef.current = newTheme;

    const androidBridge = (window as any).AndroidThemeBridge;
    if (androidBridge) {
      const isDark = newTheme.endsWith('-dark');
      // Read the background color HeroUI already injected as a CSS variable
      // and convert to hex so Android Color.parseColor() can handle it
      const hsl = getComputedStyle(document.body).getPropertyValue('--heroui-background').trim();
      const bgColor = hsl ? hslCssVarToHex(hsl) : (isDark ? '#000000' : '#ffffff');
      androidBridge.setTheme(isDark, bgColor);
    }
  };

  return (
    <AppContext.Provider
      value={{
        sideBarOpen,
        setSideBarOpen,
        entriesLayout,
        handleSetEntriesLayout,
        entriesOrder,
        handleSetEntriesOrder,
        showReadEntries,
        handleSetShowReadEntries,
        showHiddenEntries,
        handleSetShowHiddenEntries,
        currentTheme,
        themeColor,
        themeMode,
        handleSetThemeColor,
        handleSetThemeMode,
        isMobile,
        isMobilePlatform,
        configurations,
        setConfigurations,
        currentFont,
        handleSetCurrentFont,
        currentFontSize,
        handleSetCurrentFontSize,
        currentFontSpace,
        handleSetCurrentFontSpace,
        contentWidth,
        handleSetContentWidth,
        currentMarkAsReadOnHover,
        handleSetMarkAsReadOnHover,
        currentLanguage,
        handleSetCurrentLanguage,
        setAccounts,
        accounts,
        currentAccount,
        setCurrentAccount
      }}
    >
      <NotificationProvider>
        <KeyboardProvider>
          <UpdaterBootstrap isMobilePlatform={isMobilePlatform} />
            <div className={`relative h-dvh ${isFloatingWindow ? "p-3" : ""}`}>
                {isTauriApp && <WindowResizeHandles />}
                <div className={`relative h-full bg-background overflow-hidden flex flex-col ${isFloatingWindow ? "rounded-xl shadow-[0_2px_10px_rgba(0,0,0,0.35)]" : isTauriApp && !isMobilePlatform ? "" : "rounded-2xl"}`} >
                {isTauriApp && <WindowTitlebar />}

                <div className="relative min-h-0 flex-1 flex gap-2">
                  {!sideBarOpen && !isMobile && (
                    <>
                      <div
                        className="absolute left-0 top-0 bottom-0 z-40 w-3"
                        aria-hidden="true"
                        onMouseEnter={() => setIsSidebarHoverVisible(true)}
                      />

                      <div
                        className={`absolute left-0 top-0 bottom-0 z-50 h-full w-72 max-w-[85vw] shadow-xl transition-all duration-200 ease-out ${isSidebarHoverVisible
                          ? "translate-x-0 opacity-100 pointer-events-auto"
                          : "-translate-x-full opacity-0 pointer-events-none"
                          }`}
                        onMouseEnter={() => setIsSidebarHoverVisible(true)}
                        onMouseLeave={() => setIsSidebarHoverVisible(false)}
                      >
                        <SideBar />
                      </div>
                    </>
                  )}

                  {sideBarOpen && !isMobile && (
                    <div className="relative h-full w-full md:w-3/5 lg:w-2/5 xl:w-1/5 transition-all duration-200 ease-out">
                      <SideBar />
                    </div>
                  )}

                  {sideBarOpen && isMobile && (
                    <>
                      {/* Dark backdrop — tap to close */}
                      <div
                        className="absolute inset-0 z-40 bg-black/50 transition-opacity duration-200"
                        onClick={() => setSideBarOpen(false)}
                      />
                      {/* Sidebar panel — 80% wide, slides in from left */}
                      <div className="absolute left-0 top-0 bottom-0 z-50 h-full w-[80%] shadow-2xl transition-transform duration-200 ease-out">
                        <SideBar />
                      </div>
                    </>
                  )}

                  {children}
                  {showOpmlImportAlert && (
                    <div className="fixed bottom-4 left-4 z-50 max-w-lg">
                      <Alert
                        color={isOpmlImportRunning ? "primary" : (opmlImportProgress.errors > 0 ? "warning" : "success")}
                        description={`${isOpmlImportRunning ? t('alerts:opml.running') : t('alerts:opml.finished')}\n${t('alerts:opml.stats', { detected: opmlImportProgress.detected, processed: opmlImportProgress.processed, added: opmlImportProgress.added, errors: opmlImportProgress.errors })}`}
                        endContent={
                          !isOpmlImportRunning ? (
                            <Button
                              color="default"
                              size="sm"
                              variant="flat"
                              onPress={() => setShowOpmlImportAlert(false)}
                            >
                              {t('common:close')}
                            </Button>
                          ) : null
                        }
                        title={isOpmlImportRunning ? t('alerts:opml.importingTitle') : t('alerts:opml.completedTitle')}
                        variant="faded"
                      />
                    </div>
                  )}
                  {showFeedbackAlert && (
                    <div className="fixed bottom-4 right-4 z-50">
                      <Alert
                        color="warning"
                        description={t('alerts:feedback.body')}
                        endContent={
                          <div className="flex gap-2">
                            <Button
                              color="warning"
                              size="sm"
                              variant="flat"
                              onPress={() => {
                                feedbackModalState.onOpen();
                                setShowFeedbackAlert(false);
                              }}
                            >
                              {t('alerts:feedback.give')}
                            </Button>
                            <Button
                              color="default"
                              size="sm"
                              variant="flat"
                              onPress={() => setShowFeedbackAlert(false)}
                            >
                              {t('common:close')}
                            </Button>
                          </div>
                        }
                        title={t('alerts:feedback.title')}
                        variant="faded"
                      />
                    </div>
                  )}
                  <FeedbackModal
                    isOpen={feedbackModalState.isOpen}
                    onOpenChange={feedbackModalState.onOpenChange}
                  />
                </div>
              </div>
            </div>
        </KeyboardProvider>
      </NotificationProvider>
    </AppContext.Provider>
  );
};

export default ApplicationLayout;
