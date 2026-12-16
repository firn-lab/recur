import { SidebarHeader } from "@/components/ui/sidebar";
import RecurLogo from "@/components/atoms/RecurLogo/RecurLogo";

type SidebarBrandProps = {
  onClick: () => void;
};

function SidebarBrand({ onClick }: SidebarBrandProps) {
  return (
    <SidebarHeader>
      <button
        type="button"
        onClick={onClick}
        className="flex w-full cursor-pointer flex-col items-start gap-1.5 rounded-lg px-2 py-2 text-left outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring"
      >
        <RecurLogo className="h-7 w-auto" />
        <span className="text-sm text-muted-foreground">
          Just Habits.
        </span>
      </button>
    </SidebarHeader>
  );
}

export default SidebarBrand;
