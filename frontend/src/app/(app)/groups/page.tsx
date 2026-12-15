"use client";

import { notFound } from "next/navigation";
import { GROUPS_ENABLED } from "@/constants/features";
import ReactErrorBoundary from "@/components/error/ReactErrorBoundary";
import GroupsPage from "@/components/pages/GroupsPage";

export default function Page() {
  if (!GROUPS_ENABLED) notFound();

  return (
    <ReactErrorBoundary
      errorMessage="Deine Gruppen konnten nicht angezeigt werden."
      fullScreen={false}
    >
      <GroupsPage />
    </ReactErrorBoundary>
  );
}
