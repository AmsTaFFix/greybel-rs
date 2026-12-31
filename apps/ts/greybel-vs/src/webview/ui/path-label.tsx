export function PathLabel({ path }: { path: string }) {
  return (
    <span class="path" title={path}>
      {path}
    </span>
  );
}
