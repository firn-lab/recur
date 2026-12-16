import { useRouter } from "next/navigation";
import { ChevronRight, Scale } from "@/components/ui/icons";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@/components/ui/collapsible";
import {
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
} from "@/components/ui/sidebar";

const LEGAL_PAGES = [
  { label: "Impressum", path: "/impressum" },
  { label: "Datenschutz", path: "/datenschutz" },
  { label: "AGB", path: "/agb" },
] as const;

function SidebarLegalGroup() {
  const router = useRouter();

  return (
    <SidebarMenu>
      <Collapsible className="group/legal">
        <SidebarMenuItem>
          <CollapsibleTrigger
            render={
              <SidebarMenuButton className="rounded-lg px-3 text-sm font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-accent-foreground">
                <Scale className="size-5" />
                <span>Rechtliches</span>
                <ChevronRight className="ml-auto size-5 transition-transform group-data-open/legal:rotate-90" />
              </SidebarMenuButton>
            }
          />
          <CollapsibleContent>
            <SidebarMenuSub>
              {LEGAL_PAGES.map(({ label, path }) => (
                <SidebarMenuSubItem key={path}>
                  <SidebarMenuSubButton onClick={() => router.push(path)}>
                    <span>{label}</span>
                  </SidebarMenuSubButton>
                </SidebarMenuSubItem>
              ))}
            </SidebarMenuSub>
          </CollapsibleContent>
        </SidebarMenuItem>
      </Collapsible>
    </SidebarMenu>
  );
}

export default SidebarLegalGroup;
