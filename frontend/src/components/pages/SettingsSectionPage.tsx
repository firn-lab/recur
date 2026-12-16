import { useParams, redirect } from "next/navigation";
import ReactErrorBoundary from "@/components/error/ReactErrorBoundary";
import { SETTINGS_SECTIONS } from "@/components/organisms/settings/settingsSections";

function SettingsSectionPage() {
  const { section: sectionId } = useParams<{ section: string }>();
  const section = SETTINGS_SECTIONS.find((s) => s.id === sectionId);

  if (!section) {
    redirect("/settings");
  }

  const { Component, errorMessage } = section;

  return (
    <div className="mx-auto flex max-w-xl flex-col gap-4">
      <ReactErrorBoundary variant="inline" errorMessage={errorMessage}>
        <Component />
      </ReactErrorBoundary>
    </div>
  );
}

export default SettingsSectionPage;
