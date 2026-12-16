import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";

function SettingsCard({ className, ...props }: ComponentProps<"section">) {
  return (
    <section
      className={cn(
        "flex flex-col gap-4 rounded-[20px] border border-glass-border bg-glass p-4 shadow-glass backdrop-blur-[24px] backdrop-saturate-[1.3] md:p-5",
        className,
      )}
      {...props}
    />
  );
}

export default SettingsCard;
