import type { Metadata } from "next";
import type { ReactNode } from "react";

export const metadata: Metadata = { title: { default: "Einstellungen", template: "%s | Ritmo" } };

export default function Layout({ children }: { children: ReactNode }) {
  return children;
}
