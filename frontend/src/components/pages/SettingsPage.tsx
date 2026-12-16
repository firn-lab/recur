import type { ReactNode } from "react";
import { useRouter } from "next/navigation";
import {
  Bell,
  Camera,
  ChevronRight,
  ExternalLink,
  Moon,
  Settings,
  User,
} from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import ReactErrorBoundary from "@/components/error/ReactErrorBoundary";
import SettingsCard from "@/components/atoms/SettingsCard/SettingsCard";
import UserAvatar from "@/components/atoms/UserAvatar";
import { GITHUB_REPO_URL } from "@/constants/links";
import { useAuth } from "@/contexts/AuthContext";
import { useBreakpoint } from "@/hooks/useBreakpoint";
import useDarkMode from "@/hooks/useDarkMode";
import useNotificationSettings from "@/hooks/useNotificationSettings";
import { SETTINGS_SECTIONS } from "@/components/organisms/settings/settingsSections";

const LEGAL_PAGES = [
  { label: "Impressum", path: "/impressum" },
  { label: "Datenschutzerklärung", path: "/datenschutz" },
  { label: "AGB", path: "/agb" },
] as const;

function SettingsRow({
  label,
  onClick,
  icon,
  value,
  trailing,
}: {
  label: string;
  onClick: () => void;
  icon?: ReactNode;
  value?: string;
  trailing?: ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={
        icon
          ? "flex min-h-14 w-full items-center gap-3 text-left text-[15px] font-medium"
          : "flex min-h-[52px] w-full items-center gap-3 text-left text-sm font-medium"
      }
    >
      {icon}
      <span className="min-w-0 flex-1">{label}</span>
      {value && (
        <span className="text-[13px] font-normal text-muted-foreground">
          {value}
        </span>
      )}
      {trailing ?? <ChevronRight className="size-4 text-muted-foreground" />}
    </button>
  );
}

function MobileSettings() {
  const router = useRouter();
  const { user, logout } = useAuth();
  const { isDark } = useDarkMode();
  const { settings } = useNotificationSettings();
  const open = (path: string) => () => router.push(path);
  const icon = "size-[18px] shrink-0 text-muted-foreground";

  return (
    <div className="flex flex-col gap-3.5">
      {user && (
        <SettingsCard className="flex-row items-center">
          <div className="relative shrink-0">
            <UserAvatar
              user={user}
              className="size-16 after:hidden *:data-[slot=avatar-fallback]:bg-primary *:data-[slot=avatar-fallback]:text-[22px] *:data-[slot=avatar-fallback]:font-semibold *:data-[slot=avatar-fallback]:text-primary-foreground"
            />
            <button
              type="button"
              aria-label="Profilbild ändern"
              onClick={open("/settings/profile")}
              className="absolute -right-1 -bottom-1 flex size-7 items-center justify-center rounded-full border-2 border-background bg-white text-foreground dark:bg-neutral-800"
            >
              <Camera className="size-3.5" />
            </button>
          </div>
          <div className="flex min-w-0 flex-col gap-0.5">
            <span className="truncate text-lg font-semibold">
              {user.firstName} {user.lastName}
            </span>
            <span className="truncate text-[13px] text-muted-foreground">
              {user.email}
            </span>
            <span className="mt-1 text-xs text-muted-foreground">
              Tippe auf die Kamera, um ein Bild hochzuladen.
            </span>
          </div>
        </SettingsCard>
      )}

      <SettingsCard className="gap-0 divide-y divide-border py-1.5">
        <SettingsRow
          label="Profil bearbeiten"
          icon={<User className={icon} />}
          onClick={open("/settings/profile")}
        />
        <SettingsRow
          label="Benachrichtigungen"
          icon={<Bell className={icon} />}
          value={settings && (settings.pushEnabled ? "Push an" : "Push aus")}
          onClick={open("/settings/notifications")}
        />
        <SettingsRow
          label="Erscheinungsbild"
          icon={<Moon className={icon} />}
          value={isDark ? "Dunkel" : "Hell"}
          onClick={open("/settings/appearance")}
        />
        <SettingsRow
          label="Konto"
          icon={<Settings className={icon} />}
          onClick={open("/settings/account")}
        />
      </SettingsCard>

      <SettingsCard className="gap-0 divide-y divide-border py-1.5">
        {LEGAL_PAGES.map(({ label, path }) => (
          <SettingsRow key={path} label={label} onClick={open(path)} />
        ))}
        <SettingsRow
          label="GitHub"
          onClick={() =>
            window.open(GITHUB_REPO_URL, "_blank", "noopener,noreferrer")
          }
          trailing={<ExternalLink className="size-4 text-muted-foreground" />}
        />
      </SettingsCard>

      <Button
        variant="outline"
        className="h-12 rounded-[16px] border-border bg-inset text-[15px] font-semibold dark:border-border dark:bg-inset"
        onClick={logout}
      >
        Abmelden
      </Button>
    </div>
  );
}

function DesktopSettings() {
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-4">
      {SETTINGS_SECTIONS.map(({ id, errorMessage, Component }) => (
        <ReactErrorBoundary
          key={id}
          variant="inline"
          errorMessage={errorMessage}
        >
          <Component />
        </ReactErrorBoundary>
      ))}
    </div>
  );
}

function SettingsPage() {
  const isMobile = useBreakpoint() === "mobile";
  return isMobile ? <MobileSettings /> : <DesktopSettings />;
}

export default SettingsPage;
