import { cn } from "@/lib/utils";

type ProgressSegmentsProps = {
  value: number;
  segments?: number;
  className?: string;
};

function ProgressSegments({
  value,
  segments = 10,
  className,
}: ProgressSegmentsProps) {
  const clamped = Math.min(100, Math.max(0, value));
  const filled = Math.floor((clamped / 100) * segments + 0.5);

  return (
    <div
      className={cn("flex gap-[3px]", className)}
      role="progressbar"
      aria-valuenow={Math.round(clamped)}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-label="Fortschritt"
    >
      {Array.from({ length: segments }, (_, i) => (
        <div
          key={i}
          className={cn(
            "h-1.5 flex-1 rounded-full transition-colors duration-300",
            i < filled ? "bg-primary" : "bg-foreground/12 dark:bg-foreground/14",
          )}
        />
      ))}
    </div>
  );
}

export default ProgressSegments;
