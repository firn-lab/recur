"use client";

import { notFound } from "next/navigation";
import { GROUPS_ENABLED } from "@/constants/features";
import ReactErrorBoundary from "@/components/error/ReactErrorBoundary";
import GroupDetailPage from "@/components/pages/GroupDetailPage";

export default function Page() {
  if (!GROUPS_ENABLED) notFound();

  return (
    <ReactErrorBoundary
      errorMessage="Die Gruppe konnte nicht angezeigt werden."
      fullScreen={false}
    >
      <GroupDetailPage />
    </ReactErrorBoundary>
  );
}
