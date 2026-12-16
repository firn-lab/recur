import type { UserResponse } from "@/types/auth";
import {
  DropdownMenu,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";

import {
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@/components/ui/sidebar";
import UserAvatar from "@/components/atoms/UserAvatar";
import AppSidebarUserMenu from "../../molecules/sidebar/AppSidebarUserMenu";

type AppSidebarUserProps = {
  user: UserResponse | null;
};

function AppSidebarUser({ user }: AppSidebarUserProps) {
  if (!user) {
    return null;
  }

  return (
    <SidebarMenu className="w-full">
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <SidebarMenuButton size="lg" className="h-auto w-full rounded-[14px] hover:bg-inset aria-expanded:bg-inset">
                <div className="flex items-center gap-2 px-1 py-1.5 text-left text-sm">
                  <UserAvatar
                    user={user}
                    className="size-9 after:hidden *:data-[slot=avatar-fallback]:bg-primary *:data-[slot=avatar-fallback]:text-xs *:data-[slot=avatar-fallback]:font-semibold *:data-[slot=avatar-fallback]:text-primary-foreground"
                  />
                  <div className="grid flex-1 text-left text-base leading-tight">
                    <span className="truncate font-medium">
                      {user.firstName}
                    </span>
                    <span className="truncate text-sm text-muted-foreground">
                      Konto
                    </span>
                  </div>
                </div>
              </SidebarMenuButton>
            }
          />
          <AppSidebarUserMenu />
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  );
}

export default AppSidebarUser;
