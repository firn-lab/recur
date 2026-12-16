import { Heart } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

type TaskFavoriteProps = {
  isFavorite: boolean;
  onClick: (e: React.MouseEvent<HTMLButtonElement>) => void;
};

function TaskFavorite({ isFavorite, onClick }: TaskFavoriteProps) {
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      className="size-8 rounded-[10px] hover:bg-accent"
      aria-label={
        isFavorite ? "Aus Favoriten entfernen" : "Zu Favoriten hinzufügen"
      }
      aria-pressed={isFavorite}
      onClick={(e) => {
        e.stopPropagation();
        onClick(e);
      }}
    >
      <Heart
        className={cn(
          "h-4 w-4",
          isFavorite ? "fill-red-500 text-red-500" : "text-muted-foreground",
        )}
      />
    </Button>
  );
}

export default TaskFavorite;
