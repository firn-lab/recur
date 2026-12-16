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
              className="rounded-lg px-3 text-base font-medium"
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
