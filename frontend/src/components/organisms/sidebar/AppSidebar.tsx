import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
} from "@/components/ui/sidebar";

import type { NavigationDestination } from "@/hooks/useNavigationBar";
import { useNavigationBar } from "@/hooks/useNavigationBar";
import { useRouter } from "next/navigation";
import AppSidebarUser from "@/components/organisms/sidebar/AppSidebarUser";
import SidebarNavigation from "@/components/molecules/sidebar/SidebarNavigation";
import SidebarBrand from "@/components/molecules/sidebar/SidebarBrand";
import SidebarLegalGroup from "@/components/organisms/sidebar/SidebarLegalGroup";
import SidebarGithubLink from "@/components/organisms/sidebar/SidebarGithubLink";
import { useAuth } from "@/contexts/AuthContext";

type AppSidebarProps = React.ComponentProps<typeof Sidebar> & {
  destinations: NavigationDestination[];
};

function AppSidebar({ destinations, ...props }: AppSidebarProps) {
  const router = useRouter();
  const { user } = useAuth();
  const { activeValue, handleNavigation } = useNavigationBar(destinations);

  return (
    <Sidebar
      variant="inset"
      className="p-5 pr-0 [&_[data-sidebar=sidebar]]:rounded-[20px]! [&_[data-sidebar=sidebar]]:border [&_[data-sidebar=sidebar]]:border-glass-border [&_[data-sidebar=sidebar]]:bg-glass [&_[data-sidebar=sidebar]]:px-1 [&_[data-sidebar=sidebar]]:py-2.5 [&_[data-sidebar=sidebar]]:shadow-glass! [&_[data-sidebar=sidebar]]:ring-0! [&_[data-sidebar=sidebar]]:backdrop-blur-[24px] [&_[data-sidebar=sidebar]]:backdrop-saturate-[1.3]"
      {...props}
    >
      <SidebarBrand onClick={() => router.push("/")} />
      <SidebarContent>
        <SidebarNavigation
          destinations={destinations}
          handleNavigation={handleNavigation}
          activeValue={activeValue}
        />
      </SidebarContent>
      <SidebarFooter>
        <SidebarLegalGroup />
        <SidebarGithubLink />
        <AppSidebarUser user={user} />
      </SidebarFooter>
    </Sidebar>
  );
}

export default AppSidebar;
