import { createLazyFileRoute } from "@tanstack/react-router";
import MainSectionLayout from "../components/layout/MainSectionLayout";
import { Button, Select, SelectItem, Slider, Switch } from "@heroui/react";
import { useAppContext } from "../AppContext";
import {
  RiAddLine,
  RiSubtractLine,
} from "@remixicon/react";
import { enable, isEnabled, disable } from "@tauri-apps/plugin-autostart";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { useEffect, useState } from "react";
import ThemeSwitcher from "../components/ThemeSwitcher";
import KeybindingsSettings from "../components/KeybindingsSettings";
import { useKeybindings } from "../keyboard/KeyboardProvider";
import ContentWidthControl from "../components/ContentWidthControl";
import { fonts } from "../helpers/fonts";
import { getCloseToTray, setCloseToTray } from "../helpers/closeBehavior";
import { getStartMinimized, setStartMinimized } from "../helpers/startMinimized";
import { getDiscoverConsent, setDiscoverConsent } from "../helpers/discoverConsent";

import { setShowUnreadCount, useShowUnreadCount } from "../helpers/unreadIndicator";

const MIN_FONT_SIZE = 12;
const MAX_FONT_SIZE = 28;

export const Route = createLazyFileRoute("/configurations")({
  component: Configurations,
});

function SectionTitle({ title }: { title: string }) {
  return (
    <div className="pb-6">
      <h2 className="text-2xl font-bold">{title}</h2>
      <div className="mt-2 h-px bg-divider" />
    </div>
  );
}

export default function Configurations() {
  const { t } = useTranslation("configurations");

  const {
    handleSetCurrentFont,
    currentFont,
    currentFontSize,
    handleSetCurrentFontSize,
    currentFontSpace,
    handleSetCurrentFontSpace,
    currentMarkAsReadOnHover,
    handleSetMarkAsReadOnHover,
    currentLanguage,
    handleSetCurrentLanguage,
    isMobilePlatform,
  } = useAppContext();

  const { supported: keyboardSupported } = useKeybindings();

  const showUnreadCount = useShowUnreadCount();
  const [autostartState, setAutostartState] = useState(false);
  const [startMinimized, setStartMinimizedState] = useState(false);
  const [isFlatpak, setIsFlatpak] = useState(false);
  const [closeToTray, setCloseToTrayState] = useState(getCloseToTray());
  const [discoverEnabled, setDiscoverEnabled] = useState(false);

  useEffect(() => {
    getDiscoverConsent().then((c) => setDiscoverEnabled(c === "granted")).catch(() => {});
  }, []);

  useEffect(() => {
    const loadAutostartState = async () => {
      if (isMobilePlatform) return;
      const flatpak = await invoke<boolean>("is_flatpak");
      setIsFlatpak(flatpak);
      if (!flatpak) {
        isEnabled().then((state) => setAutostartState(state));
        getStartMinimized().then(setStartMinimizedState);
      }
    };
    loadAutostartState();
  }, [isMobilePlatform]);

  async function handleAutostartChange() {
    if (isFlatpak) return;
    if (autostartState) {
      disable();
      setAutostartState(false);
    } else {
      enable();
      setAutostartState(true);
    }
  }

  return (
    <MainSectionLayout>
      <div className="flex flex-col max-w-(--content-width) mx-auto px-4">
        {/* Page header */}
        <div className="py-8">
          <h1 className="text-3xl pt-2 font-bold">{t("tabs.lookAndFeel")}</h1>
          <p className="pt-1 pb-4 text-foreground-500">
            {t("look.title")} · {t("behavior.title")} · {t("language.title")}
          </p>
        </div>

        {/* ── Look & Feel ── */}
        <section className="pb-10">
          <SectionTitle title={t("tabs.lookAndFeel")} />

          <div className="flex flex-col gap-8">
            {/* Theme */}
            <div>
              <h3 className="text-sm font-semibold uppercase tracking-wide text-foreground-500 pb-3">
                {t("look.theme")}
              </h3>
              <ThemeSwitcher />
            </div>

            {/* Font family */}
            <div>
              <h3 className="text-sm font-semibold uppercase tracking-wide text-foreground-500 pb-3">
                {t("look.text")}
              </h3>
              <div className="flex flex-col gap-4 max-w-xs">
                <Select
                  variant="bordered"
                  disallowEmptySelection
                  color="primary"
                  onChange={(e) => handleSetCurrentFont(e.target.value)}
                  selectedKeys={[currentFont]}
                  classNames={{ value: currentFont }}
                >
                  {fonts.map((font) => (
                    <SelectItem key={font.key} className={font.key}>
                      {font.label}
                    </SelectItem>
                  ))}
                </Select>

                {/* Font size */}
                <div className="flex items-center justify-between gap-2">
                  <Button
                    isIconOnly
                    size="sm"
                    variant="flat"
                    aria-label="Decrease font size"
                    isDisabled={currentFontSize <= MIN_FONT_SIZE}
                    onPress={() =>
                      handleSetCurrentFontSize(
                        Math.max(MIN_FONT_SIZE, currentFontSize - 1),
                      )
                    }
                  >
                    <RiSubtractLine size={16} />
                  </Button>
                  <span className="text-sm font-medium tabular-nums">
                    {currentFontSize}px
                  </span>
                  <Button
                    isIconOnly
                    size="sm"
                    variant="flat"
                    aria-label="Increase font size"
                    isDisabled={currentFontSize >= MAX_FONT_SIZE}
                    onPress={() =>
                      handleSetCurrentFontSize(
                        Math.min(MAX_FONT_SIZE, currentFontSize + 1),
                      )
                    }
                  >
                    <RiAddLine size={16} />
                  </Button>
                </div>

                {/* Letter spacing */}
                <Slider
                  label={t("look.fontSpace")}
                  size="sm"
                  color="primary"
                  step={0.01}
                  maxValue={0.1}
                  minValue={-0.1}
                  fillOffset={0}
                  defaultValue={0}
                  formatOptions={{ signDisplay: "exceptZero" }}
                  value={currentFontSpace}
                  onChangeEnd={(value: number | number[]) =>
                    handleSetCurrentFontSpace(
                      Array.isArray(value) ? value[0] : value,
                    )
                  }
                />
              </div>
            </div>

            {/* Content width */}
            <ContentWidthControl className="max-w-xs" />

            {/* Preview */}
            <div className="border rounded-2xl p-4 max-w-prose">
              <p className="text-xs font-semibold uppercase tracking-wide text-foreground-400 pb-2">
                {t("look.example")}
              </p>
              <p className="text-sm leading-relaxed">{t("look.exampleText")}</p>
            </div>
          </div>
        </section>

        {/* ── Behavior ── */}
        <section className="pb-10">
          <SectionTitle title={t("tabs.behavior")} />

          <div className="flex flex-col gap-5">
            <div className="flex items-center justify-between">
              <div>
                <p className="font-medium">{t("behavior.markAsRead")}</p>
              </div>
              <Switch
                isSelected={currentMarkAsReadOnHover}
                onValueChange={handleSetMarkAsReadOnHover}
                color="primary"
                aria-label={t("behavior.markAsRead")}
              />
            </div>

            <div className="h-px bg-divider" />

            <div className="flex items-center justify-between gap-4">
              <p className="font-medium">{t("behavior.unreadIndicator")}</p>
              <Switch
                isSelected={showUnreadCount}
                onValueChange={setShowUnreadCount}
                color="primary"
                aria-label={t("behavior.unreadIndicator")}
              />
            </div>

            <div className="h-px bg-divider" />

            <div className="flex items-center justify-between gap-4">
              <div>
                <p className="font-medium">{t("behavior.discover")}</p>
                <p className="text-xs text-foreground-400">{t("behavior.discoverDesc")}</p>
              </div>
              <Switch
                isSelected={discoverEnabled}
                onValueChange={(v) => { setDiscoverEnabled(v); setDiscoverConsent(v); }}
                color="primary"
                aria-label={t("behavior.discover")}
              />
            </div>

            {!isMobilePlatform && (
              <>
                <div className="h-px bg-divider" />

                <div className="flex items-center justify-between">
                  <div>
                    <p className={`font-medium ${isFlatpak ? "text-foreground-400" : ""}`}>
                      {isFlatpak ? t('behavior.autostartFlatpak') : t('behavior.autostart')}
                    </p>
                  </div>
                  <Switch
                    isSelected={autostartState}
                    onValueChange={handleAutostartChange}
                    isDisabled={isFlatpak}
                    color="primary"
                    aria-label={isFlatpak ? t('behavior.autostartFlatpak') : t('behavior.autostart')}
                  />
                </div>

                {!isFlatpak && (
                  <div className="flex items-center justify-between">
                    <p className={`font-medium ${autostartState ? "" : "text-foreground-400"}`}>
                      {t('behavior.startMinimized')}
                    </p>
                    <Switch
                      aria-label={t('behavior.startMinimized')}
                      isSelected={startMinimized}
                      onValueChange={(v) => { setStartMinimized(v); setStartMinimizedState(v); }}
                      isDisabled={!autostartState}
                      color="primary"
                    />
                  </div>
                )}

                <div className="h-px bg-divider" />

                <div className="flex items-center justify-between">
                  <p className="font-medium">{t('behavior.closeToTray')}</p>
                  <Switch
                    isSelected={closeToTray}
                    onValueChange={(v) => { setCloseToTray(v); setCloseToTrayState(v); }}
                    color="primary"
                    aria-label={t('behavior.closeToTray')}
                  />
                </div>
              </>)}
          </div>
        </section>

        {/* ── Keyboard ── */}
        {keyboardSupported && !isMobilePlatform && (
          <section className="pb-10">
            <SectionTitle title={t("keyboard.title")} />
            <KeybindingsSettings />
          </section>
        )}

        {/* ── Language ── */}
        <section className="pb-16">
          <SectionTitle title={t("tabs.language")} />

          <div className="max-w-xs">
            <Select
              label={t("language.select")}
              variant="bordered"
              disallowEmptySelection
              color="primary"
              onChange={(e) => handleSetCurrentLanguage(e.target.value)}
              selectedKeys={[currentLanguage]}
            >
              <SelectItem key="en">English</SelectItem>
              <SelectItem key="es">Español</SelectItem>
            </Select>
          </div>
        </section>
      </div>
    </MainSectionLayout>
  );
}
