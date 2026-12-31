import { Button } from "@heroui/react";
import { RiSearchLine } from "@remixicon/react";
import { useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";

interface SearchButtonProps {
  size?: "sm" | "md" | "lg";
  iconSize?: number;
}

export default function SearchButton({ size = "sm", iconSize = 18 }: SearchButtonProps) {
  const { t } = useTranslation("titlebar");
  const navigate = useNavigate();

  return (
    <Button
      onPress={() => navigate({ to: "/search" })}
      variant="light"
      size={size}
      isIconOnly
      aria-label={t("searchFeedsAndEntries")}
    >
      <RiSearchLine size={iconSize} />
    </Button>
  );
}
