type TaskTitleProps = {
  title: string;
};

function TaskTitle({ title }: TaskTitleProps) {
  return (
    <h4 className="text-lg font-semibold leading-tight tracking-tight">
      {title}
    </h4>
  );
}

export default TaskTitle;
