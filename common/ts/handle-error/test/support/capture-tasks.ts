export type Task = () => void;

export function captureTasks(): {
  tasks: Task[];
  scheduleTask: (task: Task) => void;
} {
  const tasks: Task[] = [];
  return { tasks, scheduleTask: (task) => void tasks.push(task) };
}

export function getThrownError(task: Task | undefined): unknown {
  try {
    task?.();
  } catch (error) {
    return error;
  }
  return undefined;
}
