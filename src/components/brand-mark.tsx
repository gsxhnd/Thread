import { cn } from "@/lib/utils";

/**
 * 产品标记：两条相互缠绕的线，呼应「灰线」与请求链路。
 * 使用 currentColor，因此可以自然落在标题栏、主按钮和空状态里。
 */
export function BrandMark({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" aria-hidden className={cn("size-4", className)}>
      <path
        d="M2.8 16.6c3.5-7.9 5.6-7.9 8.6-3.8 2.9 4 5 4 8-1.5"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinecap="round"
      />
      <path
        d="M2.8 11.1c3.5-7.9 5.6-7.9 8.6-3.8 2.9 4 5 4 8-1.5"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
        opacity="0.42"
      />
      <circle cx="2.9" cy="16.6" r="1.15" fill="currentColor" />
      <circle cx="19.4" cy="11.3" r="1.15" fill="currentColor" />
    </svg>
  );
}
