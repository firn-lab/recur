"use client";

import { notFound } from "next/navigation";
import { GROUPS_ENABLED } from "@/constants/features";
import ReactErrorBoundary from "@/components/error/ReactErrorBoundary";
import JoinGroupPage from "@/components/pages/JoinGroupPage";

export default function Page() {
  if (!GROUPS_ENABLED) notFound();

  return (
    <ReactErrorBoundary
      errorMessage="Der Einladungslink konnte nicht verarbeitet werden."
      fullScreen={false}
    >
      <JoinGroupPage />
    </ReactErrorBoundary>
  );
}
