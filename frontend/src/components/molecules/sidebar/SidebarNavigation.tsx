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
      <SidebarMenu>
        {destinations.map((destination) => (
          <SidebarMenuItem key={destination.path}>
            <SidebarMenuButton
              isActive={activeValue === destination.path}
              onClick={() => handleNavigation(destination.path)}
              className="rounded-lg px-3 py-2 text-sm font-medium"
            >
              <destination.icon className="h-4 w-4" />
              <span>{destination.label}</span>
            </SidebarMenuButton>
          </SidebarMenuItem>
        ))}
      </SidebarMenu>
    </SidebarGroup>
  );
}

export default SidebarNavigation;
