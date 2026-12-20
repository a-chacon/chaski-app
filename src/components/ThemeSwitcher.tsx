import { Button, Select, SelectItem } from "@heroui/react";
import { RiCheckLine } from '@remixicon/react';
import { useTranslation } from "react-i18next";
import { useAppContext } from "../AppContext";

const COLORS = ['orange', 'green', 'red', 'blue', 'purple', 'yellow'];
const MODES = ['system', 'light', 'dark'] as const;

const ThemeSwitcher = () => {
  const { t } = useTranslation("configurations");
  const {
    currentTheme,
    themeColor,
    themeMode,
    handleSetThemeColor,
    handleSetThemeMode,
  } = useAppContext();

  const resolvedMode = currentTheme.endsWith('-dark') ? 'dark' : 'light';

  return (
    <div className="flex flex-col gap-4">
      <Select
        label={t("look.themeMode")}
        variant="bordered"
        color="primary"
        className="max-w-xs"
        selectedKeys={[themeMode]}
        disallowEmptySelection
        onChange={(e) => {
          if (e.target.value) {
            handleSetThemeMode(e.target.value as typeof MODES[number]);
          }
        }}
      >
        {MODES.map((mode) => (
          <SelectItem key={mode}>{t(`look.mode.${mode}`)}</SelectItem>
        ))}
      </Select>

      <div className="flex flex-wrap gap-2">
        {COLORS.map((color) => (
          <Button
            key={color}
            className={`${color}-${resolvedMode}`}
            color="primary"
            size="sm"
            radius="full"
            aria-label={color}
            variant={themeColor === color ? 'solid' : 'flat'}
            onPress={() => handleSetThemeColor(color)}
            isIconOnly
          >
            {themeColor === color && <RiCheckLine size={16} />}
          </Button>
        ))}
      </div>
    </div>
  );
};

export default ThemeSwitcher;
