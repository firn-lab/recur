import { SidebarHeader } from "@/components/ui/sidebar";
import RitmoLogo from "@/components/atoms/RitmoLogo/RitmoLogo";

type SidebarBrandProps = {
  onClick: () => void;
};

function SidebarBrand({ onClick }: SidebarBrandProps) {
  return (
    <SidebarHeader>
      <button
        type="button"
        onClick={onClick}
        className="flex w-full cursor-pointer items-center rounded-lg px-2 py-2 text-left outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring"
      >
        <RitmoLogo className="h-11 w-auto" />
      </button>
    </SidebarHeader>
  );
}

export default SidebarBrand;
