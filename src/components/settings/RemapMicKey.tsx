import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

interface RemapMicKeyProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

export const RemapMicKey: React.FC<RemapMicKeyProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();

    const enabled = getSetting("remap_mic_key") ?? false;

    return (
      <ToggleSwitch
        checked={enabled}
        onChange={(enabled) => updateSetting("remap_mic_key", enabled)}
        isUpdating={isUpdating("remap_mic_key")}
        label={t("settings.advanced.remapMicKey.label")}
        description={t("settings.advanced.remapMicKey.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      />
    );
  },
);
