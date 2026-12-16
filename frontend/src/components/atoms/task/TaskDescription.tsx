type TaskDescriptionProps = {
  description: string | null;
};

function TaskDescription({ description }: TaskDescriptionProps) {
  // "Keine Beschreibung" ist der Platzhalter aus resolveDescription().
  if (!description || description === "Keine Beschreibung") return null;

  return <p className="text-sm text-muted-foreground">{description}</p>;
}

export default TaskDescription;
