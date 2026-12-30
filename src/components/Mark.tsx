/** The ModForge mark: a forged M. Uses the current accent. */
export function Mark({ size = 28 }: { size?: number }) {
  return (
    <svg className="mark" width={size} height={size * 0.75} viewBox="0 0 48 36" aria-hidden="true">
      <path fill="var(--ember)" d="M2 34 13 2l11 17L35 2l11 32h-8.5L33 17l-9 15-9-15-4.5 17z" />
    </svg>
  );
}
