import { useRouter, usePathname } from "next/navigation";
import { ChevronLeft, Plus } from "@/components/ui/icons";
import { SidebarTrigger } from "@/components/ui/sidebar";
import { Separator } from "@/components/ui/separator";
import { useTasksContext } from "@/contexts/TasksContext";
import { Button } from "@/components/ui/button";
import UserAvatar from "@/components/atoms/UserAvatar";
import { useBreakpoint } from "@/hooks/useBreakpoint";
import { useAuth } from "@/contexts/AuthContext";
import { useAddTask } from "@/contexts/AddTaskContext";

type AppBarProps = {
  title?: string;
  // Ob die aktuelle Route eines der 5 primären NAV_ROUTES-Ziele ist - auf
  // Mobile entscheidet das, ob links das Account-Avatar (primäre Route) oder
  // ein Zurück-Chevron (z.B. /account, /settings) angezeigt wird.
  isPrimaryRoute?: boolean;
  // Ob "Aufgabe hinzufügen" auf dieser Route Sinn ergibt (deckt sich mit
  // FAB_ROUTES in DefaultLayout, von dort durchgereicht statt hier
  // dupliziert).
  showAddTaskButton?: boolean;
};

function AppBar({
  title,
  isPrimaryRoute = false,
  showAddTaskButton = false,
}: AppBarProps) {
  const router = useRouter();
  const pathname = usePathname();
  const { user } = useAuth();
  const { openAddTaskForm } = useAddTask();
  const isMobile = useBreakpoint() === "mobile";
  const { tasks } = useTasksContext();
  const openCount = tasks.filter((t) => (t.progress ?? 0) < 100).length;

  // Eine Ebene nach oben statt router.back(): als installierte PWA kann z.B.
  // /settings/notifications ohne In-App-Historie geöffnet werden (letzter
  // Screen beim Schliessen), dann liefe router.back() ins Leere.
  let backHref: string;
  if (pathname === "/account") {
    backHref = "/settings";
  } else {
    const segments = pathname.split("/").filter(Boolean);
    segments.pop();
    backHref = segments.length ? `/${segments.join("/")}` : "/";
  }

  if (isMobile) {
    return (
      <header className="sticky top-0 z-20 flex h-16 shrink-0 items-center gap-3 bg-transparent px-4 backdrop-blur-2xl">
        {!isPrimaryRoute && pathname !== "/settings" && (
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Zurück"
            className="-ml-1"
            onClick={() => router.push(backHref)}
          >
            <ChevronLeft />
          </Button>
        )}
        <h1 className="min-w-0 flex-1 truncate text-2xl font-[650] tracking-[-0.02em] text-foreground">
          {title}
        </h1>
        {showAddTaskButton && (
          <Button
            size="icon"
            aria-label="Neue Aufgabe hinzufügen"
            className="size-10 rounded-full"
            onClick={() => openAddTaskForm()}
          >
            <Plus className="size-[18px]" strokeWidth={2.2} />
          </Button>
        )}
        {isPrimaryRoute && user && (
          <button
            type="button"
            aria-label="Account"
            onClick={() => router.push("/settings")}
            className="flex rounded-full"
          >
            <UserAvatar
              user={user}
              className="size-10 border border-border bg-inset text-[13px] font-semibold after:hidden *:data-[slot=avatar-fallback]:bg-transparent *:data-[slot=avatar-fallback]:text-[13px] *:data-[slot=avatar-fallback]:text-foreground"
            />
          </button>
        )}
      </header>
    );
  }

  return (
    <header className="sticky top-0 z-20 flex shrink-0 items-center gap-4 bg-transparent px-5 pt-3 pb-5 backdrop-blur-2xl">
      <SidebarTrigger className="size-8 rounded-[10px] text-muted-foreground hover:bg-transparent hover:text-foreground aria-expanded:bg-transparent dark:hover:bg-transparent" />
      <Separator orientation="vertical" className="-ml-1 h-4 self-center!" />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <h1 className="truncate text-[26px] leading-tight font-[650] tracking-[-0.02em] text-foreground">
          {title}
        </h1>
        {pathname === "/settings" && (
          <span className="text-sm text-muted-foreground">
            Profil, Benachrichtigungen und Erscheinungsbild
          </span>
        )}
        {pathname === "/" && tasks.length > 0 && (
          <span className="text-sm text-muted-foreground">
            {openCount} von {tasks.length} Aufgaben noch offen
          </span>
        )}
      </div>
      <div className="flex items-center gap-2.5">
        {showAddTaskButton && (
          <Button
            className="h-[42px] gap-1.5 rounded-[12px] px-[18px] text-sm font-semibold"
            onClick={() => openAddTaskForm()}
          >
            <Plus />
            Neue Aufgabe
          </Button>
        )}
      </div>
    </header>
  );
}

export default AppBar;
