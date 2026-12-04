import { Skeleton } from "./Skeleton";

export interface SkeletonTextProps {
  lines?: number;
}

/** Several skeleton lines; the last one is shorter. */
export function SkeletonText({ lines = 3 }: SkeletonTextProps) {
  return (
    <div aria-hidden="true" className="flex flex-col gap-2">
      {Array.from({ length: lines }, (_, i) => (
        <Skeleton key={i} height={12} width={i === lines - 1 && lines > 1 ? "60%" : undefined} />
      ))}
    </div>
  );
}
