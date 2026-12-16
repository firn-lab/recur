import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";

function SettingsCard({ className, ...props }: ComponentProps<"section">) {
  return (
    <section
      className={cn(
        "flex flex-col gap-4 rounded-[20px] border border-glass-border bg-glass p-[18px] shadow-glass backdrop-blur-[24px] backdrop-saturate-[1.3] md:p-[22px]",
        className,
      )}
      {...props}
    />
  );
}

export default SettingsCard;
