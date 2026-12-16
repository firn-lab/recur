import type { ComponentType } from "react";
import ProfileSection from "@/components/organisms/settings/ProfileSection/ProfileSection";
import AppearanceSection from "@/components/organisms/settings/AppearanceSection";
import NotificationsSection from "@/components/organisms/settings/NotificationsSection";
import PrivacySection from "@/components/organisms/settings/PrivacySection";

export type SettingsSection = {
  id: string;
  label: string;
  errorMessage: string;
  Component: ComponentType;
};

// Desktop zeigt alle untereinander (SettingsPage.tsx),
// Mobile öffnet jede per Route (settings/[section]/page.tsx).
export const SETTINGS_SECTIONS: SettingsSection[] = [
  {
    id: "profile",
    label: "Profil",
    errorMessage: "Das Profil konnte nicht angezeigt werden.",
    Component: ProfileSection,
  },
  {
    id: "notifications",
    label: "Benachrichtigungen",
    errorMessage:
      "Die Benachrichtigungs-Einstellungen konnten nicht angezeigt werden.",
    Component: NotificationsSection,
  },
  {
    id: "appearance",
    label: "Erscheinungsbild",
    errorMessage:
      "Die Erscheinungsbild-Einstellungen konnten nicht angezeigt werden.",
    Component: AppearanceSection,
  },
  {
    id: "account",
    label: "Konto",
    errorMessage: "Die Konto-Einstellungen konnten nicht angezeigt werden.",
    Component: PrivacySection,
  },
];
