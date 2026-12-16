import {
  SidebarGroup,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@/components/ui/sidebar";
import type { NavigationDestination } from "@/hooks/useNavigationBar";

type SidebarNavigationProps = {
  destinations: NavigationDestination[];
  handleNavigation: (path: string) => void;
  activeValue: string;
};

function SidebarNavigation({
  destinations,
  handleNavigation,
  activeValue,
}: SidebarNavigationProps) {
  return (
    <SidebarGroup>
      <SidebarMenu className="gap-1">
        {destinations.map((destination) => (
          <SidebarMenuItem key={destination.path}>
            <SidebarMenuButton
              isActive={activeValue === destination.path}
              onClick={() => handleNavigation(destination.path)}
              className="gap-3 rounded-[12px] px-3 text-base font-medium text-muted-foreground hover:bg-inset hover:text-foreground data-active:bg-inset-active data-active:text-foreground data-active:shadow-sm dark:data-active:shadow-none"
            >
              <destination.icon className="size-5" />
              <span>{destination.label}</span>
            </SidebarMenuButton>
          </SidebarMenuItem>
        ))}
      </SidebarMenu>
    </SidebarGroup>
  );
}

export default SidebarNavigation;
