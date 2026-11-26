/** Hadi'nin işareti: güneşin önünde yumuşak bir bulut. (Plan 4'te ifadeli maskota dönüşecek.) */
export default function CloudMark({ className = "" }: { className?: string }) {
  return (
    <svg viewBox="0 0 88 64" className={className} aria-hidden="true">
      <circle cx="60" cy="20" r="14" fill="var(--color-sun)" />
      <path
        d="M22 56h44a14 14 0 0 0 1.5-27.9A20 20 0 0 0 29.2 26 15 15 0 0 0 22 56Z"
        fill="var(--color-primary)"
      />
      <circle cx="36" cy="42" r="2.6" fill="var(--color-on-primary)" />
      <circle cx="50" cy="42" r="2.6" fill="var(--color-on-primary)" />
      <path d="M39.5 48.5q3.5 3 7 0" stroke="var(--color-on-primary)" strokeWidth="2.4" strokeLinecap="round" fill="none" />
    </svg>
  );
}
