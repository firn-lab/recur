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
    <Sidebar variant="inset" {...props}>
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
