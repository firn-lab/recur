// Custom wordmark; the "o" is the app mark (same paths as src/app/icon.svg).
function RitmoLogo({ className }: { className?: string }) {
  return (
    <svg
      viewBox="-15 20 560 205"
      role="img"
      aria-label="Ritmo"
      fill="none"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
    >
      <path
        stroke="currentColor"
        strokeWidth={22}
        d="M0 200V100M0 116A16 16 0 0 1 16 100H52M100 200V100M160 52V184A16 16 0 0 0 176 200H195M135 100H195M242 200V116A16 16 0 0 1 258 100H294A16 16 0 0 1 310 116V200M310 200V116A16 16 0 0 1 326 100H362A16 16 0 0 1 378 116V200"
      />
      <circle cx={100} cy={52} r={15} fill="#e11d48" />
      <g stroke="#e11d48" strokeWidth={17}>
        <path d="M519 137V169A31 31 0 0 1 488 200H450A31 31 0 0 1 419 169V131A31 31 0 0 1 450 100H482" />
        <path d="M448 154L465 171L532 98" />
      </g>
    </svg>
  );
}

export default RitmoLogo;
