import type { Metadata } from "next";
import type { ReactNode } from "react";

// Labels wie in settingsSections.ts; das lässt sich nicht importieren, weil es Client-Komponenten lädt.
const TITLES: Record<string, string> = {
  profile: "Profil",
  notifications: "Benachrichtigungen",
  appearance: "Erscheinungsbild",
  account: "Konto",
};

export async function generateMetadata({
  params,
}: {
  params: Promise<{ section: string }>;
}): Promise<Metadata> {
  return { title: TITLES[(await params).section] ?? "Einstellungen" };
}

export default function Layout({ children }: { children: ReactNode }) {
  return children;
}
