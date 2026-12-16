import { SidebarHeader, SidebarMenuButton } from "@/components/ui/sidebar";
import { TerminalIcon } from "lucide-react";

type SidebarBrandProps = {
  onClick: () => void;
};

function SidebarBrand({ onClick }: SidebarBrandProps) {
  return (
    <SidebarHeader>
      <SidebarMenuButton size="lg" onClick={onClick}>
        <div className="flex aspect-square size-10 items-center justify-center rounded-lg bg-sidebar-primary text-sidebar-primary-foreground">
          <TerminalIcon className="size-5" />
        </div>
        <div className="grid flex-1 text-left text-base leading-tight">
          <span className="truncate font-medium">Recur</span>
          <span className="truncate text-sm">Just Habits.</span>
        </div>
      </SidebarMenuButton>
    </SidebarHeader>
  );
}

export default SidebarBrand;
